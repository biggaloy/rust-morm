//! Step 15 in the `pooler` job: a result is never read by an old type
//! (S15-36, R-1317, T-0353). PgBouncer prepares a cached statement again on
//! each new server session, after a schema change too, where Postgres has
//! nothing stale to report, so each run is read by its own description.
//!
//! Every case runs behind each PgBouncer `bouncer.rs` names, with morm's
//! caches off and on, and straight to Postgres, and gives the same there.
//! `Held` says which server session answers, so a case can prepare a
//! statement on one before the change and run it on another after it.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use futures_util::SinkExt as _;
use morm::convert::Free;
use morm::{Cache, Conn, Db, Error, Param, PgComposite, PgDomain, PgEnum, RowSink, model};
use morm_tests::binary::BOUND;
use morm_tests::bouncer::{Held, Setup, direct, no_prepared};
use morm_tests::proxy::Proxy;
use morm_tests::session::{self, query};
use morm_tests::{connect_to, simple_rows};
use tokio::sync::Mutex;
use tokio_postgres::types::{FromSql, Kind, Type};
use tokio_postgres::{Client, Row};

static SERIAL: Mutex<()> = Mutex::const_new(());

/// Every setup, Postgres itself among them.
fn setups() -> Vec<Setup> {
    let mut all = Setup::all();
    all.push(Setup::direct());
    all
}

/// Any value, with the type its row says it has, read by that type.
struct Any(String);

impl<'a> FromSql<'a> for Any {
    fn from_sql(
        ty: &Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let value = match *ty {
            Type::INT4 => i32::from_sql(ty, raw)?.to_string(),
            Type::INT8 => i64::from_sql(ty, raw)?.to_string(),
            Type::FLOAT8 => format!("{:?}", f64::from_sql(ty, raw)?),
            Type::INT8_ARRAY => format!("{:?}", Vec::<Option<i64>>::from_sql(ty, raw)?),
            Type::TIMESTAMPTZ => std::time::SystemTime::from_sql(ty, raw)?
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs()
                .to_string(),
            _ => String::from_utf8(raw.to_vec())?,
        };
        Ok(Any(format!("{} {value}", ty.name())))
    }

    fn from_sql_null(ty: &Type) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Any(format!("{} null", ty.name())))
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

/// A result as one line: its last row's columns, and how many rows there
/// are when there isn't one.
fn show(rows: &[Row]) -> String {
    let Some(row) = rows.last() else {
        return "no rows".to_owned();
    };
    let columns: Vec<String> = (0..row.len())
        .map(|i| format!("{}: {}", row.columns()[i].name(), row.get::<_, Any>(i).0))
        .collect();
    let many = if rows.len() == 1 {
        String::new()
    } else {
        format!(" x{}", rows.len())
    };
    columns.join(", ") + &many
}

/// `sql` through the cache `cache` names, as [`show`] prints it, within the
/// bound.
async fn raw(db: &Db, sql: &str, cache: Cache) -> morm::Result<String> {
    tokio::time::timeout(BOUND, query(db, sql, &(), cache))
        .await
        .unwrap_or_else(|_| panic!("{sql}: hung"))
        .map(|rows| show(&rows))
}

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "p36_state")]
pub enum P36State {
    #[default]
    New,
    Paid,
}

#[model(table = "p36_int")]
pub struct P36Int {
    #[col(pk)]
    pub id: i64,
    pub v: i32,
}

#[model(table = "p36_float")]
pub struct P36Float {
    #[col(pk)]
    pub id: i64,
    pub v: f64,
}

#[model(table = "p36_big")]
pub struct P36Big {
    #[col(pk)]
    pub id: i64,
    pub v: i64,
}

#[model(table = "p36_text")]
pub struct P36Text {
    #[col(pk)]
    pub id: i64,
    pub v: String,
}

#[model(table = "p36_word")]
pub struct P36Word {
    #[col(pk)]
    pub id: i64,
    pub v: String,
}

#[model(table = "p36_enum")]
pub struct P36Enum {
    #[col(pk)]
    pub id: i64,
    pub v: P36State,
}

/// Row 1's `v` of `M` by every way of reading a model: what each gives, or
/// `error`.
macro_rules! ways {
    ($db:expr, $m:ty) => {{
        let db = $db;
        let list = || db.select::<$m>().filter().q("id > 0", &[]);
        let cols = || db.select::<$m>().filter_cols((<$m>::F.v,));
        let mut out: Vec<(&str, morm::Result<String>)> = Vec::new();
        let one = db.get::<$m>(1).await;
        out.push(("get", one.map(|r| format!("{:?}", r.unwrap().v))));
        let all = list().limit(5).fetch().await;
        out.push(("fetch", all.map(|r| format!("{:?}", r[0].v))));
        let all = list().limit(5).custom_plan().fetch().await;
        out.push(("custom_plan", all.map(|r| format!("{:?}", r[0].v))));
        let some = cols().limit(5).fetch().await;
        out.push(("filter_cols", some.map(|r| format!("{:?}", r[0].0))));
        let refs = list().limit(5).fetch_ref().await;
        let first = refs.and_then(|r| r.get(0).unwrap().map(|r| format!("{:?}", r.v)));
        out.push(("fetch_ref", first));
        let mut seen = String::new();
        let streamed = list().stream(|r| {
            seen = format!("{:?}", r.v);
            Ok(())
        });
        let streamed = streamed.await;
        out.push(("stream", streamed.map(|_| seen)));
        let mut lines = Vec::new();
        for (way, v) in out {
            lines.push(format!(
                "{way} {}",
                v.unwrap_or_else(|_| "error".to_owned())
            ));
        }
        lines
    }};
}

/// What every way gives when each gives `v`.
fn each(v: &str) -> Vec<String> {
    [
        "get",
        "fetch",
        "custom_plan",
        "filter_cols",
        "fetch_ref",
        "stream",
    ]
    .map(|way| format!("{way} {v}"))
    .to_vec()
}

const MODELS: &str = "
    CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
    DROP TABLE IF EXISTS p36_int, p36_float, p36_big, p36_text, p36_word, p36_enum;
    DROP TYPE IF EXISTS p36_state, p36_state_old;
    CREATE TYPE p36_state AS ENUM ('new', 'paid');
    CREATE TABLE p36_int (id int8 PRIMARY KEY, v int4 NOT NULL);
    CREATE TABLE p36_float (id int8 PRIMARY KEY, v float8 NOT NULL);
    CREATE TABLE p36_big (id int8 PRIMARY KEY, v int8 NOT NULL);
    CREATE TABLE p36_text (id int8 PRIMARY KEY, v text NOT NULL);
    CREATE TABLE p36_word (id int8 PRIMARY KEY, v text NOT NULL);
    CREATE TABLE p36_enum (id int8 PRIMARY KEY, v p36_state NOT NULL);
    INSERT INTO p36_int VALUES (1, 7);
    INSERT INTO p36_float VALUES (1, 7);
    INSERT INTO p36_big VALUES (1, 7);
    INSERT INTO p36_text VALUES (1, 'seven');
    INSERT INTO p36_word VALUES (1, 'seven');
    INSERT INTO p36_enum VALUES (1, 'paid');
";

const MODELS_CHANGE: &str = "
    ALTER TABLE p36_int ALTER v TYPE int8;
    ALTER TABLE p36_float ALTER v TYPE int8;
    ALTER TABLE p36_big ALTER v TYPE timestamptz USING to_timestamp(v);
    ALTER TABLE p36_text ALTER v TYPE bytea USING v::bytea;
    ALTER TABLE p36_word ALTER v TYPE public.citext;
    ALTER TYPE p36_state RENAME TO p36_state_old;
    CREATE TYPE p36_state AS ENUM ('more', 'new', 'paid');
    ALTER TABLE p36_enum ALTER v TYPE p36_state USING v::text::p36_state;
";

// Every way of reading a model, its statements cached on one server session
// and its columns' types then changed: on a session that prepares them only
// now, as on the first and straight to Postgres, a widened number, a citext
// and a swapped enum are read right, and a type the field can't hold is an
// error, every time. Without the fix a `double precision` changed to
// `bigint` read as 3.5e-323, a `bigint` changed to `timestamptz` as
// -946684793000000 and a `text` changed to `bytea` as the bytes' text.
// covers: R-1317, R-1309, T-0353
#[tokio::test]
async fn every_way_of_reading_a_model_follows_a_changed_type() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        let which = setup.which;
        simple_rows(&d, MODELS).await;
        let all = async |db: &Db| {
            [
                ways!(db, P36Int),
                ways!(db, P36Float),
                ways!(db, P36Big),
                ways!(db, P36Text),
                ways!(db, P36Word),
                ways!(db, P36Enum),
            ]
        };
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        for _ in 0..3 {
            let (seen, _) = held.only(0, all(&db)).await;
            let want = ["7", "7.0", "7", "\"seven\"", "\"seven\"", "Paid"].map(each);
            assert_eq!(seen, want, "{which}");
        }
        simple_rows(&d, MODELS_CHANGE).await;
        for session in [1, 2, 0, 1, 0] {
            let (seen, _) = held.only(session, all(&db)).await;
            // With the caches off such a column can't be read (R-1314).
            let word = if setup.caches { "\"seven\"" } else { "error" };
            let want = ["7", "error", "error", "error", word, "Paid"].map(each);
            assert_eq!(seen, want, "{which}, session {session}");
        }
        held.let_go().await;
        db.close().await;
    }
}

/// One raw statement and a change under it.
struct Case {
    name: &'static str,
    setup: &'static str,
    sql: &'static str,
    change: &'static str,
    before: &'static str,
    after: &'static str,
}

const TABLE: &str = "CREATE TABLE p36_raw (id int8, v float8 NOT NULL);
     INSERT INTO p36_raw VALUES (1, 7)";
const WIDEN: &str = "ALTER TABLE p36_raw ALTER v TYPE int8";
const PAIR: &str = "CREATE TABLE p36_raw (id int8, v int4, w int4);
     INSERT INTO p36_raw VALUES (1, 7, 8)";

const CASES: [Case; 15] = [
    Case {
        name: "another number",
        setup: TABLE,
        sql: "SELECT v FROM p36_raw",
        change: WIDEN,
        before: "v: float8 7.0",
        after: "v: int8 7",
    },
    Case {
        name: "a time",
        setup: "CREATE TABLE p36_raw (v int8); INSERT INTO p36_raw VALUES (7)",
        sql: "SELECT v FROM p36_raw",
        change: "ALTER TABLE p36_raw ALTER v TYPE timestamptz USING to_timestamp(v)",
        before: "v: int8 7",
        after: "v: timestamptz 7",
    },
    Case {
        name: "RETURNING",
        setup: TABLE,
        sql: "INSERT INTO p36_raw VALUES (2, 42) RETURNING v",
        change: WIDEN,
        before: "v: float8 42.0",
        after: "v: int8 42",
    },
    Case {
        name: "UPDATE .. RETURNING",
        setup: TABLE,
        sql: "UPDATE p36_raw SET id = 1 WHERE id = 1 RETURNING v",
        change: WIDEN,
        before: "v: float8 7.0",
        after: "v: int8 7",
    },
    Case {
        name: "* and a column more",
        setup: PAIR,
        sql: "SELECT * FROM p36_raw",
        change: "ALTER TABLE p36_raw ADD x int4 DEFAULT 9",
        before: "id: int8 1, v: int4 7, w: int4 8",
        after: "id: int8 1, v: int4 7, w: int4 8, x: int4 9",
    },
    Case {
        name: "RETURNING * and a column fewer",
        setup: PAIR,
        sql: "INSERT INTO p36_raw VALUES (1, 7) RETURNING *",
        change: "ALTER TABLE p36_raw DROP w",
        before: "id: int8 1, v: int4 7, w: int4 0",
        after: "id: int8 1, v: int4 7",
    },
    Case {
        name: "*, other columns of the same types",
        setup: PAIR,
        sql: "SELECT * FROM p36_raw",
        change: "ALTER TABLE p36_raw DROP v; ALTER TABLE p36_raw ADD z int4 DEFAULT 99",
        before: "id: int8 1, v: int4 7, w: int4 8",
        after: "id: int8 1, w: int4 8, z: int4 99",
    },
    Case {
        name: "a type never met",
        setup: "CREATE TABLE p36_raw (v text);
                INSERT INTO p36_raw SELECT 'a' FROM generate_series(1, 20000)",
        sql: "SELECT v FROM p36_raw",
        change: "CREATE TYPE p36_met_never AS ENUM ('a', 'b');
                 ALTER TABLE p36_raw ALTER v TYPE p36_met_never USING v::p36_met_never",
        before: "v: text a x20000",
        after: "v: p36_met_never a x20000",
    },
    Case {
        name: "RETURNING a type never met",
        setup: "CREATE TABLE p36_raw (v text, w text)",
        sql: "INSERT INTO p36_raw VALUES ('a', 'b') RETURNING *",
        change: "CREATE TYPE p36_met_never AS ENUM ('a', 'b');
                 ALTER TABLE p36_raw ALTER v TYPE p36_met_never USING v::p36_met_never,
                     ALTER w TYPE p36_met_never USING w::p36_met_never",
        before: "v: text a, w: text b",
        after: "v: p36_met_never a, w: p36_met_never b",
    },
    Case {
        name: "an enum swapped",
        setup: "CREATE TYPE p36_swapped AS ENUM ('a');
                CREATE TABLE p36_raw (v p36_swapped); INSERT INTO p36_raw VALUES ('a')",
        sql: "SELECT v FROM p36_raw",
        change: "ALTER TYPE p36_swapped RENAME TO p36_swapped_old;
                 CREATE TYPE p36_swapped AS ENUM ('b', 'a');
                 ALTER TABLE p36_raw ALTER v TYPE p36_swapped USING v::text::p36_swapped",
        before: "v: p36_swapped a",
        after: "v: p36_swapped a",
    },
    Case {
        name: "a function",
        setup: "CREATE FUNCTION p36_f() RETURNS float8 LANGUAGE sql AS 'SELECT 7::float8'",
        sql: "SELECT p36_f() AS v",
        change: "DROP FUNCTION p36_f();
                 CREATE FUNCTION p36_f() RETURNS int8 LANGUAGE sql AS 'SELECT 7::int8'",
        before: "v: float8 7.0",
        after: "v: int8 7",
    },
    Case {
        name: "a function's table",
        setup: "CREATE FUNCTION p36_f() RETURNS TABLE (v float8)
                LANGUAGE sql AS 'SELECT 7::float8'",
        sql: "SELECT * FROM p36_f()",
        change: "DROP FUNCTION p36_f(); CREATE FUNCTION p36_f() RETURNS TABLE (v int8)
                 LANGUAGE sql AS 'SELECT 7::int8'",
        before: "v: float8 7.0",
        after: "v: int8 7",
    },
    Case {
        name: "CALL",
        setup: "CREATE PROCEDURE p36_p(INOUT v float8) LANGUAGE plpgsql AS 'BEGIN v := 7; END'",
        sql: "CALL p36_p(NULL)",
        change: "DROP PROCEDURE p36_p; CREATE PROCEDURE p36_p(INOUT v int8)
                 LANGUAGE plpgsql AS 'BEGIN v := 7; END'",
        before: "v: float8 7.0",
        after: "v: int8 7",
    },
    Case {
        name: "CALL with a result it hadn't",
        setup: "CREATE PROCEDURE p36_p(IN w int8) LANGUAGE plpgsql AS 'BEGIN w := 7; END'",
        sql: "CALL p36_p(1::int8)",
        change: "DROP PROCEDURE p36_p; CREATE PROCEDURE p36_p(INOUT v int8)
                 LANGUAGE plpgsql AS 'BEGIN v := 7; END'",
        before: "no rows",
        after: "v: int8 7",
    },
    Case {
        name: "CALL of a type never met",
        setup: "CREATE PROCEDURE p36_p(INOUT v text) LANGUAGE plpgsql AS 'BEGIN v := ''a''; END'",
        sql: "CALL p36_p(NULL)",
        change: "DROP PROCEDURE p36_p; CREATE TYPE p36_met_never AS ENUM ('a', 'b');
                 CREATE PROCEDURE p36_p(INOUT v p36_met_never)
                 LANGUAGE plpgsql AS 'BEGIN v := ''a''; END'",
        before: "v: text a",
        after: "v: p36_met_never a",
    },
];

const CLEAR: &str = "
    DROP TABLE IF EXISTS p36_raw, p36_kept;
    DROP FUNCTION IF EXISTS p36_f();
    DROP PROCEDURE IF EXISTS p36_p;
    DROP TYPE IF EXISTS p36_met_never, p36_swapped, p36_swapped_old CASCADE;
";

/// Fills a null `w`, so it prints.
const NO_NULLS: &str = "ALTER TABLE p36_raw ALTER w SET DEFAULT 0";

// Raw SQL of every kind, cached and not, its result changed after it was
// prepared on one server session: on a session that prepares it only now the
// rows come with the columns they really have, names included, as on the
// first and straight to Postgres, and each write is made once. Without the
// fix the cached ones came back by the old columns: 3.5e-323 for 7, or a
// value under the name of the column that used to be there.
// covers: R-1317, R-0716, T-0353
#[tokio::test]
async fn raw_sql_is_read_by_its_own_columns() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        for case in &CASES {
            for cache in [Cache::Statement, Cache::None] {
                let which = format!("{}, {cache:?}: {}", setup.which, case.name);
                simple_rows(&d, CLEAR).await;
                simple_rows(&d, case.setup).await;
                if case.setup == PAIR {
                    simple_rows(&d, NO_NULLS).await;
                }
                Held::renew(&setup.host, &setup.port).await;
                let db = setup.pool().await;
                let mut held = Held::all(&setup.host, &setup.port).await;
                let mut runs = 0;
                for _ in 0..2 {
                    let (seen, _) = held.only(0, raw(&db, case.sql, cache)).await;
                    assert_eq!(seen.unwrap(), case.before, "{which}");
                    runs += 1;
                }
                simple_rows(&d, case.change).await;
                let mut refused = Vec::new();
                for session in [1, 2, 0, 1] {
                    let (mut seen, _) = held.only(session, raw(&db, case.sql, cache)).await;
                    // A `CALL` Postgres refuses as stale isn't made again,
                    // since it may have committed (S15-31): the next one is
                    // right.
                    if case.sql.starts_with("CALL")
                        && let Err(Error::Postgres(e)) = &seen
                        && e.code().is_some_and(|code| code.code() == "0A000")
                    {
                        refused.push(session);
                        seen = held.only(session, raw(&db, case.sql, cache)).await.0;
                    }
                    let seen = seen.unwrap_or_else(|e| panic!("{which}, session {session}: {e:?}"));
                    assert_eq!(seen, case.after, "{which}, session {session}");
                    runs += 1;
                }
                // Only where it was prepared, and only through the cache.
                assert!(refused.len() < 2, "{which}: {refused:?}");
                let stale = if setup.pooler { [0] } else { [1] };
                let cached = setup.caches && cache == Cache::Statement;
                assert!(
                    refused.is_empty() || (cached && refused == stale),
                    "{which}: {refused:?}"
                );
                if case.sql.starts_with("INSERT") {
                    let before = i64::from(case.setup != "CREATE TABLE p36_raw (v text, w text)");
                    let rows = simple_rows(&d, "SELECT count(*) FROM p36_raw").await;
                    let rows: i64 = rows[0].get(0).unwrap().parse().unwrap();
                    assert_eq!(rows, before + runs, "{which}");
                }
                held.let_go().await;
                db.close().await;
            }
        }
    }
    simple_rows(&d, CLEAR).await;
}

// A cursor's and an SQL-level `PREPARE`'s columns change with no error from
// Postgres, straight to it too, so `FETCH` and `EXECUTE` are never cached,
// whichever cache the caller names: two round trips each time, four with the
// caches off, and never a value read by the old type.
// covers: R-1317, R-0716, T-0353
#[tokio::test]
async fn fetch_and_execute_are_never_cached() {
    let _serial = SERIAL.lock().await;
    for setup in setups() {
        let (proxy, db) = setup.proxied().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        let run = async |sql: &str| {
            query(&db, sql, &(), Cache::None)
                .await
                .unwrap_or_else(|e| panic!("{}: {sql}: {e}", setup.which));
        };
        let all = async {
            for ty in ["float8", "int8"] {
                if ty == "int8" {
                    run("CLOSE p36_c").await;
                    run("DEALLOCATE p36_s").await;
                }
                run(&format!(
                    "DECLARE p36_c CURSOR WITH HOLD FOR \
                     SELECT 7::{ty} AS v FROM generate_series(1, 9)"
                ))
                .await;
                run(&format!("PREPARE p36_s AS SELECT 7::{ty} AS v")).await;
                let want = if ty == "int8" { "7" } else { "7.0" };
                for sql in ["FETCH 1 FROM p36_c", " /* x */ execute p36_s"] {
                    for cache in [Cache::Statement, Cache::Shape, Cache::Statement] {
                        let (seen, trips) = proxy.trips(raw(&db, sql, cache)).await;
                        let which = format!("{}, {ty}: {sql}", setup.which);
                        assert_eq!(seen.unwrap(), format!("v: {ty} {want}"), "{which}");
                        assert_eq!(trips, if setup.caches { 2 } else { 4 }, "{which}");
                    }
                }
            }
            run("CLOSE p36_c").await;
            run("DEALLOCATE p36_s").await;
        };
        held.only(0, all).await;
        held.let_go().await;
        db.close().await;
    }
}

/// How many rows `table` holds.
async fn count(d: &Client, table: &str) -> i64 {
    let rows = simple_rows(d, &format!("SELECT count(*) FROM {table}")).await;
    rows[0].get(0).unwrap().parse().unwrap()
}

const KEPT: &str = "
    CREATE TABLE p36_raw (pad text);
    INSERT INTO p36_raw SELECT repeat('x', 16384) FROM generate_series(1, 1100);
    CREATE TABLE p36_kept (v text DEFAULT 'a', pad text);
";
const KEPT_WRITE: &str =
    "INSERT INTO p36_kept(pad) SELECT pad FROM p36_raw RETURNING v, length(pad) AS n,
                          pad";

// A result of over 16 MB: of a type the connection has met it's read at any
// size, and of one it never met it's `SchemaChanged` once, whose message
// says that a write may have taken effect, as it did, and the next call is
// right. With the caches off it's described in its own transaction, so it's
// right at once. A run that isn't cached does the same when the type changes
// after its describe.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_huge_result_of_a_type_never_met_is_an_error_once() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in Setup::all() {
        for (ty, met) in [("bytea", true), ("p36_met_never", false)] {
            for cache in [Cache::Statement, Cache::None] {
                let which = format!("{}, {cache:?}, {ty}", setup.which);
                simple_rows(&d, CLEAR).await;
                simple_rows(&d, KEPT).await;
                simple_rows(&d, "CREATE TYPE p36_met_never AS ENUM ('a')").await;
                Held::renew(&setup.host, &setup.port).await;
                let (proxy, db) = setup.proxied().await;
                let mut held = Held::all(&setup.host, &setup.port).await;
                let run = async || {
                    let rows = query(&db, KEPT_WRITE, &(), cache).await?;
                    assert_eq!(rows.len(), 1100, "{which}");
                    for row in &rows {
                        assert_eq!(row.get::<_, &str>(2).len(), 16_384, "{which}");
                    }
                    Ok::<_, Error>(rows[0].columns()[0].type_().name().to_owned())
                };
                assert_eq!(held.only(0, run()).await.0.unwrap(), "text", "{which}");
                let change = format!(
                    "ALTER TABLE p36_kept ALTER v DROP DEFAULT, ALTER v TYPE {ty} USING v::{ty},
                        ALTER v SET DEFAULT 'a'"
                );
                let change = simple_rows(&d, &change);
                let first = if cache == Cache::None && setup.caches {
                    // After its describe.
                    held.only(1, proxy.between(run(), change)).await.0.0
                } else {
                    change.await;
                    held.only(1, run()).await.0
                };
                if met || !setup.caches {
                    assert_eq!(first.unwrap(), ty, "{which}");
                } else {
                    let e = first.unwrap_err();
                    assert!(matches!(e, Error::SchemaChanged), "{which}: {e:?}");
                    assert!(e.to_string().contains("may have taken effect"), "{e}");
                }
                assert_eq!(count(&d, "p36_kept").await, 2200, "{which}");
                for session in [1, 2, 0] {
                    let seen = held.only(session, run()).await.0;
                    assert_eq!(seen.unwrap(), ty, "{which}");
                }
                assert_eq!(count(&d, "p36_kept").await, 5500, "{which}");
                held.let_go().await;
                db.close().await;
            }
        }
    }
    simple_rows(&d, CLEAR).await;
}

// What happens while a result of a type never met is on its way or kept
// aside. A change between a cached statement's prepare and its first run,
// which then reaches another session, is read right; an error among the rows
// is that error, with nothing written; and a type that's gone by the time
// it's looked up is `SchemaChanged`, never a second run of the write.
// covers: R-1317, R-0983, T-0353
#[tokio::test]
async fn a_kept_result_survives_what_happens_meanwhile() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    let Some(setup) = Setup::all().into_iter().find(|s| s.caches) else {
        return;
    };
    const TEXT: &str = "CREATE TABLE p36_raw (id int8, v text);
         INSERT INTO p36_raw SELECT i, 'a' FROM generate_series(1, 3000) i;
         CREATE TYPE p36_met_never AS ENUM ('a')";
    let change = "ALTER TABLE p36_raw ALTER v TYPE p36_met_never USING v::p36_met_never";
    let start = async || {
        simple_rows(&d, CLEAR).await;
        simple_rows(&d, TEXT).await;
        Held::renew(&setup.host, &setup.port).await;
        let (proxy, db) = setup.proxied().await;
        (proxy, db, Held::all(&setup.host, &setup.port).await)
    };

    let (proxy, db, held) = start().await;
    held.free(0).await;
    let sql = "SELECT v, pg_backend_pid() AS pid FROM p36_raw";
    let moved = async {
        held.retake(0).await;
        simple_rows(&d, change).await;
        held.free(1).await;
    };
    let run = query(&db, sql, &(), Cache::Statement);
    let (rows, ()) = tokio::time::timeout(BOUND, proxy.between(run, moved))
        .await
        .expect("hung");
    let rows = rows.unwrap();
    assert_eq!(rows.len(), 3000);
    assert_eq!(rows[0].columns()[0].type_().name(), "p36_met_never");
    assert_eq!(rows[0].get::<_, i32>(1), held.0[1].1);
    held.let_go().await;
    db.close().await;

    let (_proxy, db, mut held) = start().await;
    let sql = "INSERT INTO p36_raw SELECT id + 5000, v FROM p36_raw WHERE id <= 3000
               RETURNING v, 10 / (id - 7999) AS x";
    for (session, change) in [(0, ""), (1, change), (1, ""), (2, "")] {
        simple_rows(&d, change).await;
        let (seen, _) = held.only(session, raw(&db, sql, Cache::Statement)).await;
        let Err(Error::Postgres(e)) = seen else {
            panic!("{seen:?}");
        };
        assert_eq!(e.code().unwrap().code(), "22012", "{e}");
        assert_eq!(count(&d, "p36_raw").await, 3000);
    }
    held.let_go().await;
    db.close().await;

    let (proxy, db, mut held) = start().await;
    let sql = "INSERT INTO p36_raw VALUES (1, 'a') RETURNING v";
    let run = || raw(&db, sql, Cache::Statement);
    assert_eq!(held.only(0, run()).await.0.unwrap(), "v: text a");
    simple_rows(&d, change).await;
    let gone = simple_rows(
        &d,
        "ALTER TABLE p36_raw ALTER v TYPE text; DROP TYPE p36_met_never",
    );
    // The run is its `Bind`, and the next `Parse` is the lookup.
    let ((seen, _), _) = held.only(1, proxy.between(run(), gone)).await;
    assert!(matches!(seen, Err(Error::SchemaChanged)), "{seen:?}");
    assert_eq!(count(&d, "p36_raw").await, 3002);
    for session in [1, 2, 0] {
        assert_eq!(held.only(session, run()).await.0.unwrap(), "v: text a");
    }
    assert_eq!(count(&d, "p36_raw").await, 3005);
    held.let_go().await;
    db.close().await;
    simple_rows(&d, CLEAR).await;
}

// With the caches off a `CALL` runs after the transaction that described it,
// so its procedure can be made again in between, with a type the connection
// has never met: it's read by it, the procedure run once, and no server
// session keeps a statement.
// covers: R-1317, R-0716, T-0353
#[tokio::test]
async fn a_call_described_before_a_change_is_read_by_the_new_type() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in Setup::all() {
        simple_rows(&d, CLEAR).await;
        let procedure = |ty: &str| {
            format!(
                "DROP PROCEDURE IF EXISTS p36_p;
                 CREATE PROCEDURE p36_p(INOUT v {ty}) LANGUAGE plpgsql
                 AS 'BEGIN INSERT INTO p36_raw VALUES (1); v := ''a''; END'"
            )
        };
        simple_rows(&d, "CREATE TABLE p36_raw (id int8)").await;
        simple_rows(&d, "CREATE TYPE p36_met_never AS ENUM ('a')").await;
        simple_rows(&d, &procedure("text")).await;
        Held::renew(&setup.host, &setup.port).await;
        let (proxy, db) = setup.proxied().await;
        let call = raw(&db, "CALL p36_p(NULL)", Cache::None);
        let again = procedure("p36_met_never");
        let (seen, _) = proxy.between(call, simple_rows(&d, &again)).await;
        assert_eq!(seen.unwrap(), "v: p36_met_never a", "{}", setup.which);
        assert_eq!(count(&d, "p36_raw").await, 1, "{}", setup.which);
        db.close().await;
        // A PgBouncer that keeps prepared statements has the driver's lookup
        // under a name of its own, for it to remove.
        if setup.port == no_prepared().1 {
            let mut held = Held::all(&setup.host, &setup.port).await;
            for (client, _) in &mut held.0 {
                let sql = "SELECT count(*) FROM pg_prepared_statements WHERE statement LIKE \
                           '%pg_catalog.pg_type%'";
                assert_eq!(simple_rows(client, sql).await[0].get(0), Some("0"));
            }
            held.let_go().await;
        }
    }
    simple_rows(&d, CLEAR).await;
}

// What a cached run puts on the wire: its `Bind`, a describe of its own
// result, its `Execute` and a `Sync`, in one round trip, with no text, so no
// cost creeps in unseen. The describe is 7 bytes sent, and 18 bytes and its
// name received for each column.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_cached_run_sends_seven_bytes_more_and_no_text() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, MODELS).await;
    let mut seen = BTreeMap::new();
    for setup in setups().into_iter().filter(|s| s.caches) {
        Held::renew(&setup.host, &setup.port).await;
        let (proxy, db) = setup.proxied().await;
        for _ in 0..3 {
            db.get::<P36Int>(1).await.unwrap().unwrap();
        }
        let ((_, trips), tags, bytes) = proxy.messages(proxy.trips(db.get::<P36Int>(1))).await;
        assert_eq!(trips, 1, "{}", setup.which);
        assert_eq!(tags, if setup.pooler { "BDES" } else { "BES" });
        seen.insert(setup.pooler, bytes);
        db.close().await;
    }
    if let (Some(pooled), Some(plain)) = (seen.get(&true), seen.get(&false)) {
        // The statements' names differ in length by a digit or two.
        assert!((5..=9).contains(&(pooled[0] - plain[0])), "{seen:?}");
        // `RowDescription`, and its two columns, `id` and `v`.
        assert_eq!(pooled[1] - plain[1], 7 + 2 * 19 + "idv".len(), "{seen:?}");
    }
}

/// How a stress run goes.
#[derive(Clone, Copy, Debug, Default)]
struct Stress {
    /// The size of the pieces the messages are cut into, or 0.
    cut: usize,
    /// Calls are dropped at random moments.
    dropped: bool,
}

/// Reads and writes from 12 tasks over 6 connections while the schema changes
/// all the time and server sessions come and go: `v` is always 7, `a` 11 and
/// `s` `x`, whatever their types are, and each insert has a key of its own.
async fn stress(setup: &Setup, how: Stress, time: Duration) {
    let which = format!("{}, {how:?}", setup.which);
    let d = direct().await;
    simple_rows(
        &d,
        "DROP TABLE IF EXISTS p36_x, p36_log; DROP TYPE IF EXISTS p36_s, p36_s_old;
         CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
         CREATE TYPE p36_s AS ENUM ('x');
         CREATE TABLE p36_x (id int8 PRIMARY KEY, a int4 NOT NULL DEFAULT 11,
             v float8 NOT NULL, s p36_s NOT NULL DEFAULT 'x');
         INSERT INTO p36_x(id, v) SELECT i, 7 FROM generate_series(1, 300) i;
         CREATE TABLE p36_log (k int8, v float8 NOT NULL)",
    )
    .await;
    let proxy = Proxy::to(&setup.host, setup.port.parse().unwrap()).await;
    let port = proxy.port.to_string();
    let db = Arc::new(setup.pool_at("127.0.0.1", &port, 6).await);
    proxy.cut(how.cut);
    let stop = Arc::new(AtomicBool::new(false));
    let keys = Arc::new(AtomicU64::new(0));
    let done = Arc::new(StdMutex::new(Vec::new()));
    let tasks: Vec<_> = (0..12_u64)
        .map(|task| {
            let (db, stop, keys, done) = (db.clone(), stop.clone(), keys.clone(), done.clone());
            let which = which.clone();
            let bound = move |i: u64| match how.dropped {
                true => Duration::from_micros(100 + (i * 7919) % 30_000),
                false => BOUND,
            };
            tokio::spawn(async move {
                let (mut right, mut went, mut stale, mut i) = (0_u64, 0_u64, 0_u64, task);
                while !stop.load(Ordering::Relaxed) {
                    i += 1;
                    let cache = if i % 7 == 0 {
                        Cache::None
                    } else {
                        Cache::Statement
                    };
                    let key = i64::try_from(keys.fetch_add(1, Ordering::Relaxed)).unwrap();
                    let (sql, rows) = match i % 5 {
                        0 => (
                            "SELECT v, s FROM p36_x WHERE $1::int8 >= 0 ORDER BY id",
                            300,
                        ),
                        1 => ("SELECT * FROM p36_x WHERE id < 50 AND $1::int8 >= 0", 49),
                        2 => (
                            "SELECT id, v, a FROM p36_x WHERE id = 1 + $1::int8 % 300",
                            1,
                        ),
                        3 => ("SELECT s, a FROM p36_x WHERE id = 1 + $1::int8 % 300", 1),
                        _ => ("INSERT INTO p36_log VALUES ($1::int8, 7) RETURNING v", 1),
                    };
                    let params = (Free(&key),);
                    let call = query(&*db, sql, &params, cache);
                    let all = match tokio::time::timeout(bound(i), call).await {
                        // The enum was dropped before the result kept aside
                        // could be read by it.
                        Ok(Err(Error::SchemaChanged)) if matches!(i % 5, 0 | 1 | 3) => {
                            went += 1;
                            continue;
                        }
                        // Postgres refused it each time it was made, the
                        // columns having changed again: nothing has run.
                        Ok(Err(Error::Postgres(e)))
                            if e.code().is_some_and(|code| code.code() == "0A000") =>
                        {
                            stale += 1;
                            continue;
                        }
                        Ok(all) => all.unwrap_or_else(|e| panic!("{which}: {sql}: {e:?}")),
                        Err(_) if how.dropped => continue,
                        Err(_) => panic!("{which}: {sql}: hung"),
                    };
                    assert_eq!(all.len(), rows, "{which}: {sql}");
                    for row in &all {
                        for (c, column) in row.columns().iter().enumerate() {
                            let any = row.get::<_, Any>(c).0;
                            let value = any.split_once(' ').unwrap().1;
                            let good = match column.name() {
                                "v" => value.parse() == Ok(7.0),
                                "a" => value == "11",
                                "w" => value == "13",
                                "s" => value == "x",
                                "id" => value.parse().is_ok_and(|id| (1..=300).contains(&id)),
                                _ => false,
                            };
                            assert!(good, "{which}: {sql}: {} is {any}", column.name());
                        }
                    }
                    right += 1;
                    if i % 5 == 4 {
                        done.lock().unwrap().push(key);
                    }
                }
                (right, went, stale)
            })
        })
        .collect();
    let end = Instant::now() + time;
    let mut changes = 0;
    while Instant::now() < end && !tasks.iter().any(tokio::task::JoinHandle::is_finished) {
        for change in [
            "ALTER TABLE p36_x ALTER v TYPE int8; ALTER TABLE p36_log ALTER v TYPE int8",
            "ALTER TABLE p36_x ALTER a TYPE text",
            "ALTER TABLE p36_x ADD w int4 NOT NULL DEFAULT 13",
            "ALTER TYPE p36_s RENAME TO p36_s_old; CREATE TYPE p36_s AS ENUM ('y', 'x');
             ALTER TABLE p36_x ALTER s DROP DEFAULT,
                 ALTER s TYPE p36_s USING s::text::p36_s; DROP TYPE p36_s_old",
            "ALTER TABLE p36_x ALTER v TYPE float8; ALTER TABLE p36_log ALTER v TYPE float8",
            "ALTER TABLE p36_x ALTER a TYPE public.citext",
            "ALTER TABLE p36_x DROP w",
            "ALTER TABLE p36_x ALTER a TYPE int4 USING a::text::int4",
        ] {
            simple_rows(&d, change).await;
            changes += 1;
            if setup.pooler && changes % 2 == 0 {
                Held::renew(&setup.host, &setup.port).await;
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    }
    stop.store(true, Ordering::Relaxed);
    let (mut right, mut went, mut stale) = (0, 0, 0);
    for task in tasks {
        let (r, w, s) = task.await.unwrap();
        (right, went, stale) = (right + r, went + w, stale + s);
    }
    let twice = "SELECT count(*) FROM (SELECT k FROM p36_log GROUP BY k HAVING count(*) > 1) t";
    assert_eq!(simple_rows(&d, twice).await[0].get(0), Some("0"), "{which}");
    let done = std::mem::take(&mut *done.lock().unwrap());
    let kept = simple_rows(&d, "SELECT k FROM p36_log").await;
    let kept: std::collections::BTreeSet<i64> = kept
        .iter()
        .map(|row| row.get(0).unwrap().parse().unwrap())
        .collect();
    assert!(done.iter().all(|k| kept.contains(k)), "{which}");
    if !how.dropped {
        assert_eq!(done.len(), kept.len(), "{which}");
    }
    println!("{which}: {right} right, {went} enums gone, {stale} stale, {changes} changes");
    assert!(right > 0, "{which}: nothing was read");
    assert!(
        stale == 0 || (!setup.pooler && stale * 20 < right),
        "{which}: {stale}"
    );
    assert!(
        went == 0 || (setup.pooler && setup.caches),
        "{which}: {went}"
    );
    // The pool and the server are as they were.
    proxy.cut(0);
    let sql = "SELECT v::int4 AS v FROM p36_x WHERE id = 1";
    for _ in 0..12 {
        assert_eq!(raw(&db, sql, Cache::Statement).await.unwrap(), "v: int4 7");
    }
    db.close().await;
    let open = "SELECT count(*) FROM pg_stat_activity WHERE datname = 'postgres'
                AND state LIKE 'idle in transaction%'";
    assert_eq!(simple_rows(&d, open).await[0].get(0), Some("0"), "{which}");
    simple_rows(
        &d,
        "DROP TABLE p36_x, p36_log; DROP TYPE IF EXISTS p36_s, p36_s_old",
    )
    .await;
}

// No read is ever wrong, and no insert is made twice or lost, while columns
// change type, come and go, and an enum is swapped, all the time: on every
// setup, and where the caches are on with the messages cut into pieces, and
// with calls dropped at random moments. `MORM_TEST_STRESS` is how many
// seconds each takes, 3 when it isn't set. Without the fix hundreds of reads
// were wrong in that time.
// covers: R-1317, R-0716, R-0983, T-0353
#[tokio::test]
async fn nothing_is_read_wrong_while_the_schema_changes() {
    let _serial = SERIAL.lock().await;
    let seconds = std::env::var("MORM_TEST_STRESS").map_or(3, |s| s.parse().unwrap());
    let time = Duration::from_secs(seconds);
    for setup in setups() {
        let mut all = vec![Stress::default()];
        if setup.caches && setup.pooler {
            for (cut, dropped) in [(1, false), (7, false), (0, true), (100, true)] {
                all.push(Stress { cut, dropped });
            }
        }
        for how in all {
            stress(&setup, how, time).await;
        }
    }
}

// A cached run that returns no rows, or no columns, describes that too.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_result_with_no_rows_or_no_columns_is_right() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, CLEAR).await;
        simple_rows(&d, TABLE).await;
        let db = setup.pool().await;
        for _ in 0..3 {
            let none = raw(&db, "SELECT v FROM p36_raw WHERE id = 0", Cache::Statement).await;
            assert_eq!(none.unwrap(), "no rows", "{}", setup.which);
            let text = "UPDATE p36_raw SET v = v";
            let q = morm::Query {
                text,
                params: &(),
                cache: Cache::Statement,
                uncounted: false,
            };
            let changed = db.run(q, session::Count).await;
            assert_eq!(changed.unwrap(), 1, "{}", setup.which);
        }
        db.close().await;
    }
    simple_rows(&d, CLEAR).await;
}

// A type made again between a prepare and the driver's lookup of it, as when
// a migration swaps an enum: nothing has run, so the text is prepared again
// and returns the new type. The driver's own error for it is "unexpected
// message from server".
// covers: R-1317, T-0353
#[tokio::test]
async fn a_type_gone_before_its_looked_up_is_prepared_again() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        for cache in [Cache::Statement, Cache::None] {
            simple_rows(&d, CLEAR).await;
            let make = "CREATE TYPE p36_swapped AS ENUM ('a');
                        CREATE TABLE p36_raw (id int8);
                        CREATE FUNCTION p36_f() RETURNS p36_swapped LANGUAGE plpgsql
                            AS 'BEGIN INSERT INTO p36_raw VALUES (1); RETURN ''a''; END'";
            simple_rows(&d, make).await;
            Held::renew(&setup.host, &setup.port).await;
            let (proxy, db) = setup.proxied().await;
            // No lock covers a function's result type.
            let swap = "DROP FUNCTION p36_f(); DROP TYPE p36_swapped;
                        CREATE TYPE p36_swapped AS ENUM ('b', 'a');
                        CREATE FUNCTION p36_f() RETURNS p36_swapped LANGUAGE plpgsql
                            AS 'BEGIN INSERT INTO p36_raw VALUES (1); RETURN ''a''; END'";
            let call = raw(&db, "SELECT p36_f() AS v", cache);
            let (seen, _) = proxy.preparing(call, simple_rows(&d, swap)).await;
            let which = format!("{}, {cache:?}", setup.which);
            let seen = seen.unwrap_or_else(|e| panic!("{which}: {e:?}"));
            assert_eq!(seen, "v: p36_swapped a", "{which}");
            assert_eq!(count(&d, "p36_raw").await, 1, "{which}");
            db.close().await;
        }
    }
    simple_rows(&d, CLEAR).await;
}

// Which answer is which run's is told by counting the `Sync`s sent and the
// `ReadyForQuery`s that answer them, and `COPY FROM STDIN` is the one
// statement that sends two and gets one.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_copy_gets_one_answer_for_its_two_syncs() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    // The others keep no statement between its prepare and its run.
    for setup in setups().into_iter().filter(|s| s.caches) {
        simple_rows(&d, CLEAR).await;
        simple_rows(&d, "CREATE TABLE p36_raw (id int8)").await;
        let proxy = Proxy::to(&setup.host, setup.port.parse().unwrap()).await;
        let dsn = format!(
            "host=127.0.0.1 port={} user=postgres dbname=postgres",
            proxy.port
        );
        let client = connect_to(&dsn).await;
        // Held, so its close isn't among them.
        let statement = client.prepare("COPY p36_raw FROM STDIN").await.unwrap();
        let copy = async {
            let sink = client.copy_in(&statement).await.unwrap();
            let mut sink = std::pin::pin!(sink);
            sink.send(bytes::Bytes::from_static(b"7\n")).await.unwrap();
            sink.finish().await.unwrap()
        };
        let ((rows, answers), sent, _) = proxy.messages(proxy.trips(copy)).await;
        let found = (rows, sent.as_str(), answers);
        assert_eq!(found, (1, "BESdcS", 1), "{}", setup.which);
        assert_eq!(count(&d, "p36_raw").await, 1);
    }
    simple_rows(&d, CLEAR).await;
}

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "p36_dom")]
pub struct P36Dom(pub i64);

/// The same domain, declared wrongly.
#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq)]
#[pg_type(name = "p36_dom")]
pub struct P36DomFloat(pub f64);

#[derive(PgComposite, Clone, Debug, Default, PartialEq)]
#[pg_type(name = "p36_pair")]
pub struct P36Pair {
    pub a: i64,
    pub b: Option<String>,
}

#[model(table = "p36_arg")]
pub struct P36Arg {
    #[col(pk)]
    pub id: i64,
    pub v: P36Dom,
}

#[model(table = "p36_arg")]
pub struct P36ArgFloat {
    #[col(pk)]
    pub id: i64,
    pub v: P36DomFloat,
}

#[model(table = "p36_arg")]
pub struct P36ArgText {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "\"p36_dom\"")]
    pub v: String,
}

/// An error with what caused it.
fn whole(e: &Error) -> String {
    let mut text = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(e) = source {
        if !text.ends_with(&e.to_string()) {
            text = format!("{text}: {e}");
        }
        source = e.source();
    }
    text
}

/// A text, and the values it's run with in turn through one cache: what each
/// gives, or its error.
type Args<'a> = (&'a str, Vec<(Vec<&'a (dyn Param + 'a)>, &'a str)>);

// One SQL text run with values of other Rust types than it was prepared
// with. The server reads a value by the statement's type, so each is written
// by that one, a narrower integer widened, or refused before anything is
// sent, as straight to Postgres: never another number matched or stored.
// Before the fix a cached run behind a pooler wrote it by its own type, and
// 7.0 was stored as 4619567317775286272 (P50-1).
// covers: R-1317, T-0353
#[tokio::test]
async fn a_value_of_another_type_is_written_by_the_statements_or_refused() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    let (none8, nonef): (Option<i64>, Option<f64>) = (None, None);
    let (longs, ints) = (vec![1_i64, 2], vec![3_i32, 4]);
    let (floats, gaps) = (vec![7.0_f64], vec![Some(5_i64), None]);
    let (dom, domf) = (P36Dom(7), P36DomFloat(7.0));
    let pair = P36Pair {
        a: 7,
        b: Some("x".to_owned()),
    };
    let insert = "INSERT INTO p36_raw(v) VALUES ($1) RETURNING v";
    let cases: Vec<Args<'_>> = vec![
        (
            "SELECT $1 AS v",
            vec![
                (vec![&5_i64], "v: int8 5"),
                (
                    vec![&5.0_f64],
                    "error serializing parameter 0: a f64 can't be sent as int8",
                ),
                (vec![&6_i32], "v: int8 6"),
                (vec![&-7_i16], "v: int8 -7"),
                (
                    vec![&"5"],
                    "error serializing parameter 0: a text can't be sent as int8",
                ),
                (
                    vec![&true],
                    "error serializing parameter 0: a bool can't be sent as int8",
                ),
                (vec![&none8], "v: int8 null"),
                (vec![&nonef], "v: int8 null"),
                (vec![&dom], "v: int8 7"),
                (
                    vec![&domf],
                    "error serializing parameter 0: a f64 can't be sent as int8",
                ),
                (vec![], "expected 1 parameters but got 0"),
                (vec![&5_i64, &6_i64], "expected 1 parameters but got 2"),
                (vec![&8_i64], "v: int8 8"),
            ],
        ),
        (
            "SELECT $1 AS w",
            vec![
                (vec![&5.0_f64], "w: float8 5.0"),
                (
                    vec![&5_i64],
                    "error serializing parameter 0: a number can't be sent as float8",
                ),
                (
                    vec![&5_i32],
                    "error serializing parameter 0: a number can't be sent as float8",
                ),
            ],
        ),
        (
            "SELECT $1 AS x",
            vec![
                (vec![&6_i32], "x: int4 6"),
                (vec![&5_i64], "x: int4 5"),
                (
                    vec![&5_000_000_000_i64],
                    "error serializing parameter 0: a number can't be sent as int4",
                ),
                (vec![&7_i16], "x: int4 7"),
            ],
        ),
        (
            "SELECT $1 AS a, $2 AS b",
            vec![
                (vec![&5_i64, &6_i64], "a: int8 5, b: int8 6"),
                (vec![&5_i64], "expected 2 parameters but got 1"),
                (
                    vec![&5_i64, &6.0_f64],
                    "error serializing parameter 1: a f64 can't be sent as int8",
                ),
            ],
        ),
        (
            "SELECT $1 AS l",
            vec![
                (vec![&longs], "l: _int8 [Some(1), Some(2)]"),
                (
                    vec![&floats],
                    "error serializing parameter 0: a f64 can't be sent as int8",
                ),
                (vec![&ints], "l: _int8 [Some(3), Some(4)]"),
                (vec![&gaps], "l: _int8 [Some(5), None]"),
                (
                    vec![&5_i64],
                    "error serializing parameter 0: a number can't be sent as _int8",
                ),
            ],
        ),
        (
            "SELECT ($1::text)::p36_swapped::text AS e, $2::p36_pair::text AS p",
            vec![
                (vec![&"a", &pair], "e: text a, p: text (7,x)"),
                (
                    vec![&7_i64, &pair],
                    "error serializing parameter 0: a number can't be sent as text",
                ),
                (
                    vec![&"a", &7_i64],
                    "error serializing parameter 1: a number can't be sent as text",
                ),
            ],
        ),
        (
            insert,
            vec![
                (vec![&7_i64], "v: int8 7"),
                (
                    vec![&7.0_f64],
                    "error serializing parameter 0: a f64 can't be sent as int8",
                ),
                (vec![&7_i32], "v: int8 7"),
                (vec![&nonef], "v: int8 null"),
                (vec![], "expected 1 parameters but got 0"),
                (vec![&7_i64], "v: int8 7"),
            ],
        ),
    ];
    for setup in setups().into_iter().filter(|s| s.caches) {
        let which = setup.which;
        simple_rows(&d, CLEAR).await;
        simple_rows(
            &d,
            "DROP TABLE IF EXISTS p36_arg; DROP TYPE IF EXISTS p36_pair;
             DROP DOMAIN IF EXISTS p36_dom;
             CREATE TYPE p36_swapped AS ENUM ('a'); CREATE DOMAIN p36_dom AS int8;
             CREATE TYPE p36_pair AS (a int8, b text);
             CREATE TABLE p36_raw (v int8);
             CREATE TABLE p36_arg (id int8 PRIMARY KEY, v p36_dom NOT NULL);
             INSERT INTO p36_arg VALUES (1, 7), (2, 3472328296227680311)",
        )
        .await;
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        for (sql, runs) in &cases {
            for (values, want) in runs {
                let seen = query(&db, sql, &values[..], Cache::Statement).await;
                let seen = seen.map_or_else(|e| whole(&e), |rows| show(&rows));
                assert_eq!(seen, *want, "{which}: {sql}");
            }
        }
        assert_eq!(count(&d, "p36_raw").await, 4, "{which}");

        // Three models of one column, two of them declaring it wrongly.
        let counted = |r: morm::Result<u64>| r.map_or_else(|e| whole(&e), |n| n.to_string());
        let right = async || {
            let q = db.select::<P36Arg>().filter().by(P36Arg::F.v, &P36Dom(7));
            counted(q.count().await)
        };
        for _ in 0..3 {
            assert_eq!(right().await, "1", "{which}");
        }
        for _ in 0..3 {
            let q = db.select::<P36ArgFloat>().filter();
            let q = q.by(P36ArgFloat::F.v, &P36DomFloat(7.0));
            let refused = "error serializing parameter 0: a f64 can't be sent as int8";
            assert_eq!(counted(q.count().await), refused, "{which}");
            // The integer with these eight bytes is in the table.
            let q = db.select::<P36ArgText>().filter();
            let q = q.by(P36ArgText::F.v, "00000007");
            let refused = "error serializing parameter 0: a text can't be sent as int8";
            assert_eq!(counted(q.count().await), refused, "{which}");
            assert_eq!(right().await, "1", "{which}");
        }
        db.close().await;
    }
}

/// What a sink's choice was made from, each time it was.
struct Named<'a>(&'a StdMutex<Vec<String>>);

impl RowSink for Named<'_> {
    type Output = u64;
    fn row(&mut self, _: Row) -> morm::Result<()> {
        Ok(())
    }
    fn finish(self, rows: u64) -> morm::Result<u64> {
        Ok(rows)
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> morm::__private::Choice {
        let names: Vec<&str> = columns.iter().map(tokio_postgres::Column::name).collect();
        self.0.lock().unwrap().push(names.join(" "));
        morm::__private::Choice::default()
    }
}

// Two columns of one type that change places: the types are the same, the
// names aren't, and a choice of decoders may go by name, so it's made again
// from the run's own columns, and not once more after that.
// covers: R-1317, R-1309, T-0353
#[tokio::test]
async fn a_choice_is_made_again_when_only_the_names_change() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups().into_iter().filter(|s| s.caches) {
        let which = setup.which;
        simple_rows(&d, CLEAR).await;
        simple_rows(&d, PAIR).await;
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        let chosen = StdMutex::new(Vec::new());
        let run = || {
            let q = morm::Query {
                text: "SELECT * FROM p36_raw",
                params: &(),
                cache: Cache::Statement,
                uncounted: false,
            };
            db.run(q, Named(&chosen))
        };
        for _ in 0..2 {
            assert_eq!(held.only(0, run()).await.0.unwrap(), 1, "{which}");
        }
        assert_eq!(*chosen.lock().unwrap(), ["id v w"], "{which}");
        let swap = "ALTER TABLE p36_raw RENAME v TO x; ALTER TABLE p36_raw RENAME w TO v;
                    ALTER TABLE p36_raw RENAME x TO w";
        simple_rows(&d, swap).await;
        for _ in 0..4 {
            assert_eq!(held.only(1, run()).await.0.unwrap(), 1, "{which}");
        }
        let all = chosen.lock().unwrap().clone();
        assert!(all.len() > 1, "{which}: {all:?}");
        assert!(all[1..].iter().all(|c| c == "id w v"), "{which}: {all:?}");
        // The run that met it, and the statement's next prepare.
        assert!(all.len() <= 3, "{which}: {all:?}");
        held.let_go().await;
        db.close().await;
    }
    simple_rows(&d, CLEAR).await;
}

/// A composite's one attribute, read by hand: by the type the value itself
/// says it has, or refused.
#[derive(Debug, PartialEq)]
struct ByHand(f64);

impl<'a> FromSql<'a> for ByHand {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        // How many attributes, then each one's type number, length and bytes.
        let ty = u32::from_be_bytes(raw[4..8].try_into()?);
        if ty != Type::FLOAT8.oid() {
            return Err(format!("its attribute is of type {ty} now").into());
        }
        f64::from_sql(&Type::FLOAT8, &raw[12..]).map(ByHand)
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

// What the README tells who writes `FromSql` by hand for a composite: its
// type number stays when an attribute changes type, and the driver goes on
// listing the old attributes, in every mode, so only the type number in the
// value tells. Reading by it is an error, never another number.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_composite_read_by_hand_can_tell_that_an_attribute_changed() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        for cache in [Cache::Statement, Cache::None] {
            let which = format!("{}, {cache:?}", setup.which);
            simple_rows(
                &d,
                "DROP TYPE IF EXISTS p36_hand CASCADE; CREATE TYPE p36_hand AS (v float8);
                 CREATE FUNCTION p36_hand_f() RETURNS p36_hand LANGUAGE plpgsql
                     AS 'DECLARE r p36_hand; BEGIN r.v := 7; RETURN r; END'",
            )
            .await;
            let db = setup.pool().await;
            let run = async || {
                let rows = query(&db, "SELECT p36_hand_f() AS v", &(), cache).await;
                let rows = rows.unwrap_or_else(|e| panic!("{which}: {e:?}"));
                let Kind::Composite(fields) = rows[0].columns()[0].type_().kind() else {
                    panic!("{which}");
                };
                let listed = fields[0].type_().clone();
                (listed, rows[0].try_get::<_, ByHand>(0))
            };
            for _ in 0..2 {
                assert_eq!(run().await.1.unwrap(), ByHand(7.0), "{which}");
            }
            simple_rows(&d, "ALTER TYPE p36_hand ALTER ATTRIBUTE v TYPE int8").await;
            for _ in 0..3 {
                let (listed, read) = run().await;
                assert_eq!(listed, Type::FLOAT8, "{which}: the driver's old list");
                read.unwrap_err();
            }
            db.close().await;
        }
    }
    simple_rows(&d, "DROP TYPE p36_hand CASCADE").await;
}

// A cached run behind a pooler goes through the driver's other call, so
// statements of every kind, empty, failing at each stage, with no result or
// with one that isn't rows, give what they do straight to Postgres, run
// twice, and so does the call after them.
// covers: R-1317, T-0353
#[tokio::test]
async fn a_cached_statement_of_any_kind_gives_what_it_does_alone() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    let cases = [
        ("", ""),
        ("-- nothing", ""),
        ("SELECT", ""),
        ("SELECT 1 AS v WHERE false", ""),
        ("SELECT 1 AS v, 2 AS v", ""),
        ("SELECT 10 / (3 - i) AS v FROM generate_series(1, 3) i", ""),
        ("SELECT 1 / 0 AS v", ""),
        ("SELECT nosuch", ""),
        ("SELECT 1; SELECT 2", ""),
        ("UPDATE p36_raw SET v = v", ""),
        ("UPDATE p36_raw SET v = v RETURNING v", ""),
        ("INSERT INTO p36_raw VALUES (1, 7)", ""),
        ("INSERT INTO p36_raw(nosuch) VALUES (1)", ""),
        ("DELETE FROM p36_raw WHERE id = 99", ""),
        (
            "WITH a AS (DELETE FROM p36_raw RETURNING v) SELECT count(*) AS n FROM a",
            "",
        ),
        ("CREATE TABLE p36_kept (a int)", "DROP TABLE p36_kept"),
        ("SHOW server_encoding", ""),
        ("EXPLAIN (COSTS off) SELECT 1", ""),
        ("SET LOCAL work_mem = '1MB'", ""),
        ("VALUES (1), (2)", ""),
        ("TABLE p36_raw", ""),
        ("VACUUM p36_raw", ""),
        ("DO $$ BEGIN RAISE 'no' USING ERRCODE = '23514'; END $$", ""),
        ("COPY p36_raw TO STDOUT", ""),
        ("COPY p36_raw FROM STDIN", ""),
    ];
    let mut all = Vec::new();
    for setup in setups().into_iter().filter(|s| s.caches) {
        let mut lines = Vec::new();
        for (sql, undo) in cases {
            simple_rows(&d, CLEAR).await;
            simple_rows(&d, TABLE).await;
            Held::renew(&setup.host, &setup.port).await;
            let db = setup.pool().await;
            for run in 0..3 {
                let counted = || {
                    let q = morm::Query {
                        text: sql,
                        params: &(),
                        cache: Cache::Statement,
                        uncounted: false,
                    };
                    db.run(q, session::Count)
                };
                let rows = tokio::time::timeout(BOUND, raw(&db, sql, Cache::Statement)).await;
                let rows = rows.unwrap().unwrap_or_else(|e| whole(&e));
                if run < 2 && !undo.is_empty() {
                    simple_rows(&d, undo).await;
                }
                let count = tokio::time::timeout(BOUND, counted()).await.unwrap();
                let count = count.map_or_else(|e| whole(&e), |n| n.to_string());
                if run < 2 && !undo.is_empty() {
                    simple_rows(&d, undo).await;
                }
                let next = raw(&db, "SELECT 1 AS next", Cache::Statement).await;
                let next = next.unwrap_or_else(|e| whole(&e));
                lines.push(format!("{sql}: {rows} | {count} | {next}"));
            }
            db.close().await;
        }
        all.push((setup.which, lines));
    }
    simple_rows(&d, CLEAR).await;
    let (_, alone) = all.pop().unwrap();
    for (which, lines) in all {
        for (seen, alone) in lines.iter().zip(&alone) {
            // Now and then PgBouncer answers a text that can't be prepared
            // with an error of its own, to the plain driver too.
            let refused = alone.contains("nosuch") || alone.contains("multiple commands");
            if refused && seen.contains("prepared statement \"PGBOUNCER_") {
                continue;
            }
            assert_eq!(seen, alone, "{which}");
        }
    }
}
