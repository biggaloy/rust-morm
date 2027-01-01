//! S15-36 probes: prints one line per case.
use std::collections::BTreeMap;
use std::sync::OnceLock;
use morm::{Cache, Conn, Db, model};
use morm_tests::session::query;
use morm_tests::{connect_to, simple_rows};
use tokio::sync::Mutex;
use tokio_postgres::Client;
use tokio_postgres::types::{FromSql, Type};

static SERIAL: Mutex<()> = Mutex::const_new(());

#[model(table = "q36_i")]
pub struct QInt { #[col(pk)] pub id: i64, pub v: i32 }
#[model(table = "q36_f")]
pub struct QFloat { #[col(pk)] pub id: i64, pub v: f64 }
#[model(table = "q36_b")]
pub struct QBig { #[col(pk)] pub id: i64, pub v: i64 }
#[model(table = "q36_s")]
pub struct QText { #[col(pk)] pub id: i64, pub v: String }

fn var(k: &str) -> &'static str {
    static M: OnceLock<std::sync::Mutex<BTreeMap<String, &'static str>>> = OnceLock::new();
    let mut m = M.get_or_init(Default::default).lock().unwrap();
    m.entry(k.to_owned()).or_insert_with(|| Box::leak(std::env::var(k).unwrap().into_boxed_str()))
}
async fn direct() -> Client { connect_to(&format!("host=127.0.0.1 port={} user=postgres dbname=postgres", var("P36_DIRECT"))).await }
async fn reconnect() {
    let p = std::env::var("P36_ADMIN").unwrap_or_else(|_| var("P36_POOL").to_owned());
    let a = connect_to(&format!("host=127.0.0.1 port={p} user=postgres dbname=pgbouncer")).await;
    a.simple_query("RECONNECT").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
}
async fn pool(port: &str, pooled: bool, caches: bool, max: u32) -> Db {
    let c = if caches { "" } else { "statement_cache = 0\nshape_cache = 0\n" };
    let pl = if pooled { "pooler = \"transaction\"\n" } else { "" };
    let ssl = match std::env::var("P36_TLS") { Ok(ca) if pooled => format!("sslmode = \"verify-ca\"\nsslrootcert = \"{ca}\""), _ => "sslmode = \"disable\"".to_owned() };
    let text = format!("[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"postgres\"\nname = \"postgres\"\n{ssl}\n{pl}\n[pool]\nmin = 1\nmax = {max}\n{c}");
    let dir = std::env::temp_dir().join(format!("p36-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    Db::connect().await.unwrap()
}
fn short(e: impl std::fmt::Display + std::fmt::Debug) -> String {
    let d = format!("{e}"); let mut s = d; s.truncate(110); s
}
fn show(v: Vec<String>) -> String {
    let mut out: Vec<(String, usize)> = vec![];
    for x in v { if let Some(l) = out.last_mut() && l.0 == x { l.1 += 1 } else { out.push((x, 1)) } }
    out.into_iter().map(|(s, n)| format!("{n}x {s}")).collect::<Vec<_>>().join("; ")
}
/// Any value, by the type the row says it is.
struct AnyV(String);
impl<'a> FromSql<'a> for AnyV {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let s = match *ty {
            Type::INT4 => i32::from_sql(ty, raw)?.to_string(),
            Type::INT8 => i64::from_sql(ty, raw)?.to_string(),
            Type::FLOAT8 => format!("{:?}", f64::from_sql(ty, raw)?),
            Type::TEXT | Type::VARCHAR => String::from_sql(ty, raw)?,
            Type::BYTEA => format!("{raw:?}"),
            _ => String::from_utf8_lossy(raw).into_owned(),
        };
        Ok(AnyV(format!("{}:{s}", ty.name())))
    }
    fn accepts(_: &Type) -> bool { true }
}
async fn raw(db: &Db, sql: &str, cache: Cache) -> String {
    match query(db, sql, &(), cache).await {
        Ok(rows) => {
            let Some(r) = rows.first() else { return "no rows".into() };
            let cols: Vec<String> = (0..r.len()).map(|i| {
                let v = r.try_get::<_, Option<AnyV>>(i);
                format!("{}={}", r.columns()[i].name(), v.map_or_else(|e| format!("ERR {e}"), |v| v.map_or("null".into(), |v| v.0)))
            }).collect();
            format!("[{}]{}", cols.join(","), if rows.len() > 1 { format!("*{}", rows.len()) } else { String::new() })
        }
        Err(e) => short(e),
    }
}
macro_rules! model_case {
    ($db:expr, $m:ty, $how:literal) => {{
        let db = &$db; let mut v = vec![];
        for _ in 0..6 {
            let r: Result<String, morm::Error> = match $how {
                "get" => db.get::<$m>(1).await.map(|r| format!("{:?}", r.unwrap().v)),
                "list" => db.select::<$m>().filter().q("id > 0", &[]).limit(5).fetch().await.map(|r| format!("{:?}", r[0].v)),
                "cols" => db.select::<$m>().filter_cols((<$m>::F.v, <$m>::F.id)).q("id > 0", &[]).limit(5).fetch().await.map(|r| format!("{:?}", r[0].0)),
                "ref" => db.select::<$m>().filter().q("id > 0", &[]).limit(5).fetch_ref().await.map(|r| format!("{}", r.iter().next().unwrap().map_or_else(|e| format!("row: {e}"), |r| format!("{:?}", r.v)))),
                "custom_plan" => db.select::<$m>().filter().q("id > 0", &[]).limit(5).custom_plan().fetch().await.map(|r| format!("{:?}", r[0].v)),
                "stream" => { let mut s = String::new(); db.select::<$m>().filter().q("id > 0", &[]).stream(|r| { s = format!("{:?}", r.v); Ok(()) }).await.map(|_| s) }
                "json" => db.select::<$m>().filter().q("id > 0", &[]).limit(5).fetch_json().await.map(|r| format!("{r:?}")),
                _ => unreachable!(),
            };
            v.push(r.unwrap_or_else(short));
        }
        v
    }};
}
macro_rules! model_all {
    ($d:expr, $m:ty, $table:literal, $from:literal, $val:literal, $to:literal, $using:literal, $pooled:expr, $what:expr) => {{
        for how in ["get", "list", "cols", "ref", "custom_plan", "stream", "json"] {
            simple_rows($d, &format!("DROP TABLE IF EXISTS {t}; CREATE TABLE {t}(id int8 primary key, v {} NOT NULL); INSERT INTO {t} VALUES (1, {})", $from, $val, t = $table)).await;
            let db = pool(var(if $pooled { "P36_POOL" } else { "P36_DIRECT" }), $pooled, true, 1).await;
            macro_rules! go { ($h:literal) => { if how == $h {
                let before = model_case!(db, $m, $h);
                simple_rows($d, &format!("ALTER TABLE {} ALTER v TYPE {} USING {}", $table, $to, $using)).await;
                if $pooled { reconnect().await; }
                let after = model_case!(db, $m, $h);
                println!("{} | {} | {}->{} | before {} | after {}", $what, $h, $from, $to, show(before), show(after));
            } } }
            go!("get"); go!("list"); go!("cols"); go!("ref"); go!("custom_plan"); go!("stream"); go!("json");
            db.close().await;
        }
    }};
}

#[tokio::test]
async fn models() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for (pooled, what) in [(true, "pooled"), (false, "direct")] {
        model_all!(&d, QInt, "q36_i", "integer", "7", "bigint", "v::bigint", pooled, what);
        model_all!(&d, QFloat, "q36_f", "double precision", "7", "bigint", "v::bigint", pooled, what);
        model_all!(&d, QBig, "q36_b", "bigint", "7", "timestamptz", "to_timestamp(v)", pooled, what);
        model_all!(&d, QText, "q36_s", "text", "'7'", "bytea", "v::bytea", pooled, what);
    }
}

#[tokio::test]
async fn raws() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, "CREATE EXTENSION IF NOT EXISTS citext").await;
    let cases = [
        ("float->bigint", "v float8", "7, 7", "ALTER TABLE q36_r ALTER v TYPE bigint", "SELECT v FROM q36_r"),
        ("RETURNING float->bigint", "v float8", "7, 7", "ALTER TABLE q36_r ALTER v TYPE bigint", "INSERT INTO q36_r(id, v) VALUES ((SELECT max(id)+1 FROM q36_r), 42) RETURNING v"),
        ("* add column", "v int4", "1, 7", "ALTER TABLE q36_r ADD w int4 NOT NULL DEFAULT 5", "SELECT * FROM q36_r"),
        ("RETURNING * add column", "v int4", "1, 7", "ALTER TABLE q36_r ADD w int4 NOT NULL DEFAULT 5", "INSERT INTO q36_r(id, v) VALUES ((SELECT max(id)+1 FROM q36_r), 42) RETURNING *"),
        ("* same types, other columns", "v int4, w int4", "1, 7, 8", "ALTER TABLE q36_r DROP v; ALTER TABLE q36_r ADD z int4 NOT NULL DEFAULT 99", "SELECT * FROM q36_r"),
        ("to an unseen enum", "v text", "1, 'a'", "DROP TYPE IF EXISTS q36_e; CREATE TYPE q36_e AS ENUM('a','b'); ALTER TABLE q36_r ALTER v TYPE q36_e USING v::q36_e", "SELECT v FROM q36_r"),
        ("5000 rows to citext", "v text", "1, 'a'); INSERT INTO q36_r SELECT g, 'x' FROM generate_series(2,5000) g; SELECT (1", "ALTER TABLE q36_r ALTER v TYPE citext", "SELECT v FROM q36_r ORDER BY id"),
        ("drop column", "v int4, w int4", "1, 7, 8", "ALTER TABLE q36_r DROP v", "SELECT * FROM q36_r"),
    ];
    for (pooled, what) in [(true, "pooled"), (false, "direct")] {
        for (name, cols, vals, change, sql) in cases {
          for (c, cname) in [(Cache::Statement, "cached"), (Cache::None, "unnamed")] {
            simple_rows(&d, &format!("DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, {cols}); INSERT INTO q36_r VALUES ({vals})")).await;
            let db = pool(var(if pooled { "P36_POOL" } else { "P36_DIRECT" }), pooled, true, 1).await;
            let mut b = vec![]; for _ in 0..3 { b.push(raw(&db, sql, c).await); }
            simple_rows(&d, change).await;
            if pooled { reconnect().await; }
            let mut a = vec![]; for _ in 0..5 { a.push(raw(&db, sql, c).await); }
            let n = simple_rows(&d, "SELECT count(*) FROM q36_r").await;
            println!("raw {what} {cname} | {name} | before {} | after {} | rows {}", show(b), show(a), n[0].get(0).unwrap());
            db.close().await;
          }
        }
    }
}

/// What a direct connection can meet with no 0A000.
#[tokio::test]
async fn direct_only() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for (pooled, what) in [(false, "direct"), (true, "pooled")] {
      for (name, setup, change, sql) in [
        ("SQL EXECUTE", "DEALLOCATE ALL;; PREPARE p36 AS SELECT 7::float8 AS v", "DEALLOCATE p36;; PREPARE p36 AS SELECT 7::int8 AS v", "EXECUTE p36"),
        ("FETCH", "CLOSE ALL;; DECLARE c36 CURSOR WITH HOLD FOR SELECT 7::float8 AS v FROM generate_series(1,9)", "CLOSE c36;; DECLARE c36 CURSOR WITH HOLD FOR SELECT 7::int8 AS v FROM generate_series(1,9)", "FETCH 1 FROM c36"),
        ("CALL gains INOUT", "DROP PROCEDURE IF EXISTS pr37;; CREATE PROCEDURE pr37(IN w int8) LANGUAGE plpgsql AS 'BEGIN w := 7; END'", "DROP PROCEDURE pr37;; CREATE PROCEDURE pr37(INOUT v int8) LANGUAGE plpgsql AS 'BEGIN v := 7; END'", "CALL pr37(1::int8)"),
        ("CALL INOUT", "DROP PROCEDURE IF EXISTS pr36;; CREATE PROCEDURE pr36(INOUT v float8) LANGUAGE plpgsql AS 'BEGIN v := 7; END'", "DROP PROCEDURE pr36;; CREATE PROCEDURE pr36(INOUT v int8) LANGUAGE plpgsql AS 'BEGIN v := 7; END'", "CALL pr36(NULL)"),
        ("function", "DROP FUNCTION IF EXISTS f36;; CREATE FUNCTION f36() RETURNS float8 LANGUAGE sql AS 'SELECT 7::float8'", "DROP FUNCTION f36;; CREATE FUNCTION f36() RETURNS int8 LANGUAGE sql AS 'SELECT 7::int8'", "SELECT f36() AS v"),
        ("SETOF record plpgsql table", "DROP FUNCTION IF EXISTS g36;; CREATE FUNCTION g36() RETURNS TABLE(v float8) LANGUAGE sql AS 'SELECT 7::float8'", "DROP FUNCTION g36;; CREATE FUNCTION g36() RETURNS TABLE(v int8) LANGUAGE sql AS 'SELECT 7::int8'", "SELECT * FROM g36()"),
        ("search_path", "CREATE SCHEMA IF NOT EXISTS a36;; CREATE SCHEMA IF NOT EXISTS b36;; DROP TABLE IF EXISTS a36.t;; DROP TABLE IF EXISTS b36.t;; CREATE TABLE a36.t AS SELECT 7::float8 AS v;; CREATE TABLE b36.t AS SELECT 7::int8 AS v;; SET search_path = a36", "SET search_path = b36", "SELECT v FROM t"),
      ] {
        if pooled && matches!(name, "SQL EXECUTE" | "FETCH" | "search_path") { continue }
        let db = pool(var(if pooled { "P36_POOL" } else { "P36_DIRECT" }), pooled, true, 1).await;
        use morm_tests::session::{Count};
        use morm::Query;
        for s in setup.split(";; ") { db.run(Query { text: s, params: &(), cache: Cache::None, uncounted: false }, Count).await.unwrap(); }
        let mut b = vec![]; for _ in 0..3 { b.push(raw(&db, sql, Cache::Statement).await); }
        for s in change.split(";; ") { db.run(Query { text: s, params: &(), cache: Cache::None, uncounted: false }, Count).await.unwrap(); }
        if pooled { reconnect().await; }
        let mut a = vec![]; for _ in 0..3 { a.push(raw(&db, sql, Cache::Statement).await); }
        println!("{what} | {name} | before {} | after {}", show(b), show(a));
        db.close().await;
      }
    }
    let _ = d;
}
