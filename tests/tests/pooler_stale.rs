//! Step 14 behind PgBouncer, in the `pooler` job: rows C1 and C2, the marker
//! every cached text starts with, adoptions, salts and the cool-down
//! (R-1246, T-0306). Changes run straight on Postgres, by
//! `MORM_TEST_DIRECT_DSN`; morm's pools reach it through the PgBouncer
//! `MORM_TEST_DSN` names, whose `postgres` database is the one PgBouncer
//! serves, so each test works in a schema of its own.
//!
//! `MORM_TEST_PGBOUNCER_CACHES=off` marks a PgBouncer that keeps no
//! prepared statements, 1.20.1, where morm's pools set `statement_cache = 0`
//! and `shape_cache = 0`: every statement runs unnamed, and only C2 occurs.

use std::time::Duration;

use morm::__private::StaleClock;
use morm::convert::Free;
use morm::{Cache, Db, Error};
use morm_tests::session::{self, last_ms, stop_clock, window_ends};
use morm_tests::{connect_to, simple_rows, target};
use tokio::sync::Mutex;
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

fn caches_on() -> bool {
    std::env::var("MORM_TEST_PGBOUNCER_CACHES").as_deref() != Ok("off")
}

async fn direct() -> Client {
    connect_to(
        &std::env::var("MORM_TEST_DIRECT_DSN")
            .expect("MORM_TEST_DIRECT_DSN must name Postgres itself"),
    )
    .await
}

/// A pool through this PgBouncer, with `max` connections.
async fn pool(max: u32) -> Db {
    pool_with(max, "").await
}

/// A pool through this PgBouncer, with `max` connections and `extra` as
/// further `[pool]` settings; `stale_cooldown` is `"1s"` unless `extra` sets it.
async fn pool_with(max: u32, extra: &str) -> Db {
    let dsn = &target().dsn;
    let field = |key: &str| {
        dsn.split_whitespace()
            .find_map(|kv| kv.strip_prefix(key))
            .unwrap_or_else(|| panic!("MORM_TEST_DSN names no {key}"))
            .to_owned()
    };
    let cooldown = if extra.contains("stale_cooldown =") {
        ""
    } else {
        "stale_cooldown = \"1s\"\n"
    };
    let caches = if caches_on() {
        ""
    } else {
        "statement_cache = 0\nshape_cache = 0\n"
    };
    let text = format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"postgres\"\nname = \"postgres\"\n\
         sslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = {max}\n{cooldown}{caches}{extra}",
        field("host="),
        field("port=")
    );
    let dir = std::env::temp_dir().join(format!("morm-pooler-stale-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    // SAFETY: every test here holds SERIAL while it touches the environment.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    Db::connect().await.unwrap()
}

/// Makes schema `p14` again, with `st`, a table of it and a stale-prone
/// function, straight on Postgres.
async fn setup(direct: &Client) {
    simple_rows(
        direct,
        "DROP SCHEMA IF EXISTS p14 CASCADE; CREATE SCHEMA p14; \
         CREATE TYPE p14.st AS ENUM ('a', 'b', 'c'); \
         CREATE TABLE p14.t (id int PRIMARY KEY, n integer, s p14.st); \
         INSERT INTO p14.t VALUES (1, 1, 'a'), (2, 2, 'b'); \
         CREATE FUNCTION p14.f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v p14.st; BEGIN v := p; RETURN v::text; END $$",
    )
    .await;
    // Fresh server sessions, so no statement an earlier test prepared under
    // the same marker text, on its own p14, is still there.
    reconnect().await;
}

/// The `<n>` the database holds now.
async fn generation(direct: &Client) -> u64 {
    let rows = simple_rows(
        direct,
        "SELECT coalesce((SELECT substring(d.description FROM 'morm statement generation (\\d+)') \
         FROM pg_description d JOIN pg_namespace n ON d.objoid = n.oid \
         WHERE n.nspname = '_morm' AND d.classoid = 'pg_namespace'::regclass), '0')",
    )
    .await;
    rows[0].get(0).unwrap().parse().unwrap()
}

/// Runs `round` again and again over ten windows of `db`'s
/// `stale_cooldown = "1s"` and half of one more, on its stopped clock, which
/// moves on in each round while the round's calls are in flight, so windows
/// end under traffic. Asserts that any two salts were a whole window apart, to
/// the millisecond: the clock moves 20 ms at a time, but stops at the last
/// millisecond of each salt's window and then at its end, with calls at both.
/// Each salt's time is exact: the test, its calls and the clock share one
/// thread, and the count is read at every time the clock stands at.
async fn at_most_one_salt_per_window(db: &Db, clock: &StaleClock, round: impl AsyncFn()) {
    let window = Duration::from_secs(1);
    let ms = Duration::from_millis(1);
    let start = clock.now();
    // The time each salt was added at, from the start.
    let salts = std::cell::RefCell::new(Vec::<Duration>::new());
    let before = db.pool_stats().salts_added;
    let count = || {
        let mut salts = salts.borrow_mut();
        let added = db.pool_stats().salts_added - before;
        salts.resize(usize::try_from(added).unwrap(), clock.now() - start);
    };
    while clock.now() - start < Duration::from_millis(10_500) {
        tokio::join!(round(), async {
            count();
            let into = salts.borrow().last().map(|&s| clock.now() - start - s);
            let step = match into {
                Some(into) if into < window - ms => (window - ms - into).min(20 * ms),
                Some(into) if into < window => window - into,
                _ => 20 * ms,
            };
            clock.advance(step);
        });
        count();
    }
    let salts = salts.into_inner();
    assert!(
        salts.windows(2).all(|w| w[1] - w[0] >= window),
        "at most one salt per window: {salts:?}"
    );
    let stats = db.pool_stats();
    assert!(stats.salts_added <= 11, "{stats:?}");
}

/// Runs `sql` from `clients` clients at once, `rounds` times, so every server
/// session holds it.
async fn everywhere(db: &Db, sql: &str, clients: usize, rounds: usize) {
    for _ in 0..rounds {
        let r = futures_util::future::join_all(
            (0..clients).map(|_| session::query(db, sql, &(), Cache::Statement)),
        )
        .await;
        for r in r {
            r.unwrap();
        }
    }
}

// covers: R-1246, R-0718, R-0982, T-0306
#[tokio::test]
async fn a_migrations_raised_generation_is_adopted_and_a_hand_made_change_is_salted() {
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    let db = pool(6).await;
    let n = generation(&direct).await;
    assert_eq!(db.pool_stats().marker, Some(format!("g{n}")));
    let column = "SELECT n FROM p14.t WHERE id = 1 AND pg_sleep(0.05) IS NOT NULL";
    everywhere(&db, column, 6, 3).await;
    // The adoption below starts a window, which must last until the change
    // made by hand has been met.
    let clock = stop_clock(&db);
    // A column change with the reset and a raised generation, as a
    // migration's tx step makes it: the 0A000 is answered by one unnamed
    // run, the moved <n> adopted, with no salt.
    simple_rows(
        &direct,
        &format!(
            "BEGIN; ALTER TABLE p14.t ALTER n TYPE bigint; CREATE SCHEMA IF NOT EXISTS _morm; \
             CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
             DROP OPERATOR _morm.### (int4, int4); \
             COMMENT ON SCHEMA _morm IS 'morm statement generation {}'; COMMIT",
            n + 1
        ),
    )
    .await;
    let rows = session::query(&db, column, &(), Cache::Statement)
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, i64>(0), 1);
    let stats = db.pool_stats();
    assert_eq!(stats.marker, Some(format!("g{}", n + 1)), "{stats:?}");
    assert_eq!(
        (stats.markers_adopted, stats.salts_added),
        (1, 0),
        "{stats:?}"
    );
    // Every later call prepares under the new marker and gets no error, and
    // a pool started after the swap prepares under the marker it reads and
    // gets no stale error, the 0A000 included.
    everywhere(&db, column, 6, 2).await;
    let late = pool(3).await;
    everywhere(&late, column, 3, 2).await;
    assert_eq!(late.pool_stats().stale_statements, 0);
    drop(late);
    // A column type change made by hand, with no reset and no raised
    // generation: its 0A000 is answered by an unnamed run and a salt is
    // added; the next call prepares under the salted marker. It's met in the
    // last millisecond of the window the adoption started.
    last_ms(&clock, Duration::from_secs(1));
    simple_rows(&direct, "ALTER TABLE p14.t ALTER n TYPE integer").await;
    let rows = session::query(&db, column, &(), Cache::Statement)
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, i32>(0), 1);
    // The adoption started a window, so the salt is due, not taken, until
    // it ends; the first checkout after that takes it.
    let stats = db.pool_stats();
    assert_eq!(
        (stats.salts_added, stats.pool_actions_deferred),
        (0, 1),
        "{stats:?}"
    );
    window_ends(&clock);
    everywhere(&db, column, 6, 2).await;
    let stats = db.pool_stats();
    assert_eq!(stats.salts_added, 1, "{stats:?}");
    let marker = stats.marker.unwrap();
    assert!(marker.starts_with(&format!("g{}.", n + 1)), "{marker}");
    last_ms(&clock, Duration::from_secs(1));
    everywhere(&db, column, 6, 2).await;
    assert_eq!(
        db.pool_stats().salts_added,
        1,
        "at most one salt per window"
    );
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0718, T-0306
#[tokio::test]
async fn a_stale_server_session_gets_one_more_run_elsewhere_then_the_cool_down() {
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    let db = pool(6).await;
    let f = "SELECT p14.f_declare('a') FROM pg_sleep(0.05)";
    everywhere(&db, f, 6, 3).await;
    // A hand-run swap that drops the old type: the function compiled in each
    // server session fails with XX000; its unnamed run fails too, so row C2
    // gives the connection back and runs it once more on one checked out
    // again, and when that fails the same way it enters the cool-down.
    simple_rows(
        &direct,
        "BEGIN; ALTER TYPE p14.st RENAME TO st_old; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         DROP TYPE p14.st_old; COMMIT",
    )
    .await;
    let marker = db.pool_stats().marker;
    let clock = stop_clock(&db);
    let e = session::query(&db, f, &(), Cache::Statement)
        .await
        .unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "XX000"),
        "{e:?}"
    );
    let stats = db.pool_stats();
    assert_eq!(stats.cool_down_entries, 1, "{stats:?}");
    assert_eq!(stats.marker, marker, "a stale session moves no marker");
    assert_eq!(stats.salts_added, 0, "{stats:?}");
    // In the cool-down, to its last millisecond, its calls return the XX000
    // at once.
    last_ms(&clock, Duration::from_secs(1));
    assert_eq!(db.pool_stats().cool_down_entries, 1, "still in it");
    let e = session::query(&db, f, &(), Cache::Statement)
        .await
        .unwrap_err();
    assert!(matches!(&e, Error::Postgres(_)), "{e:?}");
    // A no-op ALTER FUNCTION run by hand recompiles it in every server
    // session; once the cool-down ends the calls answer again.
    simple_rows(&direct, "ALTER FUNCTION p14.f_declare(text) COST 100").await;
    let rows = session::query(
        &db,
        "SELECT p14.f_declare(($1::text))",
        &(Free("d"),),
        Cache::Statement,
    )
    .await
    .unwrap();
    assert_eq!(session::text(&rows[0], 0), "d");
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// ---------------------------------------------------------------------------
// T-0306's and T-0314's further cases.

/// The rest of the statements the cases cache: a `%ROWTYPE` function, a
/// trigger comparing `NEW.s`, and a function that converts a stored text.
const MORE: &str = "CREATE FUNCTION p14.rown(i int) RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE r p14.t%ROWTYPE; BEGIN SELECT * INTO r FROM p14.t WHERE id = i; \
        RETURN r.n::text || r.s::text; END $$; \
     CREATE FUNCTION p14.trg() RETURNS trigger LANGUAGE plpgsql AS \
     $$ BEGIN IF NEW.s IS DISTINCT FROM OLD.s THEN NEW.n := NEW.n + 1; END IF; RETURN NEW; END $$; \
     CREATE TRIGGER t_upd BEFORE UPDATE ON p14.t FOR EACH ROW EXECUTE FUNCTION p14.trg()";

/// Closes PgBouncer's server sessions once they're released, so the next
/// ones have nothing compiled.
async fn reconnect() {
    let admin =
        connect_to(&std::env::var("MORM_TEST_PGBOUNCER_ADMIN_DSN").expect("the admin console"))
            .await;
    simple_rows(&admin, "RECONNECT postgres").await;
    // PgBouncer may answer a login with the reconnect's cached error for a
    // moment: wait until a server session answers again.
    let start = std::time::Instant::now();
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let (client, connection) = tokio_postgres::connect(&target().dsn, tokio_postgres::NoTls)
            .await
            .unwrap();
        let task = tokio::spawn(connection);
        let ok = client.simple_query("SELECT 1").await.is_ok();
        drop(client);
        let _ = task.await;
        if ok {
            return;
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(30),
            "PgBouncer answers again after RECONNECT"
        );
    }
}

/// Postgres's log, once it holds everything logged so far: `docker logs`
/// shows a line a moment after Postgres wrote it, so this logs a line of its
/// own and reads the log until that line is there.
async fn log_so_far(direct: &Client) -> String {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let line = format!(
        "p14 log mark {}-{} ends",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    simple_rows(direct, &format!("DO $$ BEGIN RAISE LOG '{line}'; END $$")).await;
    let start = std::time::Instant::now();
    loop {
        let log = morm_tests::server_log();
        if log.contains(&line) {
            return log;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the server's log never showed {line:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A plain client through this PgBouncer.
async fn bouncer() -> Client {
    connect_to(&target().dsn).await
}

/// Runs `sql` in `pinned` of PgBouncer's three server sessions only: three
/// plain clients each hold a transaction open, so each holds a session of
/// its own, and the first `pinned` run it. The sessions' pids, those that
/// ran it first.
async fn in_sessions(pinned: usize, sql: &str) -> Vec<i32> {
    let mut clients = Vec::new();
    for _ in 0..3 {
        clients.push(bouncer().await);
    }
    let mut pids = Vec::new();
    for c in &clients {
        simple_rows(c, "BEGIN").await;
        pids.push(
            simple_rows(c, "SELECT pg_backend_pid()").await[0]
                .get(0)
                .unwrap()
                .parse::<i32>()
                .unwrap(),
        );
    }
    let mut distinct = pids.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 3, "three server sessions");
    for c in &clients[..pinned] {
        simple_rows(c, sql).await;
    }
    for c in &clients {
        simple_rows(c, "COMMIT").await;
    }
    pids
}

/// A query through the statement cache, with text values.
async fn qt(db: &Db, sql: &str, values: &[&str]) -> morm::Result<String> {
    let rows = match values {
        [] => session::query(db, sql, &(), Cache::Statement).await?,
        [a] => session::query(db, sql, &(Free(*a),), Cache::Statement).await?,
        [a, b] => session::query(db, sql, &(Free(*a), Free(*b)), Cache::Statement).await?,
        _ => unreachable!(),
    };
    Ok(rows
        .first()
        .map(|r| session::text(r, r.len() - 1))
        .unwrap_or_default())
}

fn pg_code(e: &Error) -> Option<String> {
    match e {
        Error::Postgres(pg) => pg.code().map(|c| c.code().to_owned()),
        _ => None,
    }
}

// covers: R-1246, R-0718, R-0982, T-0306
#[tokio::test]
async fn after_a_migrations_swap_old_clients_get_every_answer_right_but_the_declare_function() {
    // On 1.20.1, with the caches off, every statement is unnamed and only C2
    // occurs: every call is right after the reset, apart from the DECLARE
    // function until the ALTER.
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    simple_rows(&direct, MORE).await;
    let db = pool(6).await;
    let n = generation(&direct).await;
    // Six clients cache each statement, outside a transaction, until every
    // server session holds them: at least two server sessions, by
    // pg_backend_pid().
    let cases: [(&str, &[&str]); 6] = [
        ("SELECT (($1::text)::p14.st)::text", &["b"]),
        (
            "SELECT ((($1::text)::p14.st) < (($2::text)::p14.st))::text",
            &["a", "c"],
        ),
        ("SELECT s, 1 FROM p14.t WHERE id = 1", &[]),
        ("SELECT p14.rown(1)", &[]),
        ("SELECT p14.f_declare('a')", &[]),
        (
            "UPDATE p14.t SET s = (($1::text)::p14.st) WHERE id = 2",
            &["c"],
        ),
    ];
    // Behind a PgBouncer with no prepared statements, 1.20.1, a statement
    // returning a column of a type that isn't built in, such as `s`, can
    // fail with 26000: tokio-postgres looks the type up through a named
    // statement of its own, which another server session doesn't have. Step
    // 15 reads such a column from its text in that mode (R-1314), and its
    // T-0348 tests it there, so with the caches off the statement returning
    // `s` is left out here (owner decision, 2026-12-25, Q9).
    let runs = |k: usize| caches_on() || k != 2;
    let mut pids = std::collections::BTreeSet::new();
    for _ in 0..4 {
        let r = futures_util::future::join_all((0..6).map(|_| async {
            for (k, (sql, v)) in cases.iter().enumerate() {
                if runs(k) {
                    qt(&db, sql, v).await.unwrap();
                }
            }
            session::pid(&db).await
        }))
        .await;
        pids.extend(r);
    }
    assert!(pids.len() >= 2, "{pids:?}");
    // The swap, straight on Postgres: keeps the old type, relabels it,
    // changes the column, then the reset and a raised generation.
    let r = "0123456789abcdef";
    let mut swap = format!(
        "BEGIN; ALTER TYPE p14.st RENAME TO _morm_retired_{r}_st; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; "
    );
    for l in ["a", "b", "c"] {
        swap.push_str(&format!(
            "ALTER TYPE p14._morm_retired_{r}_st RENAME VALUE '{l}' TO '_morm_retired_{r}_{l}'; "
        ));
    }
    swap.push_str(&format!(
        "CREATE SCHEMA IF NOT EXISTS _morm; \
         CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
         DROP OPERATOR _morm.### (int4, int4); \
         COMMENT ON SCHEMA _morm IS 'morm statement generation {}'; COMMIT",
        n + 1
    ));
    simple_rows(&direct, &swap).await;
    // Old clients get every answer right, the changed column's 0A000
    // answered by one unnamed run with the moved <n> adopted and no salt.
    // The clients meet it at once, so the reads of <n> that overlap the
    // adopted one leave a salt due, which the stopped clock keeps for after
    // the window.
    let clock = stop_clock(&db);
    for in_last_ms in [false, true] {
        if in_last_ms {
            last_ms(&clock, Duration::from_secs(1));
        }
        let r = futures_util::future::join_all((0..6).map(|_| async {
            [
                qt(&db, cases[0].0, cases[0].1).await.unwrap(),
                qt(&db, cases[1].0, cases[1].1).await.unwrap(),
                if runs(2) {
                    qt(&db, cases[2].0, cases[2].1).await.unwrap()
                } else {
                    String::new()
                },
                qt(&db, cases[3].0, cases[3].1).await.unwrap(),
                qt(&db, cases[5].0, cases[5].1).await.unwrap(),
            ]
        }))
        .await;
        for answers in r {
            assert_eq!(answers[0], "b");
            assert_eq!(answers[1], "false", "the new type's order");
            if runs(2) {
                assert_eq!(answers[2], "1");
            }
            assert_eq!(answers[3], "1a");
        }
    }
    let stats = db.pool_stats();
    if caches_on() {
        assert_eq!(stats.marker, Some(format!("g{}", n + 1)), "{stats:?}");
        assert_eq!(
            (stats.markers_adopted, stats.salts_added),
            (1, 0),
            "{stats:?}"
        );
    } else {
        assert_eq!(
            (
                stats.stale_statements,
                stats.markers_adopted,
                stats.salts_added
            ),
            (0, 0, 0),
            "only C2: {stats:?}"
        );
    }
    // The DECLARE function's 22P02 naming the retired type, until a no-op
    // ALTER FUNCTION ... COST by hand fixes it on every server session.
    let e = qt(&db, cases[4].0, cases[4].1).await.unwrap_err();
    assert_eq!(pg_code(&e).as_deref(), Some("22P02"), "{e:?}");
    assert!(
        e.to_string().contains("_morm_retired_") || format!("{e:?}").contains("_morm_retired_")
    );
    simple_rows(&direct, "ALTER FUNCTION p14.f_declare(text) COST 100").await;
    // Past the window and the function's cool-down.
    clock.advance(Duration::from_secs(1));
    let r = futures_util::future::join_all((0..6).map(|_| qt(&db, cases[4].0, cases[4].1))).await;
    for v in r {
        assert_eq!(v.unwrap(), "a");
    }
    // A pool started after the swap prepares under the new marker and gets
    // no stale error, the 0A000 included.
    let late = pool(3).await;
    if caches_on() {
        assert_eq!(late.pool_stats().marker, Some(format!("g{}", n + 1)));
    }
    for _ in 0..2 {
        for (k, (sql, v)) in cases.iter().enumerate() {
            if runs(k) {
                qt(&late, sql, v).await.unwrap();
            }
        }
    }
    assert_eq!(late.pool_stats().stale_statements, 0);
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0718, T-0306
#[tokio::test]
async fn a_rowtype_functions_42804_goes_to_c2_and_the_cool_down_too() {
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    simple_rows(&direct, MORE).await;
    let db = pool(6).await;
    let f = "SELECT p14.rown(1) FROM pg_sleep(0.05)";
    everywhere(&db, f, 6, 3).await;
    simple_rows(&direct, "ALTER TABLE p14.t ALTER n TYPE bigint").await;
    let marker = db.pool_stats().marker;
    let clock = stop_clock(&db);
    let e = session::query(&db, f, &(), Cache::Statement)
        .await
        .unwrap_err();
    assert_eq!(pg_code(&e).as_deref(), Some("42804"), "{e:?}");
    let stats = db.pool_stats();
    assert_eq!(stats.cool_down_entries, 1, "{stats:?}");
    assert_eq!(stats.marker, marker);
    last_ms(&clock, Duration::from_secs(1));
    assert_eq!(db.pool_stats().cool_down_entries, 1, "still in it");
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0982, T-0306
#[tokio::test]
async fn a_second_hand_made_drop_inside_the_window_is_answered_and_salted_after_it() {
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    let db = pool(6).await;
    let sql = "SELECT (($1::text)::p14.st)::text FROM pg_sleep(0.05)";
    let drop_type = "BEGIN; ALTER TYPE p14.st RENAME TO st_old; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         DROP TYPE p14.st_old; COMMIT";
    async fn all(db: &Db, sql: &str) {
        let r = futures_util::future::join_all((0..6).map(|_| qt(db, sql, &["b"]))).await;
        for v in r {
            assert_eq!(v.unwrap(), "b");
        }
    }
    for _ in 0..3 {
        all(&db, sql).await;
    }
    let clock = stop_clock(&db);
    simple_rows(&direct, drop_type).await;
    all(&db, sql).await;
    assert_eq!(db.pool_stats().salts_added, 1, "{:?}", db.pool_stats());
    for _ in 0..3 {
        all(&db, sql).await;
    }
    // A second drop in the window's last millisecond: answered right, its
    // salt due.
    last_ms(&clock, Duration::from_secs(1));
    simple_rows(&direct, drop_type).await;
    all(&db, sql).await;
    let stats = db.pool_stats();
    assert_eq!(stats.salts_added, 1, "{stats:?}");
    assert!(stats.pool_actions_deferred >= 1, "{stats:?}");
    // Taken at the first checkout after the window ends.
    window_ends(&clock);
    all(&db, sql).await;
    assert_eq!(db.pool_stats().salts_added, 2, "{:?}", db.pool_stats());
    all(&db, sql).await;
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0718, T-0306, T-0314
#[tokio::test]
async fn the_cool_down_returns_the_error_at_once_until_it_ends_and_keeps_at_most_its_max() {
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    simple_rows(
        &direct,
        "CREATE FUNCTION p14.f2(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v p14.st; BEGIN v := p; RETURN v::text; END $$; \
         CREATE FUNCTION p14.f3(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v p14.st; BEGIN v := p; RETURN v::text; END $$",
    )
    .await;
    let db = pool_with(3, "stale_cooldown = \"2s\"\nstale_cooldown_max = 2\n").await;
    let calls = [
        "SELECT p14.f_declare('a') FROM pg_sleep(0.05)",
        "SELECT p14.f2('a') FROM pg_sleep(0.05)",
        "SELECT p14.f3('a') FROM pg_sleep(0.05)",
    ];
    for f in calls {
        everywhere(&db, f, 3, 1).await;
    }
    // Compiled in every server session.
    in_sessions(3, "SELECT p14.f_declare('a'), p14.f2('a'), p14.f3('a')").await;
    simple_rows(
        &direct,
        "BEGIN; ALTER TYPE p14.st RENAME TO _morm_retired_0123456789abcdef_st; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         ALTER TYPE p14._morm_retired_0123456789abcdef_st RENAME VALUE 'a' TO '_morm_retired_0123456789abcdef_a'; COMMIT",
    )
    .await;
    // Stopped while the calls below must find their statement still in the
    // cool-down.
    let clock = stop_clock(&db);
    // Each run of a call is one error in Postgres's log: a call retried on
    // a connection checked out again makes two, one in the cool-down one.
    let runs = |f: &'static str| {
        let (db, direct) = (&db, &direct);
        async move {
            let error = "invalid input value for enum";
            let before = log_so_far(direct).await.matches(error).count();
            let e = qt(db, f, &[]).await.unwrap_err();
            assert_eq!(pg_code(&e).as_deref(), Some("22P02"), "{e:?}");
            log_so_far(direct).await.matches(error).count() - before
        }
    };
    // Its second run, on a connection checked out again, fails: it enters
    // the cool-down, where its calls return the error at once, with no
    // retry, to stale_cooldown's last millisecond, and then it's retried
    // again.
    assert_eq!(runs(calls[0]).await, 2);
    assert_eq!(db.pool_stats().cool_down_entries, 1);
    assert_eq!(runs(calls[0]).await, 1, "no retry");
    last_ms(&clock, Duration::from_secs(2));
    assert_eq!(runs(calls[0]).await, 1, "no retry");
    window_ends(&clock);
    assert_eq!(runs(calls[0]).await, 2, "retried again");
    // With stale_cooldown_max = 2, a third statement entering the cool-down
    // drops the oldest, whose next call is retried again.
    assert_eq!(runs(calls[1]).await, 2);
    assert_eq!(runs(calls[2]).await, 2);
    last_ms(&clock, Duration::from_secs(2));
    assert_eq!(db.pool_stats().cool_down_entries, 2);
    assert_eq!(runs(calls[2]).await, 1, "f3 is in it");
    assert_eq!(runs(calls[0]).await, 2, "the oldest was dropped");
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, T-0306
#[tokio::test]
async fn bursts_against_a_function_stale_in_two_server_sessions_end_within_wait_timeout() {
    let _serial = SERIAL.lock().await;
    for max in [1, 2] {
        let direct = direct().await;
        setup(&direct).await;
        // Stale in two of the three server sessions only.
        in_sessions(2, "SELECT p14.f_declare('a')").await;
        simple_rows(
            &direct,
            "BEGIN; ALTER TYPE p14.st RENAME TO _morm_retired_0123456789abcdef_st; \
             CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
             ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         ALTER TYPE p14._morm_retired_0123456789abcdef_st RENAME VALUE 'a' TO '_morm_retired_0123456789abcdef_a'; COMMIT",
        )
        .await;
        let db = pool_with(max, "wait_timeout = \"3s\"\nstale_cooldown = \"60s\"\n").await;
        let admin =
            connect_to(&std::env::var("MORM_TEST_PGBOUNCER_ADMIN_DSN").expect("the admin console"))
                .await;
        let peak = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let watching = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let watch = {
            let (peak, watching) = (peak.clone(), watching.clone());
            tokio::spawn(async move {
                while watching.load(std::sync::atomic::Ordering::SeqCst) {
                    let n = simple_rows(&admin, "SHOW CLIENTS")
                        .await
                        .iter()
                        .filter(|r| r.get("database") == Some("postgres"))
                        .count();
                    peak.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
            })
        };
        let start = std::time::Instant::now();
        let r = futures_util::future::join_all(
            (0..8).map(|_| qt(&db, "SELECT p14.f_declare('a')", &[])),
        )
        .await;
        let took = start.elapsed();
        watching.store(false, std::sync::atomic::Ordering::SeqCst);
        watch.await.unwrap();
        assert!(
            took < std::time::Duration::from_secs(3),
            "max {max}: {took:?}"
        );
        assert!(
            r.iter().all(|r| !matches!(r, Err(Error::PoolBusy))),
            "max {max}: {r:?}"
        );
        assert!(
            r.iter().any(Result::is_ok),
            "max {max}: some answered: {r:?}"
        );
        // The test's own plain clients through PgBouncer are gone by now, so
        // every client of the database is morm's.
        assert!(
            peak.load(std::sync::atomic::Ordering::SeqCst) <= max as usize,
            "max {max}: at most max client connections"
        );
        drop(db);
        simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
    }
}

// covers: R-1246, T-0306
#[tokio::test]
async fn with_max_1_a_c2_call_whose_connection_another_call_takes_returns_its_error_after_wait_timeout()
 {
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    // Stale in every server session.
    everywhere(
        &pool(3).await,
        "SELECT p14.f_declare('a') FROM pg_sleep(0.05)",
        3,
        3,
    )
    .await;
    simple_rows(
        &direct,
        "BEGIN; ALTER TYPE p14.st RENAME TO _morm_retired_0123456789abcdef_st; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         ALTER TYPE p14._morm_retired_0123456789abcdef_st RENAME VALUE 'a' TO '_morm_retired_0123456789abcdef_a'; COMMIT",
    )
    .await;
    let wait_timeout = std::time::Duration::from_secs(5);
    let db = pool_with(1, "wait_timeout = \"5s\"\n").await;
    // Another call's statement, longer than wait_timeout, waits for the
    // connection the C2 call gives back. Two locks held by this test put
    // both where they must be, however slow the machine: the C2 call's first
    // run waits on 1401, which is given back once the other call waits for
    // the connection, and the other call's statement on 1402, which is given
    // back once the C2 call has returned.
    simple_rows(
        &direct,
        "SELECT pg_advisory_lock(1401), pg_advisory_lock(1402)",
    )
    .await;
    let until = async |there: fn(&morm::PoolStats) -> bool| {
        while !there(&db.pool_stats()) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    let start = std::time::Instant::now();
    let (c2, other, ()) = tokio::join!(
        async {
            let f = "SELECT p14.f_declare('a') FROM pg_advisory_xact_lock(1401)";
            let r = qt(&db, f, &[]).await;
            let took = start.elapsed();
            simple_rows(&direct, "SELECT pg_advisory_unlock(1402)").await;
            (r, took)
        },
        async {
            until(|s| s.busy == 1).await;
            session::rows(&db, "SELECT pg_advisory_xact_lock(1402)").await
        },
        async {
            until(|s| s.waiting == 1).await;
            simple_rows(&direct, "SELECT pg_advisory_unlock(1401)").await;
        }
    );
    let (c2, took) = c2;
    let e = c2.unwrap_err();
    assert_eq!(
        pg_code(&e).as_deref(),
        Some("22P02"),
        "the original error: {e:?}"
    );
    assert!(took >= wait_timeout, "{took:?}");
    other.unwrap();
    assert_eq!(
        db.pool_stats().cool_down_entries,
        0,
        "a failed second checkout enters no cool-down"
    );
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

/// `n` plain clients through PgBouncer, each in an open transaction, so each
/// holds a server session of its own, with that session's pid.
async fn holding(n: usize) -> Vec<(Client, i32)> {
    let mut held = Vec::new();
    for _ in 0..n {
        let c = bouncer().await;
        simple_rows(&c, "BEGIN").await;
        let pid = simple_rows(&c, "SELECT pg_backend_pid()").await[0]
            .get(0)
            .unwrap()
            .parse::<i32>()
            .unwrap();
        held.push((c, pid));
    }
    held
}

/// Ends a holder's transaction, giving its server session back.
async fn let_go((c, _): (Client, i32)) {
    simple_rows(&c, "COMMIT").await;
}

// covers: R-1246, R-0718, T-0306
#[tokio::test]
async fn a_stale_trigger_and_a_0a000_whose_unnamed_run_meets_a_stale_function_are_answered_in_another_session()
 {
    // Made deterministic (review 1's S14-9): each call's first run can reach
    // only the stale server session, the other two held by plain clients'
    // transactions; row C2 pauses after giving its connection back, while
    // the test moves the holds so the second run can reach only the other
    // two. The trigger and rown report the session that ran them.
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    simple_rows(&direct, MORE).await;
    simple_rows(
        &direct,
        "ALTER TABLE p14.t ADD p int; \
         CREATE OR REPLACE FUNCTION p14.rown(i int) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE r p14.t%ROWTYPE; BEGIN SELECT * INTO r FROM p14.t WHERE id = i; \
            RETURN r.n::text || r.s::text || ':' || pg_backend_pid(); END $$; \
         CREATE OR REPLACE FUNCTION p14.trg() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN NEW.p := pg_backend_pid(); \
            IF NEW.s IS DISTINCT FROM OLD.s THEN NEW.n := NEW.n + 1; END IF; RETURN NEW; END $$",
    )
    .await;
    let db = pool(3).await;
    let write = "UPDATE p14.t SET s = (($1::text)::p14.st) WHERE id = 2 RETURNING p";
    let column = "SELECT n, p14.rown(1) FROM p14.t WHERE id = 1";
    // Cached on every client connection, with the trigger and rown compiled
    // in one server session only.
    for _ in 0..3 {
        qt(&db, write, &["c"]).await.unwrap();
        qt(&db, column, &[]).await.unwrap();
    }
    // New server sessions, with nothing compiled; PgBouncer prepares its
    // clients' statements on them again as they're used.
    reconnect().await;
    let pids = in_sessions(
        1,
        "UPDATE p14.t SET s = 'b' WHERE id = 2; SELECT p14.rown(1)",
    )
    .await;
    let stale = pids[0];
    // A column change by hand: the trigger's and rown's %ROWTYPE in that
    // session are stale, and the column statement's result type changed.
    simple_rows(&direct, "ALTER TABLE p14.t ALTER n TYPE bigint").await;
    let pause = morm::__private::pause_second_checkout(&db);
    db.__runs();
    for i in 0..6 {
        // Each write's value differs from the last, so the trigger's stale
        // line runs every time.
        let value = ["a", "c"][i / 2 % 2];
        let (sql, values): (&str, &[&str]) = if i % 2 == 0 {
            (write, &[value])
        } else {
            (column, &[])
        };
        // Only the stale session is free for the first run.
        let mut held = holding(3).await;
        let at = held
            .iter()
            .position(|(_, p)| *p == stale)
            .expect("the three sessions held");
        let_go(held.remove(at)).await;
        let healthy: Vec<i32> = held.iter().map(|(_, p)| *p).collect();
        let (r, holder) = tokio::join!(qt(&db, sql, values), async {
            tokio::time::timeout(std::time::Duration::from_secs(20), pause.reached())
                .await
                .unwrap_or_else(|_| panic!("call {i}: C2 reached its second checkout"));
            // Paused after giving its connection back: hold the stale session
            // and free the other two, so the second run reaches one of them.
            let mut on_stale = holding(1).await;
            assert_eq!(on_stale[0].1, stale, "call {i}: the one free session");
            for h in held.drain(..) {
                let_go(h).await;
            }
            pause.release();
            on_stale.remove(0)
        });
        let v = r.unwrap_or_else(|e| panic!("call {i}: {e:?}"));
        let_go(holder).await;
        let pid: i32 = v.rsplit(':').next().unwrap().parse().unwrap();
        assert_ne!(pid, stale, "call {i}: answered on another server session");
        assert!(healthy.contains(&pid), "call {i}: {pid} in {healthy:?}");
        if sql == column {
            assert!(v.starts_with('1'), "{v}");
        }
        assert!(
            db.__runs().len() >= 2,
            "call {i}: the first run, then C2's second"
        );
    }
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0982, T-0306
#[tokio::test]
async fn a_cast_stale_in_one_server_session_adds_at_most_one_salt_per_window_over_ten() {
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    let db = pool(6).await;
    let sql = "SELECT (($1::text)::p14.st)::text";
    // Prepared on every client connection; then new server sessions, on
    // one of which one call prepares it again before the swap, so it's
    // stale there only, and PgBouncer prepares it fresh on the others.
    for _ in 0..2 {
        let r = futures_util::future::join_all((0..6).map(|_| qt(&db, sql, &["b"]))).await;
        r.into_iter().for_each(|r| drop(r.unwrap()));
    }
    reconnect().await;
    qt(&db, sql, &["b"]).await.unwrap();
    simple_rows(
        &direct,
        "BEGIN; ALTER TYPE p14.st RENAME TO st_old; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         DROP TYPE p14.st_old; COMMIT",
    )
    .await;
    let clock = stop_clock(&db);
    at_most_one_salt_per_window(&db, &clock, async || {
        let r = futures_util::future::join_all((0..6).map(|_| qt(&db, sql, &["b"]))).await;
        for v in r {
            assert_eq!(v.unwrap(), "b", "answered right");
        }
    })
    .await;
    let stats = db.pool_stats();
    assert!(
        stats.stale_statements >= 1 && stats.salts_added >= 1,
        "the stale session was met: {stats:?}"
    );
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// ---------------------------------------------------------------------------
// T-0306's last cases: two processes, another client's search_path, and
// which connection C2's second run uses.

/// The swap that drops the old type, by hand, with no reset.
const DROP_SWAP: &str = "BEGIN; ALTER TYPE p14.st RENAME TO st_old; \
     CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
     ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
     DROP TYPE p14.st_old; COMMIT";

/// Set in a child process of the two-process case: the directory the two
/// processes and the parent signal each other through.
const CHILD: &str = "MORM_TEST_P14_CHILD";

/// Waits up to 60 s for `path` to exist.
async fn appears(path: &std::path::Path) {
    let start = std::time::Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(60),
            "{} never appeared",
            path.display()
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// One process of the two: caches the cast on its connections, says it's
/// ready, waits for the parent's swap, then calls it twice and writes its
/// counts.
async fn child(dir: &std::path::Path) {
    let db = pool(3).await;
    let sql = "SELECT (($1::text)::p14.st)::text FROM pg_sleep(0.05)";
    for _ in 0..3 {
        let r = futures_util::future::join_all((0..3).map(|_| qt(&db, sql, &["b"]))).await;
        r.into_iter().for_each(|r| drop(r.unwrap()));
    }
    let me = std::process::id();
    std::fs::write(dir.join(format!("ready-{me}")), "").unwrap();
    appears(&dir.join("go")).await;
    // The first call meets the XX000, answered by its unnamed run; the salt
    // it requests is taken at the next checkout, and the next call is
    // right, under the salted marker.
    let first = qt(&db, sql, &["b"]).await.unwrap();
    let after_first = db.pool_stats();
    let second = qt(&db, sql, &["b"]).await.unwrap();
    let stats = db.pool_stats();
    std::fs::write(
        dir.join(format!("result-{me}")),
        format!(
            "{first} {second} {} {} {}",
            after_first.stale_statements, stats.stale_statements, stats.salts_added
        ),
    )
    .unwrap();
}

// covers: R-1246, R-0718, R-0982, T-0306
#[tokio::test]
async fn after_a_drop_two_processes_each_meet_the_xx000_once_and_each_salts() {
    if !caches_on() {
        return;
    }
    if let Ok(dir) = std::env::var(CHILD) {
        child(std::path::Path::new(&dir)).await;
        return;
    }
    // Two processes behind 1.26.1 only, as T-0306 says.
    let admin =
        connect_to(&std::env::var("MORM_TEST_PGBOUNCER_ADMIN_DSN").expect("the admin console"))
            .await;
    let version = simple_rows(&admin, "SHOW VERSION").await[0]
        .get(0)
        .unwrap()
        .to_owned();
    if version != "PgBouncer 1.26.1" {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    let dir = std::env::temp_dir().join(format!("morm-p14-two-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let spawn = || {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "after_a_drop_two_processes_each_meet_the_xx000_once_and_each_salts",
                "--nocapture",
            ])
            .env(CHILD, &dir)
            .spawn()
            .unwrap()
    };
    let mut children = [spawn(), spawn()];
    let pids: Vec<u32> = children.iter().map(std::process::Child::id).collect();
    for pid in &pids {
        appears(&dir.join(format!("ready-{pid}"))).await;
    }
    let lookup = "cache lookup failed for type";
    let before = log_so_far(&direct).await.matches(lookup).count();
    simple_rows(&direct, DROP_SWAP).await;
    std::fs::write(dir.join("go"), "").unwrap();
    for c in &mut children {
        assert!(c.wait().unwrap().success(), "a child process failed");
    }
    for pid in &pids {
        let result = std::fs::read_to_string(dir.join(format!("result-{pid}"))).unwrap();
        // Both calls right; one stale statement, met by the first; one salt.
        assert_eq!(result, "b b 1 1 1", "process {pid}");
    }
    let met = log_so_far(&direct).await.matches(lookup).count() - before;
    assert_eq!(
        met, 2,
        "the XX000 once in each process, by the server's log"
    );
    let _ = std::fs::remove_dir_all(&dir);
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}

// covers: R-1246, R-0718, R-0982, T-0306
#[tokio::test]
async fn another_clients_search_path_gives_a_prepare_time_0a000_answered_with_one_salt_per_window()
{
    if !caches_on() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    // morm's text names `p14x_t` unqualified, which the server sessions'
    // search_path finds in public; another schema's table of that name has
    // another shape.
    simple_rows(
        &direct,
        "DROP TABLE IF EXISTS public.p14x_t; DROP SCHEMA IF EXISTS p14o CASCADE; \
         CREATE TABLE public.p14x_t (id int PRIMARY KEY, n int); \
         INSERT INTO public.p14x_t VALUES (1, 1); \
         CREATE SCHEMA p14o; CREATE TABLE p14o.p14x_t (id int PRIMARY KEY, n text); \
         INSERT INTO p14o.p14x_t VALUES (1, 'other')",
    )
    .await;
    let db = std::sync::Arc::new(pool(6).await);
    let sql = "SELECT n FROM p14x_t WHERE id = 1";
    let run = |db: &std::sync::Arc<Db>| {
        let db = db.clone();
        async move {
            let rows = session::query(&*db, sql, &(), Cache::Statement).await?;
            Ok::<i32, Error>(rows[0].get(0))
        }
    };
    // Another client prepares morm's marked text, as it is now, in its own
    // transactions under a search_path whose table has another shape: in
    // each of the three server sessions, three plain clients each holding
    // one in a transaction. It does so first, before morm's clients call it,
    // and again each time the marker moves, so PgBouncer finds the text
    // already prepared in a session when morm's clients prepare it there.
    let other_prepares = move |marker: String| async move {
        let text = format!("/* morm {marker} */ {sql}");
        let mut clients = Vec::new();
        for _ in 0..3 {
            let c = bouncer().await;
            simple_rows(&c, "BEGIN; SET LOCAL search_path = p14o").await;
            clients.push(c);
        }
        let mut prepared = 0_u32;
        for c in &clients {
            // A session where morm's text came first refuses it the same
            // way, which is fine.
            if let Ok(s) = c.prepare(&text).await
                && c.query(&s, &[]).await.is_ok()
            {
                prepared += 1;
            }
            simple_rows(c, "ROLLBACK").await;
        }
        prepared
    };
    let marker = || db.pool_stats().marker.expect("a marker behind PgBouncer");
    let first = other_prepares(marker()).await;
    assert_eq!(
        first, 3,
        "the other client prepared it first in every session"
    );
    // Then six of morm's clients call it outside a transaction, over ten
    // windows of stale_cooldown, while the other client prepares each new
    // marked text.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let other = {
        let stop = stop.clone();
        let db = db.clone();
        tokio::spawn(async move {
            let mut prepared = first;
            let mut last = db.pool_stats().marker;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                let now = db.pool_stats().marker;
                if now != last {
                    prepared += other_prepares(now.clone().expect("a marker")).await;
                    last = now;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            prepared
        })
    };
    let clock = stop_clock(&db);
    at_most_one_salt_per_window(&db, &clock, async || {
        let r = futures_util::future::join_all((0..6).map(|_| run(&db))).await;
        for v in r {
            assert_eq!(v.unwrap(), 1, "answered right outside a transaction");
        }
    })
    .await;
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let prepared = other.await.unwrap();
    assert!(prepared > 0, "the other client prepared morm's text");
    let stats = db.pool_stats();
    assert!(
        stats.stale_statements >= 1 && stats.salts_added >= 1,
        "the 0A000 was met and salted: {stats:?}"
    );
    simple_rows(
        &direct,
        "DROP TABLE public.p14x_t; DROP SCHEMA p14o CASCADE; DROP SCHEMA p14 CASCADE",
    )
    .await;
}

// covers: R-1246, T-0306
#[tokio::test]
async fn c2s_second_run_is_on_another_idle_connection_and_with_max_1_on_its_own() {
    let _serial = SERIAL.lock().await;
    let direct = direct().await;
    setup(&direct).await;
    // The DECLARE function stale in every server session.
    everywhere(
        &pool(3).await,
        "SELECT p14.f_declare('a') FROM pg_sleep(0.05)",
        3,
        3,
    )
    .await;
    simple_rows(
        &direct,
        "BEGIN; ALTER TYPE p14.st RENAME TO _morm_retired_0123456789abcdef_st; \
         CREATE TYPE p14.st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE p14.t ALTER s TYPE p14.st USING s::text::p14.st; \
         ALTER TYPE p14._morm_retired_0123456789abcdef_st RENAME VALUE 'a' TO '_morm_retired_0123456789abcdef_a'; COMMIT",
    )
    .await;
    for max in [2, 1] {
        let db = pool_with(max, "stale_cooldown = \"60s\"\n").await;
        // Every client connection open and idle.
        let sleep = || session::rows(&db, "SELECT pg_sleep(0.2)");
        let (a, b) = tokio::join!(sleep(), sleep());
        a.unwrap();
        b.unwrap();
        assert_eq!(db.pool_stats().size, max as usize);
        let clock = stop_clock(&db);
        let _ = db.__runs();
        let e = qt(&db, "SELECT p14.f_declare('a')", &[]).await.unwrap_err();
        assert_eq!(pg_code(&e).as_deref(), Some("22P02"), "{e:?}");
        // Its first run, then C2's second, by the hook on the pool's
        // connections.
        let runs = db.__runs();
        let tail = &runs[runs.len() - 2..];
        if max == 2 {
            assert_ne!(tail[0], tail[1], "on the other idle connection: {runs:?}");
        } else {
            assert_eq!(tail[0], tail[1], "on its own: {runs:?}");
        }
        last_ms(&clock, Duration::from_secs(60));
        assert_eq!(db.pool_stats().cool_down_entries, 1, "still in it");
    }
    simple_rows(&direct, "DROP SCHEMA p14 CASCADE").await;
}
