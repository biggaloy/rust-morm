//! Step 14 on a real server: the statement caches, the casts every parameter
//! carries, fragments, typed errors and decoding after a column type change.
//!
//! Each test makes a database of its own, so the caches, pending entries and
//! pool-wide actions of one never decide another's outcome. They write
//! `morm.toml` and set `MORM_CONFIG`, so each holds one lock for its run.

use std::path::PathBuf;
use std::sync::Arc;

use morm::convert::Free;
use morm::{Cache, Db, Error, Params};
use morm_tests::session::{self, text};
use morm_tests::wait::{self, Gate};
use morm_tests::{connect, endpoints, simple_rows};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// One test's database and config.
struct Scene {
    _serial: MutexGuard<'static, ()>,
    dir: PathBuf,
    name: String,
}

async fn scene(name: &str) -> Scene {
    let serial = SERIAL.lock().await;
    let dir = std::env::temp_dir().join(format!("morm-s14-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let admin = connect().await;
    let db = format!("morm_s14_{name}");
    simple_rows(
        &admin,
        &format!("DROP DATABASE IF EXISTS {db} WITH (FORCE)"),
    )
    .await;
    simple_rows(&admin, &format!("CREATE DATABASE {db}")).await;
    Scene {
        _serial: serial,
        dir,
        name: db,
    }
}

impl Scene {
    /// Opens a pool on this test's database over the target's socket, with
    /// `pool` as its `[pool]` settings.
    async fn db(&self, pool: &str) -> Db {
        let e = endpoints();
        let path = self.dir.join("morm.toml");
        std::fs::write(
            &path,
            format!(
                "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"{}\"\nsslmode = \
                 \"disable\"\n\n[pool]\nmin = 1\n{pool}",
                e.socket.0.display(),
                e.socket.1,
                e.user,
                self.name
            ),
        )
        .unwrap();
        // SAFETY: every test in this binary holds SERIAL while it reads or
        // writes the environment.
        unsafe { std::env::set_var("MORM_CONFIG", &path) };
        Db::connect().await.unwrap()
    }

    /// A plain client on this test's database, for setup and checks.
    async fn client(&self) -> Client {
        let e = endpoints();
        morm_tests::connect_to(&format!(
            "host={} port={} user={} dbname={}",
            e.socket.0.display(),
            e.socket.1,
            e.user,
            self.name
        ))
        .await
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        // SAFETY: as in `scene`.
        unsafe { std::env::remove_var("MORM_CONFIG") };
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn q<P: Params + ?Sized>(
    db: &Db,
    sql: &str,
    params: &P,
    cache: Cache,
) -> morm::Result<Vec<tokio_postgres::Row>> {
    session::query(db, sql, params, cache).await
}

/// The statements prepared on the pool's one connection, this query's own,
/// closed once it has run, aside.
async fn prepared(db: &Db) -> Vec<String> {
    session::rows(
        db,
        "SELECT statement FROM pg_prepared_statements \
         WHERE statement NOT LIKE '%pg_prepared_statements%' ORDER BY statement",
    )
    .await
    .unwrap()
    .iter()
    .map(|r| text(r, 0))
    .collect()
}

// ---------------------------------------------------------------------------
// The end-to-end check: random and repeated shapes, a result type change and
// an enum swap, outside a transaction.

// covers: R-0625, R-0703, R-0704, R-0705, R-0706, R-0707, R-0709, R-0757, R-0764, T-0072
#[tokio::test]
async fn under_random_and_repeated_shapes_fixed_statements_stay_cached_and_stale_ones_recover() {
    let s = scene("load").await;
    simple_rows(
        &s.client().await,
        "CREATE TYPE st AS ENUM ('a', 'b', 'c'); \
         CREATE TABLE t (id int PRIMARY KEY, n integer, s st); \
         INSERT INTO t SELECT i, i, 'a' FROM generate_series(1, 20) i",
    )
    .await;
    let db = Arc::new(
        s.db("max = 4\nstatement_cache = 8\nshape_cache = 6\n")
            .await,
    );
    let fixed = "SELECT n FROM t WHERE id = ($1::int4)";
    let mut tasks = Vec::new();
    for task in 0..8_u32 {
        let db = Arc::clone(&db);
        tasks.push(tokio::spawn(async move {
            for i in 0..200_u32 {
                let id = i32::try_from(i % 20 + 1).unwrap();
                let rows = q(&db, fixed, &(Free(&id),), Cache::Statement)
                    .await
                    .unwrap();
                assert_eq!(rows[0].get::<_, i32>(0), id);
                // A random one-off shape, then one of 20 repeated shapes.
                let one_off = format!(
                    "SELECT n FROM t WHERE id = ($1::int4) AND n > -{}",
                    task * 1000 + i
                );
                q(&db, &one_off, &(Free(&id),), Cache::Shape).await.unwrap();
                let repeated = format!("SELECT n FROM t WHERE id = ($1::int4) AND n > -{}", i % 20);
                q(&db, &repeated, &(Free(&id),), Cache::Shape)
                    .await
                    .unwrap();
            }
        }));
    }
    for t in tasks {
        t.await.unwrap();
    }
    // On every connection the fixed statement is still prepared, and the
    // shapes stay within shape_cache: one-off ones were never prepared.
    let prepared = format!(
        "SELECT count(*) FILTER (WHERE statement = 'SELECT n FROM t WHERE id = ($1::int4)'), \
         count(*) FROM pg_prepared_statements, {}",
        Gate::WAIT
    );
    let all = futures_util::future::join_all((0..4).map(|_| session::rows(&*db, &prepared)));
    for rows in Gate::new(s.client().await).together(4, all).await {
        let row = &rows.unwrap()[0];
        let (fixed, total): (i64, i64) = (row.get(0), row.get(1));
        // One more: this query's own, closed once it has run.
        assert!(fixed <= 1 && total <= 1 + 6 + 1, "{fixed} {total}");
    }
    // A change to the table's result type: the cached statement gets 0A000
    // and recovers, outside a transaction, with no error to the caller.
    simple_rows(&s.client().await, "ALTER TABLE t ALTER n TYPE bigint").await;
    for id in 1..=8_i32 {
        let rows = q(
            &db,
            "SELECT n FROM t WHERE id = ($1::int4)",
            &(Free(&id),),
            Cache::Statement,
        )
        .await
        .unwrap();
        assert_eq!(rows[0].get::<_, i64>(0), i64::from(id));
    }
    assert!(db.pool_stats().stale_statements >= 1);
    // An enum type swap made by hand, the old type kept with its labels
    // renamed and the reset run, as a migration's tx step does: the cached
    // statements give the new type's answers.
    let cast = "SELECT (($1::text)::st)::text";
    q(&db, cast, &(Free("b"),), Cache::Statement).await.unwrap();
    swap(&s.client().await, true, true, true).await;
    let rows = q(&db, cast, &(Free("d"),), Cache::Statement).await.unwrap();
    assert_eq!(text(&rows[0], 0), "d");
    let rows = q(
        &db,
        "SELECT s::text FROM t WHERE id = ($1::int4)",
        &(Free(&1_i32),),
        Cache::Statement,
    )
    .await
    .unwrap();
    assert_eq!(text(&rows[0], 0), "a");
}

/// SA's swap of `st`, by hand: renamed to a retired name, made again as
/// `('c', 'b', 'a', 'd')`, the table's column moved to it; `relabel`
/// renames the kept type's labels, `reset` runs the reset and raises the
/// generation, as a migration's `tx` step does; `keep` keeps the old type.
async fn swap(client: &Client, keep: bool, relabel: bool, reset: bool) {
    let random = "0123456789abcdef";
    let mut sql = format!(
        "BEGIN; ALTER TYPE st RENAME TO _morm_retired_{random}_st; \
         CREATE TYPE st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE t ALTER s TYPE st USING s::text::st; "
    );
    if relabel {
        for label in ["a", "b", "c"] {
            sql.push_str(&format!(
                "ALTER TYPE _morm_retired_{random}_st RENAME VALUE '{label}' TO \
                 '_morm_retired_{random}_{label}'; "
            ));
        }
    }
    if !keep {
        sql.push_str(&format!("DROP TYPE _morm_retired_{random}_st; "));
    }
    if reset {
        sql.push_str(
            "CREATE SCHEMA IF NOT EXISTS _morm; \
             CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
             DROP OPERATOR _morm.### (int4, int4); \
             COMMENT ON SCHEMA _morm IS 'morm statement generation 2'; ",
        );
    }
    sql.push_str("COMMIT");
    simple_rows(client, &sql).await;
}

// ---------------------------------------------------------------------------
// The two caches.

// covers: R-0703, R-0704, R-0705, R-0706, R-0707, R-0708, R-0709, R-0711, R-0713, R-0757, T-0072
#[tokio::test]
async fn shape_cache_keeps_client_chosen_shapes_away_from_statement_cache() {
    let s = scene("caches").await;
    let db = s
        .db("max = 1\nstatement_cache = 3\nshape_cache = 2\n")
        .await;
    let one = &(Free(&1_i32),);
    // A fixed statement is prepared at its first use.
    let f1 = "SELECT ($1::int4) + 1";
    q(&db, f1, one, Cache::Statement).await.unwrap();
    assert_eq!(prepared(&db).await, [f1]);
    // Random one-off shapes are never prepared and evict nothing.
    for i in 0..50 {
        q(
            &db,
            &format!("SELECT ($1::int4) + {i} + 100"),
            one,
            Cache::Shape,
        )
        .await
        .unwrap();
    }
    assert_eq!(prepared(&db).await, [f1]);
    // A shape is prepared the second time it's seen.
    let s1 = "SELECT ($1::int4) + 2";
    q(&db, s1, one, Cache::Shape).await.unwrap();
    assert_eq!(prepared(&db).await.len(), 1);
    q(&db, s1, one, Cache::Shape).await.unwrap();
    assert_eq!(prepared(&db).await.len(), 2);
    // A client repeating shapes churns shape_cache, never statement_cache:
    // evicted statements are closed.
    for _ in 0..3 {
        for i in 3..9 {
            let shape = format!("SELECT ($1::int4) + {i}");
            q(&db, &shape, one, Cache::Shape).await.unwrap();
            q(&db, &shape, one, Cache::Shape).await.unwrap();
        }
    }
    let now = prepared(&db).await;
    assert_eq!(now.len(), 1 + 2, "{now:?}");
    assert!(now.contains(&f1.to_owned()), "{now:?}");
    // statement_cache is bounded too.
    for i in 0..5 {
        q(
            &db,
            &format!("SELECT ($1::int4) * {i}"),
            one,
            Cache::Statement,
        )
        .await
        .unwrap();
    }
    let now = prepared(&db).await;
    assert_eq!(now.len(), 3 + 2, "{now:?}");
    // .limit(n) is a bound parameter: page sizes add no shapes.
    let limit = "SELECT g FROM generate_series(1, 100) g LIMIT ($1::int8)";
    for n in [5_i64, 10, 50, 7] {
        let rows = q(&db, limit, &(Free(&n),), Cache::Shape).await.unwrap();
        assert_eq!(rows.len(), n as usize);
    }
    let now = prepared(&db).await;
    assert_eq!(
        now.iter().filter(|s| s.contains("LIMIT")).count(),
        1,
        "{now:?}"
    );
    // One tag is one extra statement: the same SQL under two tags is
    // prepared twice.
    for tag in ["orders.list", "orders.export"] {
        let mut sql = String::new();
        morm::__private::push_tag(&mut sql, tag);
        sql.push_str("SELECT ($1::int4) - 1");
        q(&db, &sql, one, Cache::Shape).await.unwrap();
        q(&db, &sql, one, Cache::Shape).await.unwrap();
    }
    let now = prepared(&db).await;
    assert_eq!(
        now.iter()
            .filter(|s| s.ends_with("SELECT ($1::int4) - 1"))
            .count(),
        2,
        "{now:?}"
    );
    assert!(
        now.iter().any(|s| s.starts_with("/* orders.list */ ")),
        "{now:?}"
    );
    // With the caches off, nothing is prepared.
    drop(db);
    let off = s
        .db("max = 1\nstatement_cache = 0\nshape_cache = 0\n")
        .await;
    q(&off, f1, one, Cache::Statement).await.unwrap();
    q(&off, s1, one, Cache::Shape).await.unwrap();
    q(&off, s1, one, Cache::Shape).await.unwrap();
    assert!(prepared(&off).await.is_empty());
}

// ---------------------------------------------------------------------------
// Fragments and casts.

// covers: R-0433, R-1221, R-0723, T-0084
#[tokio::test]
async fn fragments_count_from_1_and_run_renumbered_with_their_casts() {
    let s = scene("fragments").await;
    let db = s.db("max = 1\n").await;
    let mut sql = String::from("SELECT count(*) FROM generate_series(1, 10) g WHERE ");
    let next =
        morm::__private::scan_fragment("g >= $1 AND g <= $2", 1, &["int4", "int4"], &mut sql)
            .unwrap();
    sql.push_str(" AND ");
    let next =
        morm::__private::scan_fragment("'$1' = '$1' AND g <> $1 -- $2", next, &["int4"], &mut sql)
            .unwrap();
    assert_eq!(next, 4);
    assert_eq!(
        sql,
        "SELECT count(*) FROM generate_series(1, 10) g WHERE g >= ($1::int4) AND g <= ($2::int4) \
         AND '$1' = '$1' AND g <> ($3::int4) -- $2"
    );
    // Borrowed &dyn Param values, not boxed.
    let (lo, hi, not): (i32, i32, i32) = (3, 8, 5);
    let values: [&dyn morm::Param; 3] = [&lo, &hi, &not];
    for cache in [Cache::Statement, Cache::Shape, Cache::None] {
        let rows = q(&db, &sql, &values[..], cache).await.unwrap();
        assert_eq!(rows[0].get::<_, i64>(0), 5, "{cache:?}");
    }
}

// covers: R-1221, R-0433, T-0281
#[tokio::test]
async fn a_string_continued_on_the_next_line_is_read_as_postgres_reads_it() {
    // Review 1's S14-1: whitespace holding a newline between two quoted parts
    // continues the string in the mode it started in, so no `$n` in the later
    // part is a parameter. Each fragment ends `|| $1`, its one real parameter.
    let s = scene("continued").await;
    let db = s.db("max = 1\n").await;
    let cases = [
        ("E'x'\n'\\' $1 \\''", "x' $1 'P"),
        ("E'x' -- c\n'\\' $1 \\''", "x' $1 'P"),
        ("e'x'\r\n\t'\\' $1 \\''", "x' $1 'P"),
        ("'x'\n'\\'", "x\\P"),
        ("'x' -- $1\n-- $1\n'$1'", "x$1P"),
        ("N'a'\n'b $1'", "ab $1P"),
        ("U&'a'\n'!0041 $1' UESCAPE '!'", "aA $1P"),
        ("(B'1'\n'0')::text", "10P"),
        ("(X'f'\n'0')::text", "11110000P"),
    ];
    for (part, want) in cases {
        let mut sql = String::from("SELECT ");
        morm::__private::scan_fragment(&format!("{part} || $1"), 1, &["text"], &mut sql).unwrap();
        assert_eq!(sql, format!("SELECT {part} || ($1::text)"), "{part:?}");
        let p = "P".to_owned();
        let values: [&dyn morm::Param; 1] = [&p];
        for cache in [Cache::Statement, Cache::None] {
            let rows = q(&db, &sql, &values[..], cache).await.unwrap();
            assert_eq!(text(&rows[0], 0), want, "{part:?} {cache:?}");
        }
    }
}

// covers: R-1221, R-1205
#[tokio::test]
async fn every_session_has_standard_conforming_strings_on_whatever_the_database_says() {
    // Review 1's S14-2 (a): morm sends standard_conforming_strings=on at
    // startup, which wins over the database's and the role's setting, so the
    // scanner and Postgres read `'\'` alike.
    let s = scene("strings").await;
    let admin = s.client().await;
    simple_rows(
        &admin,
        &format!(
            "ALTER DATABASE {} SET standard_conforming_strings = off",
            s.name
        ),
    )
    .await;
    let plain = s.client().await;
    let off = simple_rows(&plain, "SHOW standard_conforming_strings").await;
    assert_eq!(
        off[0].get(0),
        Some("off"),
        "a plain client gets the database's"
    );
    let db = s.db("max = 2\n").await;
    let on = session::rows(&db, "SHOW standard_conforming_strings")
        .await
        .unwrap();
    assert_eq!(text(&on[0], 0), "on");
    let mut sql = String::from("SELECT ");
    morm::__private::scan_fragment("'\\' || $1 || '\\'", 1, &["text"], &mut sql).unwrap();
    assert_eq!(sql, "SELECT '\\' || ($1::text) || '\\'");
    let p = "P".to_owned();
    let values: [&dyn morm::Param; 1] = [&p];
    for cache in [Cache::Statement, Cache::None] {
        let rows = q(&db, &sql, &values[..], cache).await.unwrap();
        assert_eq!(text(&rows[0], 0), "\\P\\", "{cache:?}");
    }
}

// covers: R-1220, R-0716, T-0282
#[tokio::test]
async fn a_cast_parameter_works_in_every_position() {
    let s = scene("positions").await;
    simple_rows(
        &s.client().await,
        "CREATE EXTENSION IF NOT EXISTS citext; \
         CREATE SCHEMA pt; CREATE TYPE pt.pair AS (n int8, m int8); \
         CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy'); \
         CREATE DOMAIN posint AS int4 CHECK (VALUE > 0); \
         CREATE TABLE ix (id serial PRIMARY KEY, c citext, b char(5), e mood, d posint); \
         INSERT INTO ix (c, b, e, d) SELECT 'v' || g, 'b' || (g % 1000), \
           (ARRAY['sad','ok','happy'])[1 + g % 3]::mood, g FROM generate_series(1, 5000) g; \
         CREATE INDEX ON ix (c); CREATE INDEX ON ix (b); CREATE INDEX ON ix (e); \
         CREATE INDEX ON ix (d); ANALYZE ix",
    )
    .await;
    let db = s.db("max = 1\n").await;
    let cases: &[(&str, &str)] = &[
        ("SELECT (($1::int8[])[1])::text", "{7,8}"),
        ("SELECT ((($1::text)::pt.pair).n)::text", "(7,8)"),
        ("SELECT (-($1::int8))::text", "7"),
        ("SELECT (($1::int8)::text)", "7"),
        (
            "SELECT count(*)::text FROM (SELECT g FROM generate_series(1, 20) g LIMIT ($1::int8)) x",
            "7",
        ),
        (
            "SELECT count(*)::text FROM (SELECT g FROM generate_series(1, 20) g OFFSET ($1::int8)) x",
            "7",
        ),
        (
            "SELECT count(*)::text FROM (SELECT g FROM generate_series(1, 20) g FETCH FIRST ($1::int8) ROWS ONLY) x",
            "7",
        ),
        ("SELECT (7 IN (($1::int8), 1))::text", "7"),
        ("SELECT (7 BETWEEN ($1::int8) AND 9)::text", "7"),
        ("SELECT (ARRAY[($1::int8), 1])::text", "7"),
        ("SELECT (ROW(($1::int8), 1))::text", "7"),
        ("SELECT (($1::text) COLLATE \"C\")", "x"),
        ("SELECT CAST(($1::int8) AS int4)::text", "7"),
        ("SELECT concat_ws(',', VARIADIC ($1::text[]))", "{a,b}"),
        (
            "SELECT ((($1::text)::timestamptz) AT TIME ZONE 'UTC')::text",
            "2026-01-01 00:00:00+00",
        ),
        ("SELECT (NOT ($1::bool))::text", "true"),
        ("SELECT (($1::text) IS NULL)::text", "x"),
    ];
    let expected = [
        "7",
        "7",
        "-7",
        "7",
        "7",
        "13",
        "7",
        "true",
        "true",
        "{7,1}",
        "(7,1)",
        "x",
        "7",
        "a,b",
        "2026-01-01 00:00:00",
        "false",
        "false",
    ];
    for (i, (sql, value)) in cases.iter().enumerate() {
        for cache in [Cache::Statement, Cache::None] {
            let rows = match *value {
                "{7,8}" => q(&db, sql, &(Free(&vec![7_i64, 8]),), cache).await,
                "{a,b}" => {
                    q(
                        &db,
                        sql,
                        &(Free(&vec!["a".to_owned(), "b".to_owned()]),),
                        cache,
                    )
                    .await
                }
                "true" => q(&db, sql, &(Free(&true),), cache).await,
                "7" => q(&db, sql, &(Free(&7_i64),), cache).await,
                other => q(&db, sql, &(Free(other),), cache).await,
            }
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
            assert_eq!(text(&rows[0], 0), expected[i], "{sql} {cache:?}");
        }
    }
    // With a generic plan, each uses an index: citext from a text carrier,
    // bpchar, an enum, a domain and = ANY of citext[].
    let held = db.hold().await.unwrap();
    session::rows(&held, "SET plan_cache_mode = force_generic_plan")
        .await
        .unwrap();
    session::rows(&held, "SET enable_seqscan = off")
        .await
        .unwrap();
    let plans: &[(&str, Vec<String>)] = &[
        (
            "EXPLAIN SELECT id FROM ix WHERE c = ($1::citext)",
            vec!["V7".into()],
        ),
        (
            "EXPLAIN SELECT id FROM ix WHERE b = ($1::bpchar)",
            vec!["b7".into()],
        ),
        (
            "EXPLAIN SELECT id FROM ix WHERE e = ($1::mood)",
            vec!["ok".into()],
        ),
        (
            "EXPLAIN SELECT id FROM ix WHERE d = ($1::posint)",
            vec!["7".into()],
        ),
    ];
    for (sql, value) in plans {
        let rows = q_held(&held, sql, &(Free(value[0].as_str()),)).await;
        let plan = rows.join("\n");
        assert!(
            plan.contains("Index") && !plan.contains("Seq Scan"),
            "{sql}: {plan}"
        );
    }
    let any = vec!["V7".to_owned(), "V8".to_owned()];
    let rows = q_held(
        &held,
        "EXPLAIN SELECT id FROM ix WHERE c = ANY(($1::citext[]))",
        &(Free(&any),),
    )
    .await;
    let plan = rows.join("\n");
    assert!(
        plan.contains("Index") && !plan.contains("Seq Scan"),
        "{plan}"
    );
    held.release().await;
}

async fn q_held<P: Params + ?Sized>(held: &morm::Held, sql: &str, params: &P) -> Vec<String> {
    session::query(held, sql, params, Cache::None)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
        .iter()
        .map(|r| text(r, 0))
        .collect()
}

// ---------------------------------------------------------------------------
// Typed errors.

// covers: R-0434, R-0208, T-0076
#[tokio::test]
async fn database_errors_come_back_typed() {
    let s = scene("errors").await;
    simple_rows(
        &s.client().await,
        "CREATE TABLE parent (id int PRIMARY KEY); \
         CREATE TABLE child (id int PRIMARY KEY, parent int REFERENCES parent, \
           name text NOT NULL, n int CONSTRAINT n_small CHECK (n < 10)); \
         CREATE UNIQUE INDEX \"__UNQ_child_name\" ON child (name); \
         INSERT INTO parent VALUES (1); INSERT INTO child VALUES (1, 1, 'a', 1); \
         CREATE TABLE r (id int PRIMARY KEY, v int); INSERT INTO r VALUES (1, 0), (2, 0)",
    )
    .await;
    let db = s.db("max = 4\nmax_holds = 2\n").await;
    let insert = "INSERT INTO child VALUES (($1::int4), ($2::int4), ($3::text), ($4::int4))";
    let e = q(
        &db,
        insert,
        &(Free(&2_i32), Free(&1_i32), Free("a"), Free(&1_i32)),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    let Error::Unique { constraint, field } = &e else {
        panic!("{e:?}")
    };
    assert_eq!((constraint.as_str(), *field), ("__UNQ_child_name", None));
    let e = morm::__private::with_unique_field(e, &[("__UNQ_child_name", &["name"])]);
    assert!(
        matches!(
            e,
            Error::Unique {
                field: Some("name"),
                ..
            }
        ),
        "{e:?}"
    );
    let e = q(
        &db,
        insert,
        &(Free(&3_i32), Free(&9_i32), Free("b"), Free(&1_i32)),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&e, Error::ForeignKey { constraint } if constraint == "child_parent_fkey"),
        "{e:?}"
    );
    let e = q(
        &db,
        "INSERT INTO child (id, parent, n) VALUES (($1::int4), 1, 1)",
        &(Free(&4_i32),),
        Cache::None,
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&e, Error::NotNull { column } if column == "name"),
        "{e:?}"
    );
    let e = q(
        &db,
        insert,
        &(Free(&5_i32), Free(&1_i32), Free("c"), Free(&99_i32)),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&e, Error::Check { constraint } if constraint == "n_small"),
        "{e:?}"
    );
    let e = q(
        &db,
        "SELECT ($1::int4) + 1",
        &(Free(&i32::MAX),),
        Cache::None,
    )
    .await
    .unwrap_err();
    assert!(matches!(e, Error::OutOfRange { field: None }), "{e:?}");
    // A NUL byte in text: Postgres refuses it, as InvalidText.
    let nul = "a\0b".to_owned();
    for cache in [Cache::Statement, Cache::None] {
        let e = q(&db, "SELECT ($1::text)", &(Free(&nul),), cache)
            .await
            .unwrap_err();
        assert!(matches!(e, Error::InvalidText { field: None }), "{e:?}");
    }
    // Errors that need a session's state, on held connections.
    let a = db.hold().await.unwrap();
    let b = db.hold().await.unwrap();
    session::rows(&a, "SET default_transaction_read_only = on")
        .await
        .unwrap();
    let e = session::rows(&a, "CREATE TEMP TABLE ro ()")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::ReadOnly), "{e:?}");
    session::rows(&a, "SET default_transaction_read_only = off")
        .await
        .unwrap();
    // A failed transaction's next statement.
    session::rows(&a, "BEGIN").await.unwrap();
    session::rows(&a, "SELECT 1 / 0").await.unwrap_err();
    let e = session::rows(&a, "SELECT 1").await.unwrap_err();
    assert!(matches!(e, Error::TransactionAborted), "{e:?}");
    session::rows(&a, "ROLLBACK").await.unwrap();
    // A lock not granted within lock_timeout.
    session::rows(&b, "BEGIN").await.unwrap();
    session::rows(&b, "LOCK TABLE r").await.unwrap();
    session::rows(&a, "SET lock_timeout = '100ms'")
        .await
        .unwrap();
    let e = session::rows(&a, "SELECT * FROM r").await.unwrap_err();
    assert!(matches!(e, Error::LockTimeout), "{e:?}");
    session::rows(&b, "ROLLBACK").await.unwrap();
    session::rows(&a, "SET lock_timeout = 0").await.unwrap();
    // A deadlock: each holds a row the other wants.
    session::rows(&a, "BEGIN").await.unwrap();
    session::rows(&b, "BEGIN").await.unwrap();
    session::rows(&a, "UPDATE r SET v = 1 WHERE id = 1")
        .await
        .unwrap();
    session::rows(&b, "UPDATE r SET v = 1 WHERE id = 2")
        .await
        .unwrap();
    let watcher = s.client().await;
    let (x, y) = tokio::join!(
        session::rows(&a, "UPDATE r SET v = 2 WHERE id = 2"),
        async {
            wait::blocked(&watcher).await;
            session::rows(&b, "UPDATE r SET v = 2 WHERE id = 1").await
        }
    );
    let failed: Vec<Error> = [x, y].into_iter().filter_map(Result::err).collect();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(matches!(failed[0], Error::Deadlock), "{failed:?}");
    session::rows(&a, "ROLLBACK").await.unwrap();
    session::rows(&b, "ROLLBACK").await.unwrap();
    // A serialization failure: two serializable writers of what the other
    // read.
    for h in [&a, &b] {
        session::rows(h, "BEGIN ISOLATION LEVEL SERIALIZABLE")
            .await
            .unwrap();
        session::rows(h, "SELECT sum(v) FROM r").await.unwrap();
    }
    session::rows(&a, "UPDATE r SET v = v + 1 WHERE id = 1")
        .await
        .unwrap();
    session::rows(&b, "UPDATE r SET v = v + 1 WHERE id = 2")
        .await
        .unwrap();
    session::rows(&a, "COMMIT").await.unwrap();
    let e = session::rows(&b, "COMMIT").await.unwrap_err();
    assert!(matches!(e, Error::Serialization), "{e:?}");
    a.release().await;
    b.release().await;
    // A connection lost under a statement.
    let killer = s.client().await;
    let sql = "SELECT pg_backend_pid(), pg_sleep(600)";
    let (r, _) = tokio::join!(session::rows(&db, sql), async {
        wait::sleeping(&killer, sql).await;
        simple_rows(
            &killer,
            &format!(
                "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE query = '{sql}'"
            ),
        )
        .await
    });
    let e = r.unwrap_err();
    assert!(
        matches!(e, Error::ConnectionLost { .. } | Error::Postgres(_)),
        "{e:?}"
    );
}

// covers: R-0434, R-0642, R-0697
#[tokio::test]
async fn a_transaction_past_transaction_timeout_is_transaction_timeout() {
    let s = scene("transaction_timeout").await;
    let major: u32 = simple_rows(&connect().await, "SHOW server_version_num").await[0]
        .get(0)
        .unwrap()
        .parse::<u32>()
        .unwrap()
        / 10000;
    let set = format!(
        "ALTER DATABASE {} SET transaction_timeout = '300ms'",
        s.name
    );
    if major < 17 {
        // transaction_timeout is Postgres 17's: before it, there's no such
        // setting, so no 25P04 can come.
        let e = connect().await.simple_query(&set).await.unwrap_err();
        assert_eq!(e.as_db_error().unwrap().code().code(), "42704", "{e:?}");
        return;
    }
    simple_rows(&connect().await, &set).await;
    let db = s.db("max = 2\n").await;
    // A statement's own transaction, longer than the limit: the server ends
    // the session with 25P04, which the caller gets typed.
    for cache in [Cache::None, Cache::Statement, Cache::None, Cache::Statement] {
        let e = q(
            &db,
            "SELECT pg_sleep(($1::float8))",
            &(Free(&600.0_f64),),
            cache,
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Error::TransactionTimeout), "{cache:?}: {e:?}");
    }
    // The same from a cached statement that casts a parameter to an enum:
    // the FATAL 25P04 ended the session, so it's a lost connection to the
    // stale-session machine, never a signal, and the caller gets
    // TransactionTimeout, not a fresh run's ConnectionLost (review 1's
    // S14-6).
    simple_rows(&s.client().await, "CREATE TYPE st AS ENUM ('a')").await;
    for cache in [Cache::Statement, Cache::Statement, Cache::Shape] {
        let e = q(
            &db,
            "SELECT pg_sleep(($1::float8))::text, ($2::st)::text",
            &(Free(&600.0_f64), Free("a")),
            cache,
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Error::TransactionTimeout), "{cache:?}: {e:?}");
        assert_eq!(db.pool_stats().stale_statements, 0, "{cache:?}");
    }
    // Each failed session was discarded, not reused (R-0642): the pool goes
    // on, on a new one.
    assert_eq!(session::one(&db, "SELECT 1").await, "1");

    // On a held connection the same FATAL 25P04 is TransactionTimeout too,
    // not ConnectionLost, and its slot is freed (R-0697, the part 2
    // questions' Q7): the next use opens a new session.
    let held = db.hold().await.unwrap();
    let pid = session::one(&held, "SELECT pg_backend_pid()").await;
    let size = db.pool_stats().size;
    for cache in [Cache::None, Cache::Statement] {
        let e = session::query(
            &held,
            "SELECT pg_sleep(($1::float8))",
            &(Free(&600.0_f64),),
            cache,
        )
        .await
        .unwrap_err();
        assert!(
            matches!(e, Error::TransactionTimeout),
            "held {cache:?}: {e:?}"
        );
    }
    assert_eq!(db.pool_stats().size, size - 1, "the slot is freed");
    assert_eq!(db.pool_stats().holds.len(), 1, "the hold still counts");
    assert_ne!(session::one(&held, "SELECT pg_backend_pid()").await, pid);
    held.release().await;
}

/// R-0434's model: a unique field, a unique pair and a unique expression.
#[morm::model(
    base = "bare",
    table = "uq",
    indexes(index(cols = "a, b", unique), index(expr = "lower(code)", unique))
)]
pub struct Uq {
    #[col(pk)]
    pub id: i32,
    #[col(unique)]
    pub email: String,
    pub a: i32,
    pub b: i32,
    pub code: String,
}

/// A write on `uq` through `Conn::run`, its `23505` mapped through the
/// model's unique indexes, as steps 17 to 19's writes pass them in.
async fn uq_insert(db: &Db, id: i32, email: &str, a: i32, code: &str) -> Error {
    let e = q(
        db,
        "INSERT INTO uq VALUES (($1::int4), ($2::text), ($3::int4), 0, ($4::text))",
        &(Free(&id), Free(email), Free(&a), Free(code)),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    morm::__private::with_unique_field(e, <Uq as morm::Model>::__UNIQUES)
}

// covers: R-0434
#[tokio::test]
async fn a_unique_violation_names_its_field_through_the_models_unique_indexes() {
    // #[model] lists every unique index with its fields, the primary key's
    // first, in a build with no morm_mgr.
    let uniques = <Uq as morm::Model>::__UNIQUES;
    let names: Vec<&str> = uniques.iter().map(|(n, _)| *n).collect();
    assert_eq!(uniques[0], ("uq_pkey", &["id"][..]), "{uniques:?}");
    let email = uniques
        .iter()
        .find(|(_, f)| *f == ["email"])
        .expect("email's index")
        .0;
    let pair = uniques
        .iter()
        .find(|(_, f)| *f == ["a", "b"])
        .expect("the pair's index")
        .0;
    let expr = uniques
        .iter()
        .find(|(n, f)| f.is_empty() && !n.ends_with("pkey"))
        .expect("the expression's index")
        .0;
    assert_eq!(uniques.len(), 4, "{names:?}");
    let s = scene("unique_field").await;
    simple_rows(
        &s.client().await,
        &format!(
            "CREATE TABLE uq (id int, email text NOT NULL, a int NOT NULL, b int NOT NULL, \
               code text NOT NULL, CONSTRAINT uq_pkey PRIMARY KEY (id), \
               CONSTRAINT \"{email}\" UNIQUE (email), CONSTRAINT \"{pair}\" UNIQUE (a, b)); \
             CREATE UNIQUE INDEX \"{expr}\" ON uq (lower(code)); \
             INSERT INTO uq VALUES (1, 'x@a', 1, 0, 'k')"
        ),
    )
    .await;
    let db = s.db("max = 2\n").await;
    let field = |e: &Error| match e {
        Error::Unique { constraint, field } => (constraint.clone(), *field),
        other => panic!("{other:?}"),
    };
    // A one-field index names its field; the primary key's too.
    assert_eq!(
        field(&uq_insert(&db, 2, "x@a", 2, "k2").await),
        (email.to_owned(), Some("email"))
    );
    assert_eq!(
        field(&uq_insert(&db, 1, "y@a", 3, "k3").await),
        ("uq_pkey".to_owned(), Some("id"))
    );
    // One over several fields, or an expression, names none.
    assert_eq!(
        field(&uq_insert(&db, 3, "z@a", 1, "k4").await),
        (pair.to_owned(), None)
    );
    assert_eq!(
        field(&uq_insert(&db, 4, "w@a", 4, "K").await),
        (expr.to_owned(), None)
    );
    // The shadow an online swap builds beside email's index, on which a
    // write collides alone: email's field.
    let shadow = morm_core::names::fit_name(&format!("_morm_new_{email}")).into_owned();
    simple_rows(
        &s.client().await,
        &format!("CREATE UNIQUE INDEX \"{shadow}\" ON uq (upper(email))"),
    )
    .await;
    assert_eq!(
        field(&uq_insert(&db, 5, "X@A", 5, "k5").await),
        (shadow, Some("email"))
    );
}

// ---------------------------------------------------------------------------
// Carriers after a column type change (R-1104's prepare, R-1220).

// covers: R-1220, R-1104, R-0718, T-0222
#[tokio::test]
async fn every_statement_is_prepared_with_its_carriers_and_casts_across_a_type_change() {
    let s = scene("carriers").await;
    let admin = s.client().await;
    simple_rows(&admin, "CREATE TABLE n (id int, v integer)").await;
    let db = s.db("max = 1\n").await;
    let insert = "INSERT INTO n VALUES (($1::int4), ($2::int4))";
    q(&db, insert, &(Free(&1_i32), Free(&1_i32)), Cache::Statement)
        .await
        .unwrap();
    let read = "SELECT v FROM n WHERE id = ($1::int4)";
    q(&db, read, &(Free(&1_i32),), Cache::Statement)
        .await
        .unwrap();
    // integer becomes bigint: the cached insert of an i32 cast as int4
    // succeeds; the cached read gets 0A000, prepared again, and answers.
    simple_rows(&admin, "ALTER TABLE n ALTER v TYPE bigint").await;
    q(&db, insert, &(Free(&2_i32), Free(&2_i32)), Cache::Statement)
        .await
        .unwrap();
    let rows = q(&db, read, &(Free(&2_i32),), Cache::Statement)
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, i64>(0), 2);
    assert_eq!(db.pool_stats().stale_statements, 1);
    // bigint becomes integer: a cached insert of 2^40 from an i64 cast as
    // int8 gets the database's 22003, one that fits succeeds.
    let wide = "INSERT INTO n VALUES (($1::int4), ($2::int8))";
    q(&db, wide, &(Free(&3_i32), Free(&3_i64)), Cache::Statement)
        .await
        .unwrap();
    simple_rows(&admin, "ALTER TABLE n ALTER v TYPE integer").await;
    let e = q(
        &db,
        wide,
        &(Free(&4_i32), Free(&(1_i64 << 40))),
        Cache::Statement,
    )
    .await
    .unwrap_err();
    assert!(matches!(e, Error::OutOfRange { .. }), "{e:?}");
    q(&db, wide, &(Free(&5_i32), Free(&5_i64)), Cache::Statement)
        .await
        .unwrap();
    let rows = q(&db, read, &(Free(&5_i32),), Cache::Statement)
        .await
        .unwrap();
    assert_eq!(rows[0].get::<_, i32>(0), 5);
}
