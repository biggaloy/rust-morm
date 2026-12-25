//! Step 14's stale statements and sessions straight to Postgres, outside a
//! transaction, on a real server: rows A1 to A4, the pool-wide actions, the
//! epoch, and every signal recognised in English and in German.
//!
//! Each case runs on a new database and a new pool whose connections ran its
//! statements before the case's own change, so no pending entry or
//! pool-wide action an earlier case made decides its outcome.

use std::time::Duration;

use morm::convert::Free;
use morm::{Cache, Db, Error, Params};
use morm_tests::scene::{Scene, scene};
use morm_tests::session::{self, text};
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

/// `n` connections, each of which runs `sql` once, so each has compiled
/// what it calls; their backend pids.
async fn warm(db: &Db, n: usize, sql: &str) -> Vec<i32> {
    let wrapped = format!("SELECT pg_backend_pid(), ({sql}) IS NULL FROM pg_sleep(0.2)");
    let rows = futures_util::future::join_all((0..n).map(|_| session::rows(db, &wrapped))).await;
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
        let old = warm(&db, 4, f).await;
        swap(&s.client().await, true, true, false).await;
        // The first call after it is retried on a newly opened connection
        // and succeeds; the replace action its run asks for replaces every
        // connection opened before it, at its next checkout.
        assert_eq!(call(&db, f).await.unwrap(), "a", "{lang:?}");
        let stats = db.pool_stats();
        assert_eq!(stats.stale_replacements, 1, "{stats:?}");
        assert_eq!(stats.pool_actions_taken, 1, "{stats:?}");
        let now = warm(&db, 4, f).await;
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
        warm(&db, 3, &format!("SELECT (SELECT 1 FROM (SELECT rowtype(1)) x) + 0 FROM (SELECT 1) y WHERE ({rowtype}) IS NOT NULL")).await;
        // Each connection fires the trigger once, too.
        let rows = futures_util::future::join_all((0..3).map(|_| {
            session::rows(
                &db,
                "WITH u AS (UPDATE t SET s = 'c' WHERE id = 3 RETURNING 1) SELECT pg_sleep(0.2)",
            )
        }))
        .await;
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
    let f = "SELECT f_bad() FROM pg_sleep(0.2)";
    warm(&db, 4, "SELECT 1").await;
    // Four calls at once, one on each connection: every one fails.
    let round = || async {
        let r = futures_util::future::join_all((0..4).map(|_| call(&db, f))).await;
        assert!(r.iter().all(Result::is_err), "{r:?}");
    };
    // Stored text holding _morm_retired_x: each connection open at the
    // epoch's start is replaced once; its run on the new connection fails
    // too, so nothing is requested.
    round().await;
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 4, "{stats:?}");
    assert_eq!(stats.pool_actions_taken, 0, "{stats:?}");
    assert_eq!(stats.size, 4, "slots never pass max");
    // Within that epoch, the next calls return the 22P02 at once, with no
    // connection opened.
    round().await;
    round().await;
    assert_eq!(
        db.pool_stats().stale_replacements,
        4,
        "nothing more this epoch"
    );
    // Once the epoch ends, the connections opened before the next epoch's
    // start are old in it.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    round().await;
    assert_eq!(db.pool_stats().stale_replacements, 8);
    // A raised <n>, as a migration's tx step raises it, read at the next
    // failure, starts a new epoch at once, inside the old one's life.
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
    warm(&db, 2, f).await;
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
    let e = call(&db, f).await.unwrap_err();
    assert!(
        matches!(&e, Error::Postgres(pg) if pg.code().unwrap().code() == "22P02"),
        "{e:?}"
    );
    let replaced = db.pool_stats().stale_replacements;
    call(&db, f).await.unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, replaced);
    morm_tests::simple_rows(
        &admin,
        &format!("ALTER DATABASE {} ALLOW_CONNECTIONS true", s.name),
    )
    .await;
    let _ = user;
    // With connections allowed again, once the epoch ends, the next call's
    // connection is replaced and the call succeeds.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(call(&db, f).await.unwrap(), "a");
}

/// The backends on a database, by `pg_stat_activity`, morm's and the
/// test's own.
async fn backends(s: &Scene) -> i64 {
    morm_tests::simple_rows(
        &s.client().await,
        &format!(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = '{}' \
             AND backend_type = 'client backend'",
            s.name
        ),
    )
    .await[0]
        .get(0)
        .unwrap()
        .parse::<i64>()
        .unwrap()
        - 1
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
        warm(&db, 4, "SELECT 1").await;
        let run = || async {
            if case == "lower" {
                q(
                    &db,
                    "SELECT f_conv(lower(($1::text))) FROM pg_sleep(0.2)",
                    &(Free("_MORM_RETIRED_X"),),
                )
                .await
            } else {
                q(
                    &db,
                    "SELECT f_conv((($1::jsonb)->>'s')) FROM pg_sleep(0.2)",
                    &(Free(&json),),
                )
                .await
            }
        };
        let round = || async {
            let r = futures_util::future::join_all((0..4).map(|_| run())).await;
            for e in r {
                assert_eq!(code(&e.unwrap_err()).as_deref(), Some("22P02"), "{case}");
            }
        };
        round().await;
        assert_eq!(db.pool_stats().stale_replacements, 4, "{case}");
        assert!(backends(&s).await <= 4, "{case}");
        round().await;
        round().await;
        assert_eq!(
            db.pool_stats().stale_replacements,
            4,
            "{case}: the next calls in that epoch return it at once"
        );
        assert!(backends(&s).await <= 4, "{case}");
        tokio::time::sleep(Duration::from_millis(1100)).await;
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
    warm(&db, 4, "SELECT 1").await;
    let texts: Vec<String> = (0..40)
        .map(|i| format!("SELECT f_conv(lower(($1::text))) AS c{i}"))
        .collect();
    let peak = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
    let watch = {
        let (peak, name) = (std::sync::Arc::clone(&peak), s.name.clone());
        let client = s.client().await;
        tokio::spawn(async move {
            loop {
                let n: i64 = morm_tests::simple_rows(
                    &client,
                    &format!(
                        "SELECT count(*) FROM pg_stat_activity WHERE datname = '{name}' \
                         AND backend_type = 'client backend'"
                    ),
                )
                .await[0]
                    .get(0)
                    .unwrap()
                    .parse()
                    .unwrap();
                peak.fetch_max(n - 1, std::sync::atomic::Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
    };
    let r = futures_util::future::join_all(
        texts.iter().map(|t| q(&db, t, &(Free("_MORM_RETIRED_X"),))),
    )
    .await;
    watch.abort();
    assert!(r.iter().all(Result::is_err));
    assert_eq!(
        db.pool_stats().stale_replacements,
        4,
        "as for one statement: each old connection once"
    );
    assert!(
        peak.load(std::sync::atomic::Ordering::SeqCst) <= 5,
        "never past max + 1"
    );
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
        let old = warm(&db, 3, f).await;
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
        let now = warm(&db, 3, f).await;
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
    let (out, ()) = tokio::join!(call, async {
        tokio::time::sleep(Duration::from_millis(300)).await;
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
        let transients = || {
            morm_tests::server_log()
                .matches("could not open relation with OID")
                .count()
        };
        let before = transients();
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
        assert_eq!(transients() - before, 10, "{lang:?}: each call met it once");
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
            let rest = warm(&db, 2, "SELECT 1").await;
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
                let now = warm(&db, 2, "SELECT 1").await;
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
