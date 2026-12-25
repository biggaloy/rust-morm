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

use morm::convert::Free;
use morm::{Cache, Db, Error};
use morm_tests::session;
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
    let dsn = &target().dsn;
    let field = |key: &str| {
        dsn.split_whitespace()
            .find_map(|kv| kv.strip_prefix(key))
            .unwrap_or_else(|| panic!("MORM_TEST_DSN names no {key}"))
            .to_owned()
    };
    let caches = if caches_on() {
        ""
    } else {
        "statement_cache = 0\nshape_cache = 0\n"
    };
    let text = format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"postgres\"\nname = \"postgres\"\n\
         sslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = {max}\nstale_cooldown = \"1s\"\n{caches}",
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
    // added; the next call prepares under the salted marker.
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
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    everywhere(&db, column, 6, 2).await;
    let stats = db.pool_stats();
    assert_eq!(stats.salts_added, 1, "{stats:?}");
    let marker = stats.marker.unwrap();
    assert!(marker.starts_with(&format!("g{}.", n + 1)), "{marker}");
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
    // In the cool-down its calls return the XX000 at once.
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
