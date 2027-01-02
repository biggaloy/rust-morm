//! Step 14's stale statements and sessions straight to Postgres, outside a
//! transaction, on a real server: rows A1 to A4, the pool-wide actions, the
//! epoch, and every signal recognised in English and in German.
//!
//! Each case runs on a new database and a new pool whose connections ran its
//! statements before the case's own change, so no pending entry or
//! pool-wide action an earlier case made decides its outcome.

use std::time::Duration;

use futures_util::StreamExt;

use morm::__private::StaleClock;
use morm::convert::Free;
use morm::{Cache, Conn, Db, Error, Params};
use morm_tests::scene::{PLAIN, Scene, scene};
use morm_tests::session::{self, last_ms, stop_clock, text, window_ends};
use morm_tests::wait::{self, Gate};
use tokio_postgres::Client;

/// The languages each case runs in: the server's default, and German.
const LANGS: [Option<&str>; 2] = [None, Some("de_DE.utf8")];

async fn q<P: Params + ?Sized>(db: &Db, sql: &str, params: &P) -> morm::Result<String> {
    let rows = session::query(db, sql, params, Cache::Statement).await?;
    Ok(rows.first().map(|r| text(r, 0)).unwrap_or_default())
}

/// A test's database with `st` (`a`, `b`, `c`), a table `t` of it and a
/// table `s` of text, the pool on it, and the case's name.
async fn setup(name: &str, lang: Option<&str>, pool: &str) -> (Scene, Db) {
    let tag = format!("{name}_{}", lang.map_or("en", |l| &l[..2]));
    let s = scene(&tag, lang).await;
    s.sql(
        "CREATE TYPE st AS ENUM ('a', 'b', 'c'); \
         CREATE TABLE t (id int PRIMARY KEY, s st, ss st[], n integer); \
         INSERT INTO t VALUES (1, 'a', '{a,b}', 1), (2, 'b', '{b}', 2), (3, 'c', '{c}', 3); \
         CREATE TABLE s (id int PRIMARY KEY, c text); \
         INSERT INTO s VALUES (1, 'a'), (2, 'd')",
    )
    .await;
    let db = s.db(pool).await;
    (s, db)
}

/// SA's swap of `st`, by hand: renamed to a retired name, made again as
/// `('c', 'b', 'a', 'd')`, `t`'s columns moved to it; `relabel` renames the
/// kept type's labels; `reset` runs the reset and raises `<n>`, as a
/// migration's `tx` step does; `keep` keeps the old type.
async fn swap(client: &Client, keep: bool, relabel: bool, reset: bool) {
    let r = "0123456789abcdef";
    let old = if relabel {
        format!("_morm_retired_{r}_st")
    } else {
        "st_old".to_owned()
    };
    let mut sql = format!(
        "BEGIN; ALTER TYPE st RENAME TO {old}; \
         CREATE TYPE st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE t ALTER s TYPE st USING s::text::st, \
           ALTER ss TYPE st[] USING ss::text[]::st[]; "
    );
    if relabel {
        for label in ["a", "b", "c"] {
            sql.push_str(&format!(
                "ALTER TYPE {old} RENAME VALUE '{label}' TO \
                 '_morm_retired_{r}_{label}'; "
            ));
        }
    }
    if !keep {
        sql.push_str(&format!("DROP TYPE {old} CASCADE; "));
    }
    if reset {
        sql.push_str(RESET);
    }
    sql.push_str("COMMIT");
    morm_tests::simple_rows(client, &sql).await;
}

/// The reset every migration `tx` step ends with, and a raised `<n>`.
const RESET: &str = "CREATE SCHEMA IF NOT EXISTS _morm; \
     CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
     DROP OPERATOR _morm.### (int4, int4); \
     COMMENT ON SCHEMA _morm IS 'morm statement generation 2'; ";

/// A statement prepared on a plain client: its error's SQLSTATE and routine
/// after the change, as Postgres sends them, untranslated.
async fn signal(
    client: &Client,
    stmt: &tokio_postgres::Statement,
    params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
) -> (String, String) {
    let e = client.query(stmt, params).await.unwrap_err();
    let db = e.as_db_error().unwrap_or_else(|| panic!("{e}"));
    (
        db.code().code().to_owned(),
        db.routine().unwrap_or("").to_owned(),
    )
}

// ---------------------------------------------------------------------------
// T-0151: stale statements.

// covers: R-0718, R-1245, R-0764, R-0983, T-0151
#[tokio::test]
async fn after_a_swap_with_the_reset_and_relabel_cached_statements_give_the_new_answers() {
    for lang in LANGS {
        let (s, db) = setup("swap_reset", lang, "max = 2\n").await;
        let order = "SELECT ((($1::text)::st) < (($2::text)::st))::text";
        let constant = "SELECT ('a'::st < 'c'::st)::text";
        let cast = "SELECT (($1::text)::st)::text";
        let filter = "SELECT count(*) FROM t WHERE s = (($1::text)::st)";
        let any = "SELECT count(*) FROM t WHERE s = ANY((($1::text[])::st[]))";
        let insert = "INSERT INTO t (id, s) VALUES (($1::int4), (($2::text)::st))";
        let update = "UPDATE t SET s = (($1::text)::st) WHERE id = ($2::int4)";
        let column = "SELECT s FROM t WHERE id = ($1::int4)";
        assert_eq!(
            q(&db, order, &(Free("a"), Free("c"))).await.unwrap(),
            "true"
        );
        assert_eq!(q(&db, constant, &()).await.unwrap(), "true");
        q(&db, cast, &(Free("a"),)).await.unwrap();
        q(&db, filter, &(Free("a"),)).await.unwrap();
        q(&db, any, &(Free(&vec!["a".to_owned()]),)).await.unwrap();
        q(&db, insert, &(Free(&10_i32), Free("a"))).await.unwrap();
        q(&db, update, &(Free("b"), Free(&10_i32))).await.unwrap();
        session::query(&db, column, &(Free(&1_i32),), Cache::Statement)
            .await
            .unwrap();
        swap(&s.client().await, true, true, true).await;
        // The new type's answers, the new label included, with no error.
        assert_eq!(
            q(&db, order, &(Free("a"), Free("c"))).await.unwrap(),
            "false"
        );
        assert_eq!(q(&db, constant, &()).await.unwrap(), "false");
        assert_eq!(q(&db, cast, &(Free("d"),)).await.unwrap(), "d");
        assert_eq!(q(&db, filter, &(Free("a"),)).await.unwrap(), "1");
        assert_eq!(
            q(&db, any, &(Free(&vec!["d".to_owned(), "c".to_owned()]),))
                .await
                .unwrap(),
            "1"
        );
        q(&db, insert, &(Free(&11_i32), Free("d"))).await.unwrap();
        q(&db, update, &(Free("d"), Free(&10_i32))).await.unwrap();
        assert_eq!(q(&db, filter, &(Free("d"),)).await.unwrap(), "2");
        // The statement returning the swapped column gets 0A000 and
        // recovers by one fresh run.
        let before = db.pool_stats().stale_statements;
        session::query(&db, column, &(Free(&1_i32),), Cache::Statement)
            .await
            .unwrap();
        assert_eq!(db.pool_stats().stale_statements, before + 1, "{lang:?}");
    }
}

// covers: R-0718, R-1245, R-0983, T-0151
#[tokio::test]
async fn without_the_reset_a_stale_statement_recovers_by_one_fresh_run_and_its_signal_is_read_untranslated()
 {
    for lang in LANGS {
        // The old type dropped: XX000, from getTypeInputInfo or
        // getTypeOutputInfo, at every run of the old statement.
        let (s, db) = setup("dropped", lang, "max = 1\n").await;
        let cast = "SELECT (($1::text)::st)::text";
        let raw = s.client().await;
        let stmt = raw.prepare(cast).await.unwrap();
        q(&db, cast, &(Free("a"),)).await.unwrap();
        swap(&s.client().await, false, false, false).await;
        let (code, routine) = signal(&raw, &stmt, &[&"a"]).await;
        assert_eq!(code, "XX000", "{lang:?}");
        assert!(routine.starts_with("getType"), "{routine}");
        assert_eq!(q(&db, cast, &(Free("d"),)).await.unwrap(), "d");
        assert_eq!(db.pool_stats().stale_statements, 1, "once");
        assert_eq!(q(&db, cast, &(Free("a"),)).await.unwrap(), "a");
        assert_eq!(db.pool_stats().stale_statements, 1, "the cache was cleared");
        drop((s, db));
        // The old type kept: 22P02 from enum_in naming the old type, then the
        // fresh run; the order-sensitive and constant-only statements answer
        // by the old type, silently, which is why the reset exists.
        let (s, db) = setup("kept", lang, "max = 1\n").await;
        let order = "SELECT ((($1::text)::st) < (($2::text)::st))::text";
        let constant = "SELECT ('a'::st < 'c'::st)::text";
        let raw = s.client().await;
        let stmt = raw.prepare(cast).await.unwrap();
        let col = raw.prepare("SELECT s FROM t WHERE id = 1").await.unwrap();
        raw.query(&col, &[]).await.unwrap();
        q(&db, cast, &(Free("a"),)).await.unwrap();
        q(&db, order, &(Free("a"), Free("c"))).await.unwrap();
        q(&db, constant, &()).await.unwrap();
        swap(&s.client().await, true, false, false).await;
        assert_eq!(
            signal(&raw, &stmt, &[&"d"]).await,
            ("22P02".into(), "enum_in".into())
        );
        assert_eq!(
            signal(&raw, &col, &[]).await,
            ("0A000".into(), "RevalidateCachedQuery".into())
        );
        assert_eq!(q(&db, cast, &(Free("d"),)).await.unwrap(), "d");
        drop((s, db));
        // On a pool where nothing else ran, so no repair cleared its caches.
        let (s, db) = setup("kept_silent", lang, "max = 1\n").await;
        q(&db, order, &(Free("a"), Free("c"))).await.unwrap();
        q(&db, constant, &()).await.unwrap();
        swap(&s.client().await, true, false, false).await;
        assert_eq!(
            q(&db, order, &(Free("a"), Free("c"))).await.unwrap(),
            "true",
            "silent"
        );
        assert_eq!(q(&db, constant, &()).await.unwrap(), "true", "silent");
        drop((s, db));
        // The relabel alone: the order-sensitive statement gets a 22P02
        // naming the retired type and recovers; the constant one still
        // answers by the old type.
        let (s, db) = setup("relabel", lang, "max = 1\n").await;
        let raw = s.client().await;
        let stmt = raw.prepare(order).await.unwrap();
        raw.query(&stmt, &[&"a", &"c"]).await.unwrap();
        q(&db, order, &(Free("a"), Free("c"))).await.unwrap();
        swap(&s.client().await, true, true, false).await;
        assert_eq!(
            signal(&raw, &stmt, &[&"a", &"c"]).await,
            ("22P02".into(), "enum_in".into())
        );
        assert_eq!(
            q(&db, order, &(Free("a"), Free("c"))).await.unwrap(),
            "false"
        );
        drop((s, db));
        // The constant-only statement, on a pool of its own where nothing
        // else repaired anything, still answers by the old type.
        let (s, db) = setup("relabel_const", lang, "max = 1\n").await;
        q(&db, constant, &()).await.unwrap();
        swap(&s.client().await, true, true, false).await;
        assert_eq!(
            q(&db, constant, &()).await.unwrap(),
            "true",
            "as proof 14 recorded"
        );
    }
}

// covers: R-0718, R-1245, T-0151
#[tokio::test]
async fn with_the_old_type_kept_and_no_reset_each_stale_conversion_recovers_outside_a_transaction()
{
    // Each statement, the value it's cached with before the change, the one
    // after it and the answer; each on a pool of its own.
    let cases: [(&str, Arg, Arg, &str); 8] = [
        (
            "SELECT (($1::text)::st)::text",
            Arg::One("a"),
            Arg::One("d"),
            "d",
        ),
        (
            "SELECT ((($1::text[])::st[]))::text",
            Arg::List(&["a"]),
            Arg::List(&["d", "a"]),
            "{d,a}",
        ),
        (
            "SELECT (c::st)::text, (($1::text)::st)::text FROM s WHERE id = 2",
            Arg::One("a"),
            Arg::One("a"),
            "d",
        ),
        (
            "SELECT (c::st)::text FROM s WHERE id = ($1::int4)",
            Arg::Int(2),
            Arg::Int(2),
            "d",
        ),
        (
            "SELECT string_agg(x::st::text, ',') FROM unnest(($1::text[])) x",
            Arg::List(&["a"]),
            Arg::List(&["d", "a"]),
            "d,a",
        ),
        (
            "SELECT ((($1::text)::dst))::text",
            Arg::One("a"),
            Arg::One("d"),
            "d",
        ),
        (
            "SELECT ((($1::text)::cst)).v::text",
            Arg::One("(a)"),
            Arg::One("(d)"),
            "d",
        ),
        (
            "SELECT (($1::text)::st)::text || (($2::text)::kind)::text",
            Arg::Two("a", "x"),
            Arg::Two("x", "a"),
            "xa",
        ),
    ];
    for lang in LANGS {
        for (i, (sql, before, after, expected)) in cases.iter().enumerate() {
            let (s, db) = setup(&format!("conv{i}"), lang, "max = 1\n").await;
            s.sql(
                "CREATE TYPE kind AS ENUM ('x', 'y'); \
                 CREATE DOMAIN dst AS st; CREATE TYPE cst AS (v st); \
                 UPDATE s SET c = 'b' WHERE id = 2",
            )
            .await;
            before
                .run(&db, sql)
                .await
                .unwrap_or_else(|e| panic!("{sql}: {e}"));
            // The change keeps the old type, its domain and composite with
            // it, and s.c then holds a label only the new type has; the
            // last case exchanges two enums' names instead.
            let change = if i == 7 {
                "BEGIN; ALTER TYPE st RENAME TO tmp; ALTER TYPE kind RENAME TO st; \
                 ALTER TYPE tmp RENAME TO kind; COMMIT"
            } else {
                "BEGIN; ALTER TYPE st RENAME TO st_old; \
                 ALTER DOMAIN dst RENAME TO dst_old; ALTER TYPE cst RENAME TO cst_old; \
                 CREATE TYPE st AS ENUM ('c', 'b', 'a', 'd'); \
                 CREATE DOMAIN dst AS st; CREATE TYPE cst AS (v st); \
                 UPDATE s SET c = 'd' WHERE id = 2; COMMIT"
            };
            s.sql(change).await;
            let got = after
                .run(&db, sql)
                .await
                .unwrap_or_else(|e| panic!("{lang:?} {sql}: {e}"));
            assert_eq!(&got, expected, "{lang:?} {sql}");
            assert_eq!(db.pool_stats().stale_statements, 1, "{lang:?} {sql}: once");
            drop((s, db));
        }
    }
    // Spanish, with an enum named after a word of its message.
    let (s, db) = setup("entrada", Some("es_ES.utf8"), "max = 1\n").await;
    s.sql("CREATE TYPE entrada AS ENUM ('a', 'b')").await;
    let sql = "SELECT (($1::text)::entrada)::text";
    q(&db, sql, &(Free("a"),)).await.unwrap();
    s.sql(
        "BEGIN; ALTER TYPE entrada RENAME TO entrada_old; \
         CREATE TYPE entrada AS ENUM ('b', 'a', 'z'); COMMIT",
    )
    .await;
    assert_eq!(q(&db, sql, &(Free("z"),)).await.unwrap(), "z");
}

// covers: R-0718, R-1245, R-0983, T-0151, T-0153
#[tokio::test]
async fn a_bad_label_with_nothing_changed_costs_one_more_run_and_nothing_pool_wide() {
    for lang in LANGS {
        let (s, db) = setup("bad_label", lang, "max = 1\n").await;
        let cast = "SELECT (($1::text)::st)::text";
        let stored = "SELECT (c::st)::text FROM s WHERE id = ($1::int4)";
        q(&db, cast, &(Free("a"),)).await.unwrap();
        let pid = session::pid(&db).await;
        for label in ["zz", "st"] {
            let before = db.pool_stats();
            let e = q(&db, cast, &(Free(label),)).await.unwrap_err();
            let Error::Postgres(pg) = &e else {
                panic!("{e:?}")
            };
            assert_eq!(pg.code().unwrap().code(), "22P02", "{lang:?}");
            let after = db.pool_stats();
            assert_eq!(
                after.stale_statements,
                before.stale_statements + 1,
                "one more run"
            );
            assert_eq!(
                after.pool_actions_taken, before.pool_actions_taken,
                "nothing requested"
            );
            assert_eq!(after.stale_replacements, 0);
        }
        // Bad stored text a cached statement converts: the same.
        let e = q(&db, stored, &(Free(&2_i32),)).await.unwrap_err();
        assert!(
            matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
            "{e:?}"
        );
        assert_eq!(
            session::pid(&db).await,
            pid,
            "no connection opened or discarded"
        );
        // A client's label holding _morm_retired_: its 22P02 at once, with no
        // fresh run, nothing discarded, opened or requested.
        let before = db.pool_stats();
        let e = q(&db, cast, &(Free("_morm_retired_x"),)).await.unwrap_err();
        assert!(
            matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
            "{e:?}"
        );
        assert_eq!(db.pool_stats().stale_statements, before.stale_statements);
        assert_eq!(session::pid(&db).await, pid);
        drop(s);
    }
}

// covers: R-0718, R-0981, R-0983, T-0153
#[tokio::test]
async fn no_false_recovery() {
    let (s, db) = setup("no_false", None, "max = 1\n").await;
    // 42883 from SQL that was never cached: not retried.
    let e = session::rows(&db, "SELECT morm_no_such_function()")
        .await
        .unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "42883"),
        "{e:?}"
    );
    assert_eq!(db.pool_stats().stale_statements, 0);
    // The same through Cache::Statement, casting a parameter to `st`, and a
    // typo in such SQL: their first prepare fails, which is a fresh parse,
    // so neither is judged as a cached statement nor retried (review 1's
    // S14-5, R-0983).
    for (sql, code) in [
        ("SELECT morm_no_such_function(($1::st))", "42883"),
        ("SELECT nope FROM t WHERE s = ($1::st)", "42703"),
        ("SELECT (($1::text)::st)::text FROM t WHERE nope", "42703"),
    ] {
        let e = q(&db, sql, &(Free("a"),)).await.unwrap_err();
        assert!(
            matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == code),
            "{sql}: {e:?}"
        );
        assert_eq!(db.pool_stats().stale_statements, 0, "{sql}");
    }
    // A retried write applies once: a cached insert returning the column a
    // hand-run change moved gets 0A000, and its fresh run writes one row.
    let insert = "INSERT INTO t (id, s, n) VALUES (($1::int4), 'a', 1) RETURNING n";
    q(&db, insert, &(Free(&20_i32),)).await.unwrap();
    s.sql("ALTER TABLE t ALTER n TYPE bigint").await;
    q(&db, insert, &(Free(&21_i32),)).await.unwrap();
    assert_eq!(db.pool_stats().stale_statements, 1);
    let count = session::one(&db, "SELECT count(*) FROM t WHERE id = 21").await;
    assert_eq!(count, "1");
    // A call binding _morm_retired_ text whose cached statement gets 0A000
    // is answered by its fresh run: the parameter test takes only a 22P02.
    let both = "SELECT n, (($1::text) || 'x') FROM t WHERE id = 1";
    q(&db, both, &(Free("_morm_retired_x"),)).await.unwrap();
    s.sql("ALTER TABLE t ALTER n TYPE integer").await;
    q(&db, both, &(Free("_morm_retired_x"),)).await.unwrap();
    // A cast left on a type a hand-made swap kept without a relabel, given a
    // new label by a call whose other parameter's text holds
    // _morm_retired_: answered by its fresh run; given _morm_retired_x
    // itself: its 22P02 at once.
    let two = "SELECT (($1::text)::st)::text, ($2::text)";
    q(&db, two, &(Free("a"), Free("y"))).await.unwrap();
    swap(&s.client().await, true, false, false).await;
    assert_eq!(
        q(&db, two, &(Free("d"), Free("_morm_retired_x")))
            .await
            .unwrap(),
        "d"
    );
    let pid = session::pid(&db).await;
    let before = db.pool_stats().stale_statements;
    let e = q(&db, two, &(Free("_morm_retired_x"), Free("y")))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
        "{e:?}"
    );
    assert_eq!(session::pid(&db).await, pid);
    assert_eq!(
        db.pool_stats().stale_statements,
        before,
        "at once, no fresh run"
    );
    // A cached statement that casts no parameter, given bad stored text:
    // its 22P02 after one more run, with no generation raised.
    drop((s, db));
    let (s, db) = setup("no_false_stored", None, "max = 1\n").await;
    let stored = "SELECT (c::st)::text FROM s WHERE id = 1";
    q(&db, stored, &()).await.unwrap();
    s.sql("UPDATE s SET c = 'zz' WHERE id = 1").await;
    let e = q(&db, stored, &()).await.unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
        "{e:?}"
    );
    assert_eq!(db.pool_stats().stale_statements, 1);
    assert_eq!(db.pool_stats().pool_actions_taken, 0);
}

// ---------------------------------------------------------------------------
// T-0152, T-0311, T-0314: stale sessions straight to Postgres.

/// A gate on `s`'s database.
async fn gate(s: &Scene) -> Gate {
    Gate::new(s.client().await)
}

/// `n` connections of a pool on `s`'s database, each of which runs `sql`
/// once, so each has compiled what it calls; their backend pids.
async fn warm(s: &Scene, db: &Db, n: usize, sql: &str) -> Vec<i32> {
    let wrapped = format!(
        "SELECT pg_backend_pid(), ({sql}) IS NULL FROM {}",
        Gate::WAIT
    );
    let calls = futures_util::future::join_all((0..n).map(|_| session::rows(db, &wrapped)));
    let rows = gate(s).await.together(n, calls).await;
    let mut pids: Vec<i32> = rows.into_iter().map(|r| r.unwrap()[0].get(0)).collect();
    pids.sort_unstable();
    pids.dedup();
    assert_eq!(pids.len(), n);
    pids
}

/// A case's values.
#[derive(Clone, Copy)]
enum Arg {
    One(&'static str),
    Two(&'static str, &'static str),
    List(&'static [&'static str]),
    Int(i32),
}

impl Arg {
    async fn run(self, db: &Db, sql: &str) -> morm::Result<String> {
        match self {
            Arg::One(a) => q(db, sql, &(Free(a),)).await,
            Arg::Two(a, b) => q(db, sql, &(Free(a), Free(b))).await,
            Arg::List(l) => {
                let l: Vec<String> = l.iter().map(|s| (*s).to_owned()).collect();
                q(db, sql, &(Free(&l),)).await
            }
            Arg::Int(n) => q(db, sql, &(Free(&n),)).await,
        }
    }
}

/// Runs a cached call, through `Cache::Statement`.
async fn call(db: &Db, sql: &str) -> morm::Result<String> {
    q(db, sql, &()).await
}

// covers: R-0981, R-0982, R-1245, R-0975, T-0152, T-0311
#[tokio::test]
async fn a_stale_session_is_replaced_once_and_the_replace_action_reaches_the_rest_of_the_pool() {
    for lang in LANGS {
        let (s, db) = setup("declare", lang, "max = 4\nmin = 4\n").await;
        s.sql(
            "CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
             $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$",
        )
        .await;
        let f = "SELECT f_declare('a')";
        let old = warm(&s, &db, 4, f).await;
        swap(&s.client().await, true, true, false).await;
        // The first call after it is retried on a newly opened connection
        // and succeeds; the replace action its run asks for replaces every
        // connection opened before it, at its next checkout.
        assert_eq!(call(&db, f).await.unwrap(), "a", "{lang:?}");
        let stats = db.pool_stats();
        assert_eq!(stats.stale_replacements, 1, "{stats:?}");
        assert_eq!(stats.pool_actions_taken, 1, "{stats:?}");
        let now = warm(&s, &db, 4, f).await;
        assert!(now.iter().all(|p| !old.contains(p)), "{old:?} {now:?}");
        assert!(db.pool_stats().replaced_stale_generation >= 3);
        // No error on any later call; at most one action per stale_cooldown.
        for _ in 0..10 {
            assert_eq!(call(&db, f).await.unwrap(), "a");
        }
        assert_eq!(db.pool_stats().pool_actions_taken, 1);
        // A call whose own text holds _morm_retired_x gets its 22P02 as it
        // is, on the same connection, with nothing opened or requested.
        let pid = session::pid(&db).await;
        let e = q(
            &db,
            "SELECT f_declare(($1::text))",
            &(Free("_morm_retired_x"),),
        )
        .await
        .unwrap_err();
        assert!(
            matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
            "{e:?}"
        );
        assert_eq!(session::pid(&db).await, pid);
        assert_eq!(db.pool_stats().pool_actions_taken, 1);
    }
}

// covers: R-0981, R-1245, R-0983, T-0152
#[tokio::test]
async fn a_trigger_and_a_rowtype_function_compiled_before_a_change_are_answered_on_a_new_session() {
    for lang in LANGS {
        let (s, db) = setup("trigger", lang, "max = 3\nmin = 3\n").await;
        s.sql(
            "CREATE FUNCTION trg() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN IF NEW.s IS DISTINCT FROM OLD.s THEN NEW.n := NEW.n + 1; END IF; RETURN NEW; END $$; \
             CREATE TRIGGER t_upd BEFORE UPDATE ON t FOR EACH ROW EXECUTE FUNCTION trg(); \
             CREATE FUNCTION rowtype(i int) RETURNS text LANGUAGE plpgsql AS \
             $$ DECLARE r t%ROWTYPE; BEGIN SELECT * INTO r FROM t WHERE id = i; RETURN r.n::text; END $$",
        )
        .await;
        let write = "UPDATE t SET s = 'b' WHERE id = 3";
        let rowtype = "SELECT rowtype(1)";
        warm(&s, &db, 3, &format!("SELECT (SELECT 1 FROM (SELECT rowtype(1)) x) + 0 FROM (SELECT 1) y WHERE ({rowtype}) IS NOT NULL")).await;
        // Each connection fires the trigger once, too.
        let fire = format!(
            "WITH u AS (UPDATE t SET s = 'c' WHERE id = 3 RETURNING 1) SELECT {}",
            Gate::WAIT
        );
        let calls = futures_util::future::join_all((0..3).map(|_| session::rows(&db, &fire)));
        let rows = gate(&s).await.together(3, calls).await;
        rows.into_iter().for_each(|r| drop(r.unwrap()));
        call(&db, write).await.unwrap();
        call(&db, rowtype).await.unwrap();
        // A column type change by hand: the %ROWTYPE function's 42804.
        s.sql("ALTER TABLE t ALTER n TYPE bigint").await;
        let e = morm_tests::simple_rows(&s.client().await, rowtype).await;
        drop(e);
        assert_eq!(call(&db, rowtype).await.unwrap(), "1", "{lang:?}");
        assert!(db.pool_stats().stale_replacements >= 1);
        // The swap dropping the old type: the trigger's XX000 on every
        // write, answered once on a new connection.
        drop((s, db));
        let (s, db) = setup("trigger_drop", lang, "max = 3\nmin = 3\n").await;
        s.sql(
            "CREATE FUNCTION trg() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN IF NEW.s IS DISTINCT FROM OLD.s THEN NEW.n := NEW.n + 1; END IF; RETURN NEW; END $$; \
             CREATE TRIGGER t_upd BEFORE UPDATE ON t FOR EACH ROW EXECUTE FUNCTION trg()",
        )
        .await;
        call(&db, "UPDATE t SET s = 'b' WHERE id = 3")
            .await
            .unwrap();
        swap(&s.client().await, false, false, false).await;
        call(&db, "UPDATE t SET s = 'a' WHERE id = 3")
            .await
            .unwrap();
        let stats = db.pool_stats();
        assert!(stats.stale_replacements >= 1, "{stats:?}");
        assert!(
            stats.pool_actions_taken >= 1,
            "XX000 requests replace at the failure"
        );
        assert_eq!(
            session::one(&db, "SELECT s::text FROM t WHERE id = 3").await,
            "a"
        );
    }
}

// covers: R-0981, T-0152, T-0311
#[tokio::test]
async fn on_a_held_connection_a_stale_session_returns_schema_changed() {
    let (s, db) = setup("held", None, "max = 4\nmax_holds = 2\n").await;
    s.sql(
        "CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$",
    )
    .await;
    let held = db.hold().await.unwrap();
    let f = "SELECT f_declare('a')";
    session::query(&held, f, &(), Cache::Statement)
        .await
        .unwrap();
    swap(&s.client().await, true, true, false).await;
    let e = session::query(&held, f, &(), Cache::Statement)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::SchemaChanged), "{e:?}");
    assert_eq!(db.pool_stats().stale_replacements, 1, "replaced on release");
    held.release().await;
    // A held connection opened since the epoch's start: as it is.
    let held = db.hold().await.unwrap();
    let e = session::query(
        &held,
        "SELECT f_declare(($1::text))",
        &(Free("_morm_retired_x"),),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
        "{e:?}"
    );
    held.release().await;
}

// covers: R-0981, R-1262, T-0311, T-0314
#[tokio::test]
async fn an_epoch_replaces_each_old_connection_once_and_then_returns_the_error_until_it_ends() {
    let (s, db) = setup("epoch", None, "max = 4\nmin = 4\nstale_cooldown = \"1s\"\n").await;
    s.sql(
        "CREATE TABLE bad (v text); INSERT INTO bad VALUES ('_morm_retired_x'); \
         CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$",
    )
    .await;
    let f = &format!("SELECT f_bad() FROM {}", Gate::WAIT);
    let gate = gate(&s).await;
    warm(&s, &db, 4, "SELECT 1").await;
    // Four calls at once, one on each connection: every one fails.
    let round = || async {
        let calls = futures_util::future::join_all((0..4).map(|_| call(&db, f)));
        let r = gate.together(4, calls).await;
        assert!(r.iter().all(Result::is_err), "{r:?}");
    };
    // Stored text holding _morm_retired_x: each connection open at the
    // epoch's start is replaced once; its run on the new connection fails
    // too, so nothing is requested.
    let clock = stop_clock(&db);
    round().await;
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 4, "{stats:?}");
    assert_eq!(stats.pool_actions_taken, 0, "{stats:?}");
    assert_eq!(stats.size, 4, "slots never pass max");
    // Within that epoch, to its last millisecond, the next calls return the
    // 22P02 at once, with no connection opened.
    round().await;
    last_ms(&clock, Duration::from_secs(1));
    round().await;
    assert_eq!(
        db.pool_stats().stale_replacements,
        4,
        "nothing more this epoch"
    );
    // Once the epoch ends, the connections opened before the next epoch's
    // start are old in it.
    window_ends(&clock);
    round().await;
    assert_eq!(db.pool_stats().stale_replacements, 8);
    // A raised <n>, as a migration's tx step raises it, read at the next
    // failure, starts a new epoch at once, inside the old one's life: a
    // millisecond on, so the connections opened in that one are older.
    clock.advance(Duration::from_millis(1));
    s.sql(RESET).await;
    let epochs = db.pool_stats().stale_epochs;
    round().await;
    assert_eq!(db.pool_stats().stale_epochs, epochs + 1);
    assert_eq!(db.pool_stats().stale_replacements, 12);
    assert!(db.pool_stats().stale_epochs >= 3, "{:?}", db.pool_stats());
}

// covers: R-0981, T-0311
#[tokio::test]
async fn a_replacement_opens_in_the_slot_under_a_connection_limit_and_a_refused_open_suspends_the_epoch()
 {
    let (s, db) = setup("limit", None, "max = 2\nmin = 2\nstale_cooldown = \"1s\"\n").await;
    s.sql(
        "CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$",
    )
    .await;
    let user = morm_tests::endpoints().user.clone();
    let f = "SELECT f_declare('a')";
    warm(&s, &db, 2, f).await;
    let admin = morm_tests::connect().await;
    let changer = s.client().await;
    // Refuse every new connection: the call gets its 22P02, the epoch is
    // suspended, and further calls make no connection attempt.
    morm_tests::simple_rows(
        &admin,
        &format!("ALTER DATABASE {} ALLOW_CONNECTIONS false", s.name),
    )
    .await;
    swap(&changer, true, true, false).await;
    let clock = stop_clock(&db);
    let e = call(&db, f).await.unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
        "{e:?}"
    );
    let before = db.pool_stats();
    last_ms(&clock, Duration::from_secs(1));
    call(&db, f).await.unwrap_err();
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, before.stale_replacements);
    assert_eq!(stats.stale_epochs, before.stale_epochs, "the same epoch");
    morm_tests::simple_rows(
        &admin,
        &format!("ALTER DATABASE {} ALLOW_CONNECTIONS true", s.name),
    )
    .await;
    let _ = user;
    // With connections allowed again, once the epoch ends, the next call's
    // connection is replaced and the call succeeds.
    window_ends(&clock);
    assert_eq!(call(&db, f).await.unwrap(), "a");
}

/// The backends morm has on `s`'s database, by `pg_stat_activity`, without
/// the test's own clients, whose server processes end a moment after them.
async fn backends(s: &Scene) -> i64 {
    morm_tests::simple_rows(
        &s.client().await,
        &format!(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = '{}' \
             AND backend_type = 'client backend' AND application_name <> '{PLAIN}'",
            s.name
        ),
    )
    .await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap()
}

/// Waits until morm has at most `n` backends on `s`'s database: a closed
/// connection's server process takes a moment to end, and a connection kept
/// past its replacement never does.
async fn at_most_backends(s: &Scene, n: i64) {
    wait::until(&format!("at most {n} backends"), async || {
        backends(s).await <= n
    })
    .await;
}

// covers: R-0981, R-1262, T-0314
#[tokio::test]
async fn text_turned_into_a_retired_label_costs_what_stored_text_does_and_forty_statements_what_one_does()
 {
    // A function given lower($1) with _MORM_RETIRED_X, and one given
    // ($1::jsonb)->>'s' with {"s":"_morm_retired_x"}: neither bound value is
    // a text holding _morm_retired_, so each costs what a stored one does.
    let json = serde_json::json!({"s": "_morm_retired_x"});
    for case in ["lower", "jsonb"] {
        let (s, db) = setup(
            &format!("cost_{case}"),
            None,
            "max = 4\nmin = 4\nstale_cooldown = \"1s\"\n",
        )
        .await;
        s.sql(
            "CREATE FUNCTION f_conv(p text) RETURNS text LANGUAGE plpgsql AS \
             $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$",
        )
        .await;
        warm(&s, &db, 4, "SELECT 1").await;
        let gate = gate(&s).await;
        let lower = &format!("SELECT f_conv(lower(($1::text))) FROM {}", Gate::WAIT);
        let jsonb = &format!("SELECT f_conv((($1::jsonb)->>'s')) FROM {}", Gate::WAIT);
        let run = || async {
            if case == "lower" {
                q(&db, lower, &(Free("_MORM_RETIRED_X"),)).await
            } else {
                q(&db, jsonb, &(Free(&json),)).await
            }
        };
        let round = || async {
            let calls = futures_util::future::join_all((0..4).map(|_| run()));
            let r = gate.together(4, calls).await;
            for e in r {
                assert_eq!(code(&e.unwrap_err()).as_deref(), Some("22P02"), "{case}");
            }
        };
        let clock = stop_clock(&db);
        round().await;
        assert_eq!(db.pool_stats().stale_replacements, 4, "{case}");
        at_most_backends(&s, 4).await;
        round().await;
        last_ms(&clock, Duration::from_secs(1));
        round().await;
        assert_eq!(
            db.pool_stats().stale_replacements,
            4,
            "{case}: the next calls in that epoch return it at once"
        );
        at_most_backends(&s, 4).await;
        window_ends(&clock);
        round().await;
        assert_eq!(
            db.pool_stats().stale_replacements,
            8,
            "{case}: once it ends"
        );
    }
    // Forty statements at once cost no more connections than one.
    let (s, db) = setup(
        "cost_forty",
        None,
        "max = 4\nmin = 4\nstale_cooldown = \"60s\"\n",
    )
    .await;
    s.sql(
        "CREATE FUNCTION f_conv(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$",
    )
    .await;
    warm(&s, &db, 4, "SELECT 1").await;
    let texts: Vec<String> = (0..40)
        .map(|i| format!("SELECT f_conv(lower(($1::text))) AS c{i}"))
        .collect();
    // The one that gets the momentary extra stops before it opens it, until
    // the other three are replaced. They open in their slots, each once its
    // old connection's server process has ended. The other order, the next
    // replacement deciding while the extra's old connection is slow to exit,
    // is in slow_exits.rs.
    let pause = morm::__private::pause_extra_open(&db);
    let peak = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
    let watch = {
        let peak = std::sync::Arc::clone(&peak);
        let client = s.client().await;
        let count = format!(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = '{}' \
             AND backend_type = 'client backend' AND application_name <> '{PLAIN}'",
            s.name
        );
        tokio::spawn(async move {
            loop {
                let n: i64 = morm_tests::simple_rows(&client, &count).await[0]
                    .get(0)
                    .unwrap()
                    .parse()
                    .unwrap();
                peak.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
    };
    // Twice: as the epoch starts, and in its last millisecond.
    let clock = stop_clock(&db);
    for in_last_ms in [false, true] {
        if in_last_ms {
            last_ms(&clock, Duration::from_secs(60));
        }
        let calls = futures_util::future::join_all(
            texts.iter().map(|t| q(&db, t, &(Free("_MORM_RETIRED_X"),))),
        );
        let (r, ()) = tokio::join!(calls, async {
            if !in_last_ms {
                wait::within("the extra about to open", pause.reached()).await;
                wait::until("the other three replaced", async || {
                    db.pool_stats().stale_replacements == 3
                })
                .await;
                pause.release();
            }
        });
        assert!(r.iter().all(Result::is_err));
        assert_eq!(
            db.pool_stats().stale_replacements,
            4,
            "as for one statement: each old connection once"
        );
    }
    watch.abort();
    assert!(
        futures_util::FutureExt::now_or_never(pause.reached()).is_none(),
        "one extra, and never a second"
    );
    assert!(
        peak.load(std::sync::atomic::Ordering::SeqCst) <= 5,
        "never past max + 1"
    );
}

// ---------------------------------------------------------------------------
// T-0311's remaining cases straight to Postgres.

/// How often `pattern` is in the server's log up to now.
async fn logged(pattern: &str) -> usize {
    wait::log_so_far(&morm_tests::connect().await)
        .await
        .matches(pattern)
        .count()
}

/// The role the connection-limit cases log in as, with `CONNECTION LIMIT`
/// at `limit`.
async fn limited_role(limit: u32) -> &'static str {
    let admin = morm_tests::connect().await;
    morm_tests::simple_rows(
        &admin,
        &format!(
            "DO $$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 's14lim') THEN \
             CREATE ROLE s14lim LOGIN; END IF; END $$; \
             ALTER ROLE s14lim CONNECTION LIMIT {limit}"
        ),
    )
    .await;
    "s14lim"
}

/// A pool on the scene's database that logs in as `role`.
async fn db_as(s: &Scene, role: &str, pool: &str) -> Db {
    let e = morm_tests::endpoints();
    s.file(&s.config(pool).replace(
        &format!("user = \"{}\"", e.user),
        &format!("user = \"{role}\""),
    ));
    Db::connect().await.unwrap()
}

const F_DECLARE: &str = "CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$";
const F_BAD: &str = "CREATE TABLE bad (v text); INSERT INTO bad VALUES ('_morm_retired_x'); \
     CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$";
/// `slow_exit(n)` makes `n` temporary tables on the session that calls it,
/// which its server process drops as it exits, so that process ends well
/// after the client has closed the connection (review 3's S14-22).
const F_SLOW_EXIT: &str = "CREATE FUNCTION slow_exit(n int) RETURNS int LANGUAGE plpgsql AS \
     $$ BEGIN FOR i IN 1..n LOOP \
     EXECUTE format('CREATE TEMP TABLE slow_%s (a int, b text)', i); \
     END LOOP; RETURN n; END $$";

// covers: R-0981, T-0311
#[tokio::test]
async fn under_a_role_connection_limit_each_epoch_tries_the_extra_once_then_opens_in_the_slot() {
    let _disconnections = DISCONNECTIONS.lock().await;
    morm_tests::log_connections().await;
    wait::set_on_server("log_disconnections", "on").await;
    let role = limited_role(4).await;
    // A replacement whose open beside its old connection gets 53300: the old
    // connection is closed, the new one opens in its slot, the call succeeds
    // and the limit stays.
    let (s, first) = setup("limit_slot", None, "max = 1\n").await;
    drop(first);
    s.sql(&format!(
        "{F_DECLARE}; GRANT SELECT ON ALL TABLES IN SCHEMA public TO {role}"
    ))
    .await;
    let db = db_as(&s, role, "max = 4\nmin = 4\n").await;
    let f = "SELECT f_declare('a')";
    let old = warm(&s, &db, 4, f).await;
    // The open beside the old connection is refused, once, before that old
    // connection's end is logged. The server refuses an open only once its
    // process is counted against the limit, and that process is counted until
    // it has ended, so the open in the slot that follows may be refused too,
    // and is tried again. So what's counted is the refusals before the old
    // connection's end, exactly one, and the opens that succeeded.
    let refused = format!("too many connections for role \"{role}\"");
    let authorized = format!("connection authorized: user={role} database=");
    let attempts = async || (logged(&refused).await, logged(&authorized).await);
    let (r0, a0) = attempts().await;
    swap(&s.client().await, true, true, false).await;
    assert_eq!(call(&db, f).await.unwrap(), "a");
    assert_eq!(
        before_end(&old, &refused).await,
        r0 + 1,
        "the extra, tried once beside its old connection and refused"
    );
    let (r1, a1) = attempts().await;
    assert_eq!((a1 - a0) - (r1 - r0), 1, "one open succeeded");
    assert_eq!(db.pool_stats().stale_replacements, 1);
    assert_eq!(db.pool_stats().size, 4);
    assert_eq!(
        morm_tests::simple_rows(
            &s.client().await,
            &format!("SELECT rolconnlimit FROM pg_roles WHERE rolname = '{role}'")
        )
        .await[0]
            .get(0),
        Some("4"),
        "the limit is still in place"
    );
    drop((db, s));
    // Stored text holding _morm_retired_x on each of the four connections
    // open at the epoch's start, one after another: four replacements, the
    // first tried once beside its old connection and refused with 53300,
    // then in its slot, the other three in their slots, with no attempt
    // beside the old one.
    // Each of the four makes 400 temporary tables first, so its server
    // process exits slowly once closed: an open in its slot waits for that
    // exit, and the role limit never refuses it (review 3's S14-22).
    // `wait_timeout` bounds that wait, and a slow machine takes seconds to
    // drop the tables, so it's long here.
    let (s, first) = setup("limit_five", None, "max = 1\n").await;
    drop(first);
    s.sql(&format!(
        "{F_BAD}; {F_SLOW_EXIT}; GRANT SELECT ON ALL TABLES IN SCHEMA public TO {role}"
    ))
    .await;
    let db = db_as(
        &s,
        role,
        "max = 4\nmin = 4\nstale_cooldown = \"1s\"\nwait_timeout = \"60s\"\n",
    )
    .await;
    let old = warm(&s, &db, 4, "SELECT slow_exit(400)").await;
    // Four calls on those four connections at once, each stopped at a gate
    // of its own and let through once the one before has its answer, all
    // inside the epoch the first starts, on the stopped clock, which moves
    // to that epoch's last millisecond once it has started.
    let clock = stop_clock(&db);
    let mut gates = Vec::new();
    for k in 0..4 {
        let gate = Gate::numbered(s.client().await, k);
        gate.close().await;
        gates.push(gate);
    }
    let texts: Vec<String> = (0..4)
        .map(|k| format!("SELECT f_bad() FROM {}", Gate::wait_at(k)))
        .collect();
    let epochs = db.pool_stats().stale_epochs;
    let mut calls: futures_util::stream::FuturesUnordered<_> =
        texts.iter().map(|t| call(&db, t)).collect();
    tokio::select! {
        r = calls.next() => panic!("a call ended before its gate opened: {r:?}"),
        () = async {
            for gate in &gates {
                gate.reached(1).await;
            }
        } => {}
    }
    let mut before = attempts().await;
    for (k, gate) in gates.iter().enumerate() {
        gate.open().await;
        let r = calls.next().await.unwrap();
        assert!(r.is_err(), "{k}: {r:?}");
        let after = attempts().await;
        let (r, a) = (after.0 - before.0, after.1 - before.1);
        let refused_before = before.0;
        before = after;
        if k == 0 {
            assert_eq!(
                before_end(&old, &refused).await,
                refused_before + 1,
                "the first, tried once beside its old connection and refused"
            );
            last_ms(&clock, Duration::from_secs(1));
        } else {
            // The first's open succeeded, so no refused process was still
            // counted after it, and nothing else could refuse these.
            assert_eq!(r, 0, "{k}: in its slot, after its old one's slow exit");
        }
        assert_eq!(a - r, 1, "{k}: one open succeeded");
    }
    drop(calls);
    assert_eq!(db.pool_stats().stale_replacements, 4);
    assert_eq!(db.pool_stats().stale_epochs, epochs + 1, "one epoch");
    // Once the epoch has ended, the next replacement tries beside its old
    // connection first again, once.
    let old = warm(&s, &db, 4, "SELECT 1").await;
    window_ends(&clock);
    call(&db, "SELECT f_bad()").await.unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 5);
    assert_eq!(
        before_end(&old, &refused).await,
        before.0 + 1,
        "tried once beside its old connection again and refused"
    );
    let after = attempts().await;
    let (r, a) = (after.0 - before.0, after.1 - before.1);
    assert_eq!(a - r, 1, "one open succeeded");
    assert_eq!(db.pool_stats().size, 4);
    let admin = morm_tests::connect().await;
    morm_tests::simple_rows(&admin, "ALTER SYSTEM RESET log_disconnections").await;
    morm_tests::simple_rows(&admin, "SELECT pg_reload_conf()").await;
}

// covers: R-0981, R-0982, T-0311
#[tokio::test]
async fn the_new_connections_run_decides_what_a_replacement_requests() {
    // Cancelled by statement_timeout before the conversion: 57014, nothing
    // requested, the slot kept.
    let (s, db) = setup("run_timeout", None, "max = 3\nmin = 3\n").await;
    let pids = warm(&s, &db, 3, "SELECT 1").await;
    s.sql(&format!(
        "CREATE TABLE oldpids (pid int); INSERT INTO oldpids VALUES ({}); \
         CREATE FUNCTION f_slow(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN \
           IF NOT EXISTS (SELECT 1 FROM oldpids WHERE pid = pg_backend_pid()) THEN \
             PERFORM pg_sleep(600); END IF; \
           v := p; RETURN v::text; END $$",
        pids.iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join("), (")
    ))
    .await;
    assert_eq!(warm(&s, &db, 3, "SELECT f_slow('a')").await, pids);
    swap(&s.client().await, true, true, false).await;
    // For the connections opened from now on. It's an upper limit on what
    // morm itself runs on a new one too, each a read of a few catalog rows:
    // 2 s is far more than one takes, and the call sleeps that long here on
    // every run, so it isn't made longer.
    s.sql(&format!(
        "ALTER DATABASE {} SET statement_timeout = '2s'",
        s.name
    ))
    .await;
    let e = call(&db, "SELECT f_slow('a')").await.unwrap_err();
    assert_eq!(code(&e).as_deref(), Some("57014"), "{e:?}");
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 1, "{stats:?}");
    assert_eq!(
        (stats.pool_actions_taken, stats.pool_actions_deferred),
        (0, 0),
        "{stats:?}"
    );
    assert_eq!(stats.size, 3, "the slot kept");
    drop((db, s));
    // Past the conversion, a 23505: the caller gets it, replace requested.
    let (s, db) = setup("run_unique", None, "max = 3\nmin = 3\n").await;
    s.sql(
        "CREATE TABLE u (id int PRIMARY KEY); INSERT INTO u VALUES (1); CREATE TABLE flag (x int); \
         CREATE FUNCTION f_uniq(p text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN v := p; INSERT INTO u SELECT 1 FROM flag; RETURN v::text; END $$",
    )
    .await;
    warm(&s, &db, 3, "SELECT f_uniq('a')").await;
    s.sql("INSERT INTO flag VALUES (1)").await;
    swap(&s.client().await, true, true, false).await;
    let e = call(&db, "SELECT f_uniq('a')").await.unwrap_err();
    assert!(matches!(e, Error::Unique { .. }), "{e:?}");
    let stats = db.pool_stats();
    assert_eq!(
        (stats.stale_replacements, stats.pool_actions_taken),
        (1, 1),
        "{stats:?}"
    );
    drop((db, s));
    // An UPDATE matching one row, whose run returns only its tag: replace.
    let (s, db) = setup("run_update", None, "max = 3\nmin = 3\n").await;
    s.sql(F_DECLARE).await;
    warm(&s, &db, 3, "SELECT f_declare('a')").await;
    swap(&s.client().await, true, true, false).await;
    let n = db
        .run(
            morm::Query {
                text: "UPDATE s SET c = f_declare(($1::text)) WHERE id = 1",
                params: &(Free("b"),),
                cache: Cache::Statement,
                uncounted: false,
            },
            session::Count,
        )
        .await
        .unwrap();
    assert_eq!(n, 1);
    let stats = db.pool_stats();
    assert_eq!(
        (stats.stale_replacements, stats.pool_actions_taken),
        (1, 1),
        "{stats:?}"
    );
}

/// Runs `calls` from eight clients at once, three calls each in a round, for
/// `span` of `db`'s stopped clock, which moves on 50 ms in each round while
/// the first calls are in flight, before any of them is answered. So a round's
/// failures and replacements all happen at one time, every window and epoch
/// has its rounds, and a slow machine changes neither. Between rounds, samples
/// `pool_stats()`: each sample's time, replacements, epochs and actions taken.
async fn churn<F, Fut>(
    db: &Db,
    clock: &StaleClock,
    span: Duration,
    calls: F,
) -> Vec<(Duration, u64, u64, u64)>
where
    F: Fn(usize) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let start = clock.now();
    let sample = || {
        let st = db.pool_stats();
        (
            clock.now() - start,
            st.stale_replacements,
            st.stale_epochs,
            st.pool_actions_taken,
        )
    };
    let mut out = vec![sample()];
    while clock.now() - start < span {
        let first = 3 * out.len();
        let clients = futures_util::future::join_all((0..8).map(|c| {
            let calls = &calls;
            async move {
                for i in 0..3 {
                    calls(first + c + i).await;
                }
            }
        }));
        tokio::join!(clients, async { clock.advance(Duration::from_millis(50)) });
        out.push(sample());
    }
    out
}

/// The most a sampled counter rose in any span of `span`.
fn most_in(samples: &[(Duration, u64)], span: Duration) -> u64 {
    samples
        .iter()
        .map(|&(t, v)| {
            let later = samples
                .iter()
                .filter(|&&(u, _)| u >= t && u - t <= span)
                .map(|&(_, w)| w)
                .max()
                .unwrap_or(v);
            later - v
        })
        .max()
        .unwrap_or(0)
}

// covers: R-0981, R-1262, T-0311
#[tokio::test]
async fn eight_clients_over_ten_windows_replace_at_most_max_per_epoch() {
    let (s, db) = setup("eight", None, "max = 4\nmin = 4\nstale_cooldown = \"1s\"\n").await;
    s.sql(F_BAD).await;
    warm(&s, &db, 4, "SELECT 1").await;
    let clock = stop_clock(&db);
    let samples = churn(&db, &clock, Duration::from_millis(10_500), |_| async {
        let e = call(&db, "SELECT f_bad()").await.unwrap_err();
        assert_eq!(code(&e).as_deref(), Some("22P02"), "{e:?}");
    })
    .await;
    let st = db.pool_stats();
    assert!(st.stale_epochs >= 9, "{st:?}");
    assert!(st.stale_replacements <= 4 * st.stale_epochs, "{st:?}");
    let reps: Vec<(Duration, u64)> = samples.iter().map(|s| (s.0, s.1)).collect();
    assert!(
        most_in(&reps, Duration::from_secs(1)) <= 8,
        "at most twice max in any span of stale_cooldown"
    );
    assert!(st.size <= 4, "{st:?}");
}

// covers: R-0981, R-0982, T-0311
#[tokio::test]
async fn a_record_shape_function_fed_two_shapes_in_turn_costs_at_most_max_per_epoch_and_one_action_per_window()
 {
    let (s, db) = setup(
        "shapes",
        None,
        "max = 4\nmin = 4\nstale_cooldown = \"1s\"\n",
    )
    .await;
    s.sql(
        "CREATE TABLE ti (n int); INSERT INTO ti VALUES (1); \
         CREATE TABLE tb (n bigint); INSERT INTO tb VALUES (2); \
         CREATE FUNCTION rs(tbl text) RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE r record; BEGIN EXECUTE format('SELECT n FROM %I LIMIT 1', tbl) INTO r; \
            RETURN (r.n + 0)::text; END $$",
    )
    .await;
    warm(&s, &db, 4, "SELECT 1").await;
    let failed = std::sync::atomic::AtomicU64::new(0);
    let clock = stop_clock(&db);
    let samples = churn(&db, &clock, Duration::from_millis(10_500), |i| {
        let failed = &failed;
        let db = &db;
        async move {
            let t = if i % 2 == 0 { "ti" } else { "tb" };
            match q(db, "SELECT rs(($1::text))", &(Free(t),)).await {
                Ok(_) => {}
                Err(e) => {
                    assert_eq!(code(&e).as_deref(), Some("42804"), "{e:?}");
                    failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    })
    .await;
    let st = db.pool_stats();
    assert!(
        failed.load(std::sync::atomic::Ordering::Relaxed) > 0,
        "the shapes met"
    );
    assert!(st.stale_replacements <= 4 * st.stale_epochs, "{st:?}");
    assert!(
        st.stale_replacements <= 4 * st.pool_actions_taken.max(1) + 4,
        "at most max per replace action: {st:?}"
    );
    let actions: Vec<(Duration, u64)> = samples.iter().map(|s| (s.0, s.3)).collect();
    assert!(
        most_in(&actions, Duration::from_millis(950)) <= 1,
        "one replace action per window"
    );
    assert!(st.pool_actions_taken <= 11, "{st:?}");
}

// covers: R-0981, R-1245, T-0311
#[tokio::test]
async fn a_kept_types_stale_function_returns_its_error_until_the_rename_and_reset() {
    let (s, db) = setup("kept", None, "max = 1\n").await;
    s.sql(&format!(
        "{F_DECLARE}; \
         CREATE FUNCTION f_const() RETURNS text LANGUAGE plpgsql AS \
         $$ DECLARE v st; BEGIN v := 'a'; RETURN v::text; END $$; \
         CREATE TABLE k (id int, s st); INSERT INTO k VALUES (1, 'a'), (2, 'b'); \
         ALTER DATABASE {} SET log_statement = 'all'",
        s.name
    ))
    .await;
    drop(db);
    let db = s.db("max = 5\nmin = 5\nmax_holds = 1\n").await;
    let held = db.hold().await.unwrap();
    session::query(&held, "SELECT f_declare('a')", &(), Cache::Statement)
        .await
        .unwrap();
    let old = warm(&s, &db, 4, "SELECT f_declare('a') || f_const()").await;
    let own = s.client().await;
    morm_tests::simple_rows(&own, "SELECT f_const()").await;
    // Kept under another name, its labels not renamed, no reset.
    swap(&s.client().await, true, false, false).await;
    let reads = async || logged("pg_description").await;
    let read0 = reads().await;
    // A label only the new type has: the 22P02 naming the kept type, as it
    // is, at every call, on each old connection and the held one, with no
    // connection opened, no read of the _morm comment and nothing requested.
    let label = &format!("SELECT f_declare(($1::text)) FROM {}", Gate::WAIT);
    let gate = gate(&s).await;
    for _ in 0..3 {
        let arg = (Free("d"),);
        let calls = futures_util::future::join_all((0..4).map(|_| q(&db, label, &arg)));
        let r = gate.together(4, calls).await;
        for e in r {
            let e = e.unwrap_err();
            let Error::Postgres(pg) = &e else {
                panic!("{e:?}")
            };
            let m = pg.as_db_error().unwrap();
            assert_eq!(m.code().code(), "22P02");
            assert!(m.message().contains("st_old"), "{}", m.message());
        }
        let e = session::query(
            &held,
            "SELECT f_declare(($1::text))",
            &(Free("d"),),
            Cache::Statement,
        )
        .await
        .unwrap_err();
        assert_eq!(code(&e).as_deref(), Some("22P02"), "{e:?}");
    }
    assert_eq!(warm(&s, &db, 4, "SELECT 1").await, old, "the same backends");
    let st = db.pool_stats();
    assert_eq!(st.stale_replacements, 0, "{st:?}");
    assert_eq!(
        (st.pool_actions_taken, st.pool_actions_deferred),
        (0, 0),
        "{st:?}"
    );
    assert_eq!(reads().await, read0, "no read of the _morm comment");
    // On a connection opened after the swap, the same call answers.
    held.release().await;
    let fresh = s.db("max = 1\n").await;
    assert_eq!(
        q(&fresh, "SELECT f_declare(($1::text))", &(Free("d"),))
            .await
            .unwrap(),
        "d"
    );
    drop(fresh);
    // The kept type and its labels renamed with a random part: on a
    // connection of its own, the constant-label function answers with the
    // renamed label and no error.
    let r = "0123456789abcdef";
    let mut rename = format!("ALTER TYPE st_old RENAME TO _morm_retired_{r}_st; ");
    for l in ["a", "b", "c"] {
        rename.push_str(&format!(
            "ALTER TYPE _morm_retired_{r}_st RENAME VALUE '{l}' TO '_morm_retired_{r}_{l}'; "
        ));
    }
    morm_tests::simple_rows(&s.client().await, &rename).await;
    assert_eq!(
        morm_tests::simple_rows(&own, "SELECT f_const()").await[0].get(0),
        Some(format!("_morm_retired_{r}_a").as_str())
    );
    // Then the reset: the next such call on an old connection gets a 22P02
    // naming _morm_retired_, and is answered on its replacement, and so is
    // the constant-label function compiled before the swap, each on an old
    // connection of its own at once.
    s.sql(RESET).await;
    let constant = format!("SELECT f_const() FROM {}", Gate::WAIT);
    let arg = (Free("d"),);
    let both = futures_util::future::join(q(&db, label, &arg), call(&db, &constant));
    let (declared, constant) = gate.together(2, both).await;
    assert_eq!(declared.unwrap(), "d");
    assert_eq!(constant.unwrap(), "a");
    assert_eq!(db.pool_stats().stale_replacements, 2, "both were old");
    let fresh_db = s.db("max = 4\nmin = 4\n").await;
    // A column still on the kept type reads as its renamed labels, and a
    // query using an old label gets a 22P02 naming _morm_retired_, on a new
    // connection too.
    assert_eq!(
        call(
            &fresh_db,
            "SELECT string_agg(s::text, ',' ORDER BY id) FROM k"
        )
        .await
        .unwrap(),
        format!("_morm_retired_{r}_a,_morm_retired_{r}_b")
    );
    for pool in [&db, &fresh_db] {
        let e = call(pool, "SELECT count(*)::text FROM k WHERE s = 'a'")
            .await
            .unwrap_err();
        let Error::Postgres(pg) = &e else {
            panic!("{e:?}")
        };
        let m = pg.as_db_error().unwrap();
        assert_eq!(m.code().code(), "22P02");
        assert!(m.message().contains("_morm_retired_"), "{}", m.message());
    }
}

/// A server error's SQLSTATE, or `None` for any other error.
fn code(e: &Error) -> Option<String> {
    match e {
        Error::Postgres(pg) => pg.code().map(|c| c.code().to_owned()),
        _ => None,
    }
}

/// A composite `cmp` and a function with a `record` variable holding one,
/// as `mk()` returns it.
const RECORD_FN: &str = "CREATE TYPE cmp AS (a int, b text); \
     CREATE FUNCTION mk() RETURNS cmp LANGUAGE sql AS $$ SELECT ROW(1, 'x')::cmp $$; \
     CREATE FUNCTION recg() RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE r record; BEGIN r := mk(); RETURN r::text; END $$";

/// `cmp` kept under another name and made again, `mk()` with it.
const RECORD_REMADE: &str = "BEGIN; ALTER TYPE cmp RENAME TO cmp_old; \
     CREATE TYPE cmp AS (a int, b text); DROP FUNCTION mk(); \
     CREATE FUNCTION mk() RETURNS cmp LANGUAGE sql AS $$ SELECT ROW(1, 'x')::cmp $$; COMMIT";

// covers: R-0981, R-1245, R-0975, T-0152
#[tokio::test]
async fn a_record_variable_after_its_composite_is_made_again_is_answered_on_a_new_session() {
    for lang in LANGS {
        let (s, db) = setup("record", lang, "max = 3\nmin = 3\n").await;
        s.sql(RECORD_FN).await;
        let f = "SELECT recg()";
        let old = warm(&s, &db, 3, f).await;
        // On a plain client, the signal and its routine, untranslated.
        let plain = s.client().await;
        let stmt = plain.prepare(f).await.unwrap();
        plain.query(&stmt, &[]).await.unwrap();
        s.sql(RECORD_REMADE).await;
        assert_eq!(
            signal(&plain, &stmt, &[]).await,
            (
                "42804".to_owned(),
                "plpgsql_param_eval_generic_ro".to_owned()
            ),
            "{lang:?}"
        );
        // The first call after it is retried on a newly opened connection
        // and succeeds; the replace action replaces every other connection
        // opened before it, at its next checkout, once per stale_cooldown.
        assert_eq!(call(&db, f).await.unwrap(), "(1,x)", "{lang:?}");
        let stats = db.pool_stats();
        assert_eq!(stats.stale_replacements, 1, "{stats:?}");
        assert_eq!(stats.pool_actions_taken, 1, "{stats:?}");
        let now = warm(&s, &db, 3, f).await;
        assert!(now.iter().all(|p| !old.contains(p)), "{old:?} {now:?}");
        for _ in 0..10 {
            assert_eq!(call(&db, f).await.unwrap(), "(1,x)");
        }
        assert_eq!(db.pool_stats().pool_actions_taken, 1);
    }
}

/// A `BEGIN ATOMIC` function over a view, and the swap that drops and
/// makes both again in one transaction, left open: a call meanwhile waits
/// on the view's lock, and once it commits gets `XX000` `could not open
/// relation with OID`.
const ATOMIC_FN: &str = "CREATE TABLE base (x int); INSERT INTO base VALUES (1), (2); \
     CREATE VIEW v AS SELECT x FROM base; \
     CREATE FUNCTION fa() RETURNS bigint LANGUAGE sql BEGIN ATOMIC SELECT count(*) FROM v; END";
const ATOMIC_SWAP: &str = "BEGIN; DROP FUNCTION fa(); DROP VIEW v; \
     CREATE VIEW v AS SELECT x FROM base; \
     CREATE FUNCTION fa() RETURNS bigint LANGUAGE sql BEGIN ATOMIC SELECT count(*) FROM v; END";

/// Runs `call` while [`ATOMIC_SWAP`] is open, then commits it.
async fn during_atomic_swap<F: std::future::Future>(s: &Scene, call: F) -> F::Output {
    let swapper = s.client().await;
    morm_tests::simple_rows(&swapper, ATOMIC_SWAP).await;
    // Not the swapper itself: inside its transaction, pg_stat_activity is
    // read once.
    let watcher = s.client().await;
    let (out, ()) = tokio::join!(call, async {
        wait::blocked(&watcher).await;
        morm_tests::simple_rows(&swapper, "COMMIT").await;
    });
    out
}

// covers: R-1245, R-0718, T-0152
#[tokio::test]
async fn a_begin_atomic_functions_transient_xx000_is_retried_once_on_the_same_connection() {
    for lang in LANGS {
        let (s, db) = setup("atomic", lang, "max = 2\nmin = 2\nmax_holds = 1\n").await;
        s.sql(ATOMIC_FN).await;
        let f = "SELECT fa()";
        // On a plain client, the signal: XX000, its message an elog's,
        // never translated.
        let plain = s.client().await;
        let e = during_atomic_swap(&s, plain.query_one(f, &[]))
            .await
            .unwrap_err();
        let pg = e.as_db_error().unwrap();
        assert_eq!(pg.code().code(), "XX000");
        assert!(
            pg.message().starts_with("could not open relation with OID"),
            "{lang:?}: {}",
            pg.message()
        );
        let held = db.hold().await.unwrap();
        // Each call below meets the XX000 once, by the server's log.
        let transients = async || logged("could not open relation with OID").await;
        let before = transients().await;
        for round in 0..5 {
            // On the pool: one more run on the same connection answers.
            let r = during_atomic_swap(&s, call(&db, f)).await;
            assert_eq!(r.unwrap(), "2", "{lang:?} round {round}");
            // On a held connection: the same.
            let hpid = session::pid(&held).await;
            let r = during_atomic_swap(&s, session::query(&held, f, &(), Cache::Statement))
                .await
                .unwrap();
            assert_eq!(text(&r[0], 0), "2", "{lang:?} round {round}");
            assert_eq!(session::pid(&held).await, hpid, "the same connection");
        }
        assert_eq!(
            transients().await - before,
            10,
            "{lang:?}: each call met it once"
        );
        // Nothing replaced and no generation raised.
        let stats = db.pool_stats();
        assert_eq!(stats.stale_replacements, 0, "{stats:?}");
        assert_eq!(stats.pool_actions_taken, 0, "{stats:?}");
        assert_eq!(stats.pool_actions_deferred, 0, "{stats:?}");
        assert_eq!(stats.stale_epochs, 0, "{stats:?}");
        held.release().await;
    }
}

// covers: R-0981, R-1245, T-0152
#[tokio::test]
async fn on_a_held_connection_each_stale_session_returns_schema_changed_in_each_language() {
    for lang in LANGS {
        // The 22P02 of a DECLARE v st function, the 42804 of a %ROWTYPE
        // function and of a record variable, and a trigger's XX000.
        for case in ["declare", "rowtype", "record", "trigger"] {
            let (s, db) = setup(
                &format!("held_{case}"),
                lang,
                "max = 3\nmin = 3\nmax_holds = 1\n",
            )
            .await;
            s.sql(
                "CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
                 $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$; \
                 CREATE FUNCTION rowtype(i int) RETURNS text LANGUAGE plpgsql AS \
                 $$ DECLARE r t%ROWTYPE; BEGIN SELECT * INTO r FROM t WHERE id = i; RETURN r.n::text; END $$; \
                 CREATE FUNCTION trg() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN IF NEW.s IS DISTINCT FROM OLD.s THEN NEW.n := NEW.n + 1; END IF; RETURN NEW; END $$; \
                 CREATE TRIGGER t_upd BEFORE UPDATE ON t FOR EACH ROW EXECUTE FUNCTION trg()",
            )
            .await;
            s.sql(RECORD_FN).await;
            let (sql, change, sure) = match case {
                "declare" => ("SELECT f_declare('a')", "", false),
                "rowtype" => (
                    "SELECT rowtype(1)",
                    "ALTER TABLE t ALTER n TYPE bigint",
                    true,
                ),
                "record" => ("SELECT recg()", RECORD_REMADE, true),
                _ => ("UPDATE t SET s = 'b' WHERE id = 3", "", true),
            };
            let held = db.hold().await.unwrap();
            session::query(&held, sql, &(), Cache::Statement)
                .await
                .unwrap();
            let rest = warm(&s, &db, 2, "SELECT 1").await;
            match case {
                "declare" => swap(&s.client().await, true, true, false).await,
                "trigger" => swap(&s.client().await, false, false, false).await,
                _ => s.sql(change).await,
            }
            let sql = if case == "trigger" {
                "UPDATE t SET s = 'a' WHERE id = 3"
            } else {
                sql
            };
            let e = session::query(&held, sql, &(), Cache::Statement)
                .await
                .unwrap_err();
            assert!(matches!(e, Error::SchemaChanged), "{lang:?} {case}: {e:?}");
            held.release().await;
            let stats = db.pool_stats();
            assert_eq!(
                stats.stale_replacements, 1,
                "{lang:?} {case}: replaced on release"
            );
            // The 42804 and XX000 cases request replace for the rest of the
            // pool; the 22P02 requests nothing from a held connection.
            assert_eq!(
                stats.pool_actions_taken,
                u64::from(sure),
                "{lang:?} {case}: {stats:?}"
            );
            if sure {
                let now = warm(&s, &db, 2, "SELECT 1").await;
                assert!(now.iter().all(|p| !rest.contains(p)), "{lang:?} {case}");
            }
            // The next use answers on a new session.
            let held = db.hold().await.unwrap();
            session::query(&held, sql, &(), Cache::Statement)
                .await
                .unwrap_or_else(|e| panic!("{lang:?} {case}: {e:?}"));
            held.release().await;
        }
    }
}

// ---------------------------------------------------------------------------
// T-0317: the stale-session settings.

// covers: R-1262, T-0317
#[tokio::test]
async fn the_stale_session_settings_default_override_and_refuse_out_of_bounds_values() {
    let s = scene("settings", None).await;
    let db = s.db("").await;
    let st = db.pool_stats();
    assert_eq!(st.stale_cooldown, Duration::from_secs(60));
    assert_eq!(st.stale_cooldown_max, 64);
    assert_eq!(st.stale_pending_expiry, Some(Duration::from_secs(60)));
    assert_eq!(st.stale_pending_max, 64);
    drop(db);
    let set = "stale_cooldown = \"10m\"\nstale_cooldown_max = 4096\nstale_pending_expiry = \
               \"10m\"\nstale_pending_max = 4096\n";
    let st = s.db(set).await.pool_stats();
    assert_eq!(st.stale_cooldown, Duration::from_secs(600));
    assert_eq!((st.stale_cooldown_max, st.stale_pending_max), (4096, 4096));
    // Overridden in a profile, and by MORM_POOL_* for the startup pool.
    s.file(&format!(
        "{}\n[pools.jobs]\nstale_cooldown = \"2s\"\n",
        s.config("stale_cooldown = \"3s\"\n")
    ));
    assert_eq!(
        Db::connect().await.unwrap().pool_stats().stale_cooldown,
        Duration::from_secs(3)
    );
    assert_eq!(
        Db::connect_as("jobs")
            .await
            .unwrap()
            .pool_stats()
            .stale_cooldown,
        Duration::from_secs(2)
    );
    // SAFETY: the scene holds its lock while the environment changes.
    unsafe { std::env::set_var("MORM_POOL_STALE_COOLDOWN", "4s") };
    let st = Db::connect().await.unwrap().pool_stats();
    unsafe { std::env::remove_var("MORM_POOL_STALE_COOLDOWN") };
    assert_eq!(st.stale_cooldown, Duration::from_secs(4));
    for off in [
        "stale_pending_expiry = \"off\"",
        "stale_pending_expiry = \"0s\"",
        "stale_pending_max = 0",
    ] {
        s.file(&s.config(&format!("{off}\n")));
        let db = Db::connect().await.unwrap();
        let st = db.pool_stats();
        assert!(
            st.stale_pending_expiry.is_none() || st.stale_pending_max == 0,
            "{off}"
        );
    }
    s.file(&s.config("stale_cooldown_max = 1\n"));
    Db::connect().await.unwrap();
    for (bad, key) in [
        ("stale_cooldown = \"500ms\"", "stale_cooldown"),
        ("stale_cooldown = \"0s\"", "stale_cooldown"),
        ("stale_cooldown = 0", "stale_cooldown"),
        ("stale_cooldown = \"off\"", "stale_cooldown"),
        ("stale_cooldown = \"11m\"", "stale_cooldown"),
        ("stale_cooldown_max = 0", "stale_cooldown_max"),
        ("stale_cooldown_max = 4097", "stale_cooldown_max"),
        ("stale_pending_max = 4097", "stale_pending_max"),
        ("stale_pending_expiry = \"11m\"", "stale_pending_expiry"),
        ("stale_pending_expiry = 0", "stale_pending_expiry"),
        ("stale_pending_expiry = \"0\"", "stale_pending_expiry"),
        ("stale_cooldown = 60", "stale_cooldown"),
        ("stale_first_failure_max = 64", "stale_first_failure_max"),
    ] {
        s.file(&s.config(&format!("{bad}\n")));
        let Err(Error::Config { message }) = Db::connect().await else {
            panic!("{bad}: refused");
        };
        assert!(message.contains(key), "{bad}: {message}");
    }
    s.file(&format!(
        "{}\n[pools.jobs]\nstale_first_failure_max = 64\n",
        s.config("")
    ));
    let Err(Error::Config { message }) = Db::connect_as("jobs").await else {
        panic!("refused in a profile");
    };
    assert!(
        message.contains("stale_first_failure_max") && message.contains("removed"),
        "{message}"
    );
}

/// Where `pid`'s first line holding `what` is in the server's log, by its
/// `[pid]` prefix, which the default `log_line_prefix` writes.
fn log_at(log: &str, pid: i32, what: &str) -> Option<usize> {
    let tag = format!("[{pid}]");
    log.lines()
        .position(|l| l.contains(&tag) && l.contains(what))
}

/// The lines on which `new`'s start and `old`'s end are in the server's log,
/// once both are there: the old server process writes its own as it ends, a
/// moment after the client closed the connection.
async fn start_and_end(new: i32, old: i32) -> (usize, usize) {
    let mut lines = None;
    wait::until(
        &format!("the log of {new}'s start and {old}'s end"),
        async || {
            let log = morm_tests::server_log();
            lines =
                log_at(&log, new, "connection authorized").zip(log_at(&log, old, "disconnection"));
            lines.is_some()
        },
    )
    .await;
    lines.unwrap()
}

/// The lines with `what` in the server's log before the first of `pids` to
/// disconnect did, once one of them has.
async fn before_end(pids: &[i32], what: &str) -> usize {
    let mut lines = None;
    wait::until(
        &format!("the log of the end of one of {pids:?}"),
        async || {
            let log = morm_tests::server_log();
            let end = pids
                .iter()
                .filter_map(|pid| log_at(&log, *pid, "disconnection"))
                .min();
            lines = end.map(|end| log.lines().take(end).filter(|l| l.contains(what)).count());
            lines.is_some()
        },
    )
    .await;
    lines.unwrap()
}

/// Held by each test that turns `log_disconnections` on and resets it, so
/// one's reset never lands inside another's wait for its log lines.
static DISCONNECTIONS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The per-process budget's numerator on the target: `max_connections`
/// less the reserved slots and the margin of five.
async fn budget_numerator() -> u32 {
    let admin = morm_tests::connect().await;
    let rows = morm_tests::simple_rows(
        &admin,
        "SELECT current_setting('max_connections')::int \
         - current_setting('superuser_reserved_connections')::int \
         - coalesce(current_setting('reserved_connections', true), '0')::int - 5",
    )
    .await;
    rows[0].get(0).unwrap().parse().unwrap()
}

// covers: R-0981, T-0311
#[tokio::test]
async fn at_max_a_replacement_is_the_momentary_extra_while_the_budget_has_room_and_in_the_slot_once_it_is_full()
 {
    let _disconnections = DISCONNECTIONS.lock().await;
    morm_tests::log_connections().await;
    let admin = morm_tests::connect().await;
    wait::set_on_server("log_disconnections", "on").await;
    let f = "SELECT f_declare('a') || ':' || pg_backend_pid()";
    // The pool at its max of one; then the budget at one too, by `processes`
    // set to the budget's numerator, so no extra fits beside it.
    // In the third case the old connection first makes 800 temporary
    // tables, so its server process exits slowly once closed: the new one
    // still opens only after it has gone (review 3's S14-22).
    let whole = budget_numerator().await;
    for (name, pool, room, slow) in [
        ("slot_room", "max = 1\nmin = 1\n".to_owned(), true, false),
        (
            "slot_full",
            format!("max = 1\nmin = 1\nprocesses = {whole}\n"),
            false,
            false,
        ),
        (
            "slot_full_slow",
            // The wait for that exit is bounded by `wait_timeout`.
            format!("max = 1\nmin = 1\nprocesses = {whole}\nwait_timeout = \"60s\"\n"),
            false,
            true,
        ),
    ] {
        let (s, db) = setup(name, None, &pool).await;
        assert_eq!(db.__limits().1, 1, "{name}");
        s.sql(F_DECLARE).await;
        s.sql(F_SLOW_EXIT).await;
        let first = call(&db, f).await.unwrap();
        let old: i32 = first.split(':').nth(1).unwrap().parse().unwrap();
        if slow {
            assert_eq!(
                call(&db, "SELECT slow_exit(800)::text").await.unwrap(),
                "800"
            );
        }
        swap(&s.client().await, true, true, false).await;
        let answer = call(&db, f).await.unwrap();
        let (label, new) = answer.split_once(':').unwrap();
        let new: i32 = new.parse().unwrap();
        assert_eq!(label, "a", "{name}");
        assert_ne!(new, old, "{name}: answered on a new connection");
        let stats = db.pool_stats();
        assert_eq!(stats.stale_replacements, 1, "{name}: {stats:?}");
        assert_eq!(stats.size, 1, "{name}: the slots stay at max");
        // The order in the log: beside the old connection, the new one is
        // authorized before the old one disconnects; in its slot, after.
        let (opened, closed) = start_and_end(new, old).await;
        assert_eq!(
            opened < closed,
            room,
            "{name}: opened at line {opened}, closed at line {closed}"
        );
        drop((db, s));
    }
    morm_tests::simple_rows(&admin, "ALTER SYSTEM RESET log_disconnections").await;
    morm_tests::simple_rows(&admin, "SELECT pg_reload_conf()").await;
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn two_pools_on_one_server_share_the_budgets_room_for_a_momentary_extra() {
    // Review 1's S14-7: two pools whose max values leave the budget room for
    // one connection. While one pool holds the momentary extra, as its
    // replacement does between its open and the old connection's close, the
    // other's replacement opens in its slot, so together they never pass the
    // process's budget; once it's given back, the other may take it.
    let _disconnections = DISCONNECTIONS.lock().await;
    morm_tests::log_connections().await;
    let admin = morm_tests::connect().await;
    wait::set_on_server("log_disconnections", "on").await;
    // A budget of 3 for this process: the numerator over its third.
    let whole = budget_numerator().await;
    let processes = whole / 3;
    let (s, a) = setup(
        "two_pools",
        None,
        &format!("max = 1\nmin = 1\nprocesses = {processes}\n\n[pools.b]\nmax = 1\nmin = 1\n"),
    )
    .await;
    let b = a.pool("b").await.unwrap();
    assert_eq!((a.__limits().1, b.__limits().1), (1, 1));
    // Two of three: room for one extra, which either pool may take, but not
    // both.
    assert!(morm::__private::take_extra(&b));
    assert!(
        !morm::__private::take_extra(&a),
        "b's extra fills the budget"
    );
    morm::__private::give_extra(&b);
    assert!(morm::__private::take_extra(&a), "a's extra now");
    assert!(!morm::__private::take_extra(&b));
    // With a's extra held, b's stale connection is replaced in its slot:
    // the old one closes before the new one opens.
    s.sql(F_DECLARE).await;
    let f = "SELECT f_declare('a') || ':' || pg_backend_pid()";
    let first = call(&b, f).await.unwrap();
    let old: i32 = first.split(':').nth(1).unwrap().parse().unwrap();
    swap(&s.client().await, true, true, false).await;
    let answer = call(&b, f).await.unwrap();
    let (label, new) = answer.split_once(':').unwrap();
    let new: i32 = new.parse().unwrap();
    assert_eq!(label, "a");
    assert_ne!(new, old, "answered on a new connection");
    assert_eq!(b.pool_stats().stale_replacements, 1);
    let (opened, closed) = start_and_end(new, old).await;
    assert!(
        closed < opened,
        "in its slot: closed at line {closed}, opened at line {opened}"
    );
    // b's replacement gave back nothing it didn't take: a's extra still
    // holds the room until a gives it back.
    assert!(!morm::__private::take_extra(&b));
    morm::__private::give_extra(&a);
    assert!(morm::__private::take_extra(&b));
    morm::__private::give_extra(&b);
    drop((b, a, s));
    morm_tests::simple_rows(&admin, "ALTER SYSTEM RESET log_disconnections").await;
    morm_tests::simple_rows(&admin, "SELECT pg_reload_conf()").await;
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn a_call_dropped_while_its_replacement_opens_the_extra_gives_the_extra_back() {
    // Review 2's S14-16: a call dropped, as by a timeout, while its
    // replacement opens the momentary extra gives back the pool's bit and
    // the budget's count every pool on the server shares. Then the pool
    // opens an extra again, and every pool on the server has its full room.
    let _disconnections = DISCONNECTIONS.lock().await;
    // A budget of 3 for this process: two pools at max 1, room for one
    // extra.
    let whole = budget_numerator().await;
    let processes = whole / 3;
    let (s, a) = setup(
        "extra_dropped",
        None,
        &format!("max = 1\nmin = 1\nprocesses = {processes}\n\n[pools.b]\nmax = 1\nmin = 1\n"),
    )
    .await;
    let b = a.pool("b").await.unwrap();
    assert_eq!((a.__limits().1, b.__limits().1), (1, 1));
    assert!(morm::__private::take_extra(&b), "room for one extra");
    morm::__private::give_extra(&b);
    s.sql(F_DECLARE).await;
    let f = "SELECT f_declare('a') || ':' || pg_backend_pid()";
    let first = call(&a, f).await.unwrap();
    let old: i32 = first.split(':').nth(1).unwrap().parse().unwrap();
    let pause = morm::__private::pause_extra_open(&a);
    // The two calls below are in one epoch: its start and its last
    // millisecond.
    let clock = stop_clock(&a);
    swap(&s.client().await, true, true, false).await;
    // The stale call's replacement stops before its open of the extra, and
    // the call is dropped there.
    wait::dropped_once(call(&a, f), pause.reached()).await;
    let stats = a.pool_stats();
    assert_eq!(stats.stale_replacements, 0, "{stats:?}");
    // Both given back: the other pool has its full room ...
    assert!(
        morm::__private::take_extra(&b),
        "the other pool's room given back"
    );
    morm::__private::give_extra(&b);
    // ... and this pool's next replacement opens the extra again (it stops
    // at the pause only on that path): the epoch is neither suspended nor
    // are its extras ended.
    pause.release();
    last_ms(&clock, Duration::from_secs(60));
    let answer = call(&a, f).await.unwrap();
    wait::within("the extra opened again", pause.reached()).await;
    let (label, new) = answer.split_once(':').unwrap();
    let new: i32 = new.parse().unwrap();
    assert_eq!(label, "a");
    assert_ne!(new, old, "answered on a new connection");
    let stats = a.pool_stats();
    assert_eq!(stats.stale_replacements, 1, "{stats:?}");
    assert_eq!(stats.stale_epochs, 1, "the same epoch: {stats:?}");
    // Given back after that open too, once the old connection's server
    // process has ended.
    wait::until("the extra given back", async || {
        morm::__private::take_extra(&b)
    })
    .await;
    morm::__private::give_extra(&b);
    assert!(morm::__private::take_extra(&a));
    morm::__private::give_extra(&a);
    drop((b, a, s));
}

// covers: R-0981, R-0650, R-0652, T-0311
#[tokio::test]
async fn a_pool_started_while_an_extra_fills_the_budget_waits_for_it_then_opens_unmarked() {
    // Review 3's S14-23, the owner's choice (b): a budget of 3, two pools at
    // max 1, and one's momentary extra open. A third pool, which would find
    // nothing left only because of that extra, waits until it's given back,
    // then opens at max 1 with no mark over the budget; a fourth, which then
    // finds the pools' max values filling the budget, keeps 1 over it with
    // the warning, and isn't refused.
    let _disconnections = DISCONNECTIONS.lock().await;
    let whole = budget_numerator().await;
    let processes = whole / 3;
    let (s, a) = setup(
        "extra_wait",
        None,
        &format!(
            "max = 1\nmin = 1\nprocesses = {processes}\n\n[pools.b]\nmax = 1\nmin = 1\n\n\
             [pools.c]\nmax = 1\nmin = 1\n\n[pools.d]\nmax = 1\nmin = 1\n"
        ),
    )
    .await;
    let b = a.pool("b").await.unwrap();
    assert_eq!((a.__limits().1, b.__limits().1), (1, 1));
    assert!(morm::__private::take_extra(&a), "room for one extra");
    let capture = morm_core::warn::Capture::start();
    let c = {
        let c = a.pool("c");
        let mut c = std::pin::pin!(c);
        assert!(
            tokio::time::timeout(Duration::from_millis(500), c.as_mut())
                .await
                .is_err(),
            "c waits while a's extra fills the budget"
        );
        morm::__private::give_extra(&a);
        wait::within("c starting once the extra is given back", c)
            .await
            .unwrap()
    };
    assert_eq!(c.__limits().1, 1);
    let warnings = capture.finish();
    assert!(
        warnings
            .iter()
            .all(|w| !w.contains("over the connection budget")),
        "{warnings:?}"
    );
    let capture = morm_core::warn::Capture::start();
    let d = a
        .pool("d")
        .await
        .expect("d opens, keeping 1 over the budget");
    assert_eq!(d.__limits().1, 1);
    let warnings = capture.finish();
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("pool `d` keeps 1 connection over the connection budget")),
        "{warnings:?}"
    );
    drop((d, c, b, a, s));
}
