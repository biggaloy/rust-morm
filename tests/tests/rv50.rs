//! Review 1 of PR 50: own shapes, against a fresh direct connection as the oracle.
#![allow(clippy::all)]
use std::time::Duration;
use morm::convert::Free;
use morm::{Cache, Conn, Error};
use morm_tests::bouncer::{Held, Setup, direct};
use morm_tests::session::query;
use morm_tests::{connect_to, simple_rows};
use tokio::sync::Mutex;
use tokio_postgres::types::{FromSql, Type};
use tokio_postgres::Row;

static SERIAL: Mutex<()> = Mutex::const_new(());
const B: Duration = Duration::from_secs(20);

struct Raw(Option<Vec<u8>>);
impl<'a> FromSql<'a> for Raw {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> { Ok(Raw(Some(raw.to_vec()))) }
    fn from_sql_null(_: &Type) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> { Ok(Raw(None)) }
    fn accepts(_: &Type) -> bool { true }
}
fn show(rows: &[Row]) -> Vec<String> {
    rows.iter().map(|r| r.columns().iter().enumerate().map(|(i, c)| {
        format!("{}|{}|{:?}", c.name(), c.type_().oid(), r.get::<_, Raw>(i).0)
    }).collect::<Vec<_>>().join("; ")).collect()
}
struct Rng(u64);
impl Rng { fn n(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n } }

fn setups() -> Vec<Setup> { let mut a = Setup::all(); a.push(Setup::direct()); a }
fn direct_dsn() -> String { std::env::var("MORM_TEST_DIRECT_DSN").unwrap() }

// Random schema changes; every read on a random session equals a fresh connection's.
#[tokio::test]
async fn rv_random() {
    let _s = SERIAL.lock().await;
    let steps: u64 = std::env::var("RV_STEPS").map_or(150, |s| s.parse().unwrap());
    let seed: u64 = std::env::var("RV_SEED").map_or(88172645463325252, |s| s.parse().unwrap());
    let d = direct().await;
    for setup in setups() {
        let mut r = Rng(seed);
        simple_rows(&d, "DROP SCHEMA IF EXISTS rv CASCADE; CREATE SCHEMA rv;
            CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
            CREATE TYPE rv.comp AS (x int4, y text); CREATE DOMAIN rv.dom AS int4;
            CREATE TYPE rv.en AS ENUM ('1','2');
            CREATE TABLE rv.t (id int8, a int4 DEFAULT 1, b float8 DEFAULT 1);
            CREATE TABLE rv.log (id int8, a int4 DEFAULT 1, b float8 DEFAULT 1);
            INSERT INTO rv.t SELECT i, 1, 1 FROM generate_series(1,3) i;
            CREATE VIEW rv.v AS SELECT 1::int4 AS q, 'z'::text AS w;
            CREATE FUNCTION rv.f() RETURNS float8 LANGUAGE sql AS 'SELECT 1::float8';
            CREATE FUNCTION rv.fs() RETURNS TABLE (k float8, l int4) LANGUAGE sql AS 'SELECT 1::float8, 2';
            CREATE PROCEDURE rv.p(INOUT v float8) LANGUAGE plpgsql AS 'BEGIN v := 1; END'").await;
        let types = ["int4", "int8", "float8", "float4", "text", "bytea", "timestamptz", "rv.en", "numeric", "citext", "int4[]", "rv.en[]", "rv.dom", "rv.comp", "rv.dom[]", "varchar(7)", "bool", "jsonb", "oid", "money", "int4range"];
        let val = |t: &str| match t {
            "text" | "varchar(7)" | "citext" | "rv.en" | "numeric" | "oid" | "money" | "jsonb" => format!("'1'::{t}"),
            "bytea" => "'\\x31'::bytea".into(), "timestamptz" => "'2000-01-02 00:00+00'::timestamptz".into(),
            "int4[]" | "rv.en[]" | "rv.dom[]" => format!("'{{1,1}}'::{t}"), "rv.comp" => "ROW(1,'1')::rv.comp".into(), "bool" => "true".into(),
            "int4range" => "'[1,5)'::int4range".into(), t => format!("1::{t}"),
        };
        if std::env::var("RV_TLS").is_err() { Held::renew(&setup.host, &setup.port).await; }
        let db = if std::env::var("RV_TLS").is_ok() { if !setup.caches || !setup.pooler { continue } tls_pool(1).await } else { setup.pool().await };
        let (hh, hp) = (setup.host.clone(), if std::env::var("RV_TLS").is_ok() { "6618".to_string() } else { setup.port.clone() });
        let mut held = if hp == "6618" { tls_held().await } else { Held::all(&hh, &hp).await };
        let stmts = ["SELECT * FROM rv.t ORDER BY id", "INSERT INTO rv.log(id) VALUES (1) RETURNING *", "SELECT t.* , l.* FROM rv.t t LEFT JOIN rv.t l ON l.id = t.id ORDER BY t.id",
            "SELECT * FROM rv.v", "SELECT rv.f() AS f, rv.f()", "SELECT * FROM rv.fs()", "CALL rv.p(NULL)", "SELECT array_agg(t) FROM rv.t t", "SELECT t FROM rv.t t ORDER BY id",
            "WITH x AS (UPDATE rv.t SET id = id RETURNING *) SELECT * FROM x ORDER BY id", "VALUES (rv.f(), 2)", "TABLE rv.t", "DELETE FROM rv.log WHERE id = 1 RETURNING *"];
        let (mut right, mut errs, mut next) = (0u64, std::collections::BTreeMap::<String, u64>::new(), 0);
        let _ = connect_to;
        for step in 0..steps {
            let cols: Vec<String> = simple_rows(&d, "SELECT attname FROM pg_attribute WHERE attrelid = 'rv.t'::regclass AND attnum > 1 AND NOT attisdropped ORDER BY attnum").await.iter().map(|r| r.get(0).unwrap().to_owned()).collect();
            let t = types[r.n(types.len() as u64) as usize]; let v = val(t);
            let sql = match r.n(10) {
                0 if cols.len() < 6 => { next += 1; format!("ALTER TABLE rv.t ADD c{next} {t} DEFAULT {v}; ALTER TABLE rv.log ADD c{next} {t} DEFAULT {v}") }
                1 if cols.len() > 1 => { let c = &cols[r.n(cols.len() as u64) as usize]; format!("ALTER TABLE rv.t DROP {c}; ALTER TABLE rv.log DROP {c}") }
                2 if cols.len() > 1 => { let (x, y) = (&cols[0], &cols[cols.len()-1]); ["rv.t", "rv.log"].map(|t| format!("ALTER TABLE {t} RENAME {x} TO tmp; ALTER TABLE {t} RENAME {y} TO {x}; ALTER TABLE {t} RENAME tmp TO {y};")).concat() }
                3 => "ALTER TYPE rv.en RENAME TO en_old; CREATE TYPE rv.en AS ENUM ('0','2','1');".to_owned() + &format!("ALTER TYPE rv.en_old RENAME TO en_old{step}"),
                4 => format!("DROP VIEW rv.v; CREATE VIEW rv.v AS SELECT {v} AS q, 1 AS w"),
                5 => format!("DROP FUNCTION rv.f(); CREATE FUNCTION rv.f() RETURNS {t} LANGUAGE sql AS $f$SELECT {v}$f$; DROP FUNCTION rv.fs(); CREATE FUNCTION rv.fs() RETURNS TABLE (k {t}, l int4) LANGUAGE sql AS $f$SELECT {v}, 2$f$; DROP PROCEDURE rv.p; CREATE PROCEDURE rv.p(INOUT v {t}) LANGUAGE plpgsql AS $f$BEGIN v := {v}; END$f$"),
                _ => { let c = &cols[r.n(cols.len() as u64) as usize]; ["rv.t", "rv.log"].map(|tb| format!("ALTER TABLE {tb} ALTER {c} DROP DEFAULT, ALTER {c} TYPE {t} USING {v}, ALTER {c} SET DEFAULT {v};")).concat() }
            };
            simple_rows(&d, &sql).await;
            for _ in 0..4 {
                let sql = stmts[r.n(stmts.len() as u64) as usize];
                let cache = [Cache::Statement, Cache::Statement, Cache::Shape, Cache::None][r.n(4) as usize];
                let many = 1 + r.n(2);
                for _ in 0..many {
                    let s = r.n(3) as usize;
                    let before: i64 = simple_rows(&d, "SELECT count(*) FROM rv.log").await[0].get(0).unwrap().parse().unwrap();
                    let run = tokio::time::timeout(B, query(&db, sql, &(), cache)); let got = if held.0.is_empty() { run.await } else { held.only(s, run).await.0 };
                    let got = got.unwrap_or_else(|_| panic!("{}: {sql}: hung", setup.which));
                    let after: i64 = simple_rows(&d, "SELECT count(*) FROM rv.log").await[0].get(0).unwrap().parse().unwrap();
                    match got {
                        Ok(rows) => {
                            if sql.starts_with("INSERT") { assert_eq!(after, before + 1); }
                            if sql.starts_with("DELETE") { assert_eq!(after, 0); assert_eq!(rows.len() as i64, before); }
                            let fresh = connect_to(&direct_dsn()).await;
                            let want = if sql.starts_with("INSERT") { fresh.query("SELECT * FROM rv.log ORDER BY ctid DESC LIMIT 1", &[]).await.unwrap() }
                              else if sql.starts_with("DELETE") { if rows.is_empty() { continue } let w = fresh.query("INSERT INTO rv.log(id) VALUES (1) RETURNING *", &[]).await.unwrap(); simple_rows(&d, "DELETE FROM rv.log").await; w }
                              else { match fresh.query(sql, &[]).await { Ok(w) => w, Err(_) => continue } };
                            let (got, want) = (show(&rows), show(&want));
                            if sql.starts_with("DELETE") { assert_eq!(got[0], want[0], "{} {sql} {cache:?} step {step}", setup.which); }
                            else { assert_eq!(got, want, "{} {sql} {cache:?} step {step} session {s}", setup.which); }
                            right += 1;
                        }
                        Err(e) => { assert_eq!(after, before, "{} {sql} {e:?}", setup.which);
                            let first = sql.split(' ').next().unwrap();
                            *errs.entry(format!("{first} {cache:?} {}", match &e { Error::Postgres(p) => format!("{:?} {p}", p.code()), e => format!("{e:?}") })).or_default() += 1; }
                    }
                }
            }
        }
        println!("{}: {right} right; errors {errs:#?}", setup.which);
        held.let_go().await;
        db.close().await;
    }
}

// Wrong parameter counts and types, and what the connection is after.
#[tokio::test]
async fn rv_params() {
    let _s = SERIAL.lock().await;
    for setup in setups() {
        let db = setup.pool().await;
        for cache in [Cache::Statement, Cache::None] {
            for (k, sql) in ["SELECT 1 AS a", "SELECT $1::int8 + $2::int8 AS a"].iter().enumerate() {
                for _ in 0..3 {
                    let r = tokio::time::timeout(B, query(&db, sql, &(Free(&5i64),), cache)).await.expect("hung");
                    println!("{} {cache:?} count{k}: {:?}", setup.which, r.map(|r| r.len()).map_err(|e| format!("{e} {e:?}").chars().take(260).collect::<String>()));
                }
            }
            let line = |r: morm::Result<Vec<Row>>| match r { Ok(r) => show(&r).join(""), Err(e) => format!("{e} {e:?}").chars().filter(|c| *c != '\n').take(230).collect() };
            for sql in ["SELECT $1 AS a", "SELECT ($1::int8) AS b", "SELECT $1::text AS t"] {
                let w = setup.which;
                println!("{w} {cache:?} {sql} i64: {}", line(query(&db, sql, &(Free(&5i64),), cache).await));
                println!("{w} {cache:?} {sql} i32: {}", line(query(&db, sql, &(Free(&5i32),), cache).await));
                println!("{w} {cache:?} {sql} i16: {}", line(query(&db, sql, &(Free(&5i16),), cache).await));
                println!("{w} {cache:?} {sql} f64: {}", line(query(&db, sql, &(Free(&5f64),), cache).await));
                println!("{w} {cache:?} {sql} txt: {}", line(query(&db, sql, &(Free(&"5".to_string()),), cache).await));
                println!("{w} {cache:?} {sql} i64: {}", line(query(&db, sql, &(Free(&5i64),), cache).await));
            }
        }
        db.close().await;
    }
}

// COPY, empty text, and what follows.
#[tokio::test]
async fn rv_copy() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS rvc; CREATE TABLE rvc (a int4)").await;
    for setup in setups() {
        let db = setup.pool().await;
        for cache in [Cache::Statement, Cache::None] {
            for sql in ["COPY (SELECT 1) TO STDOUT", "", "/* only */", "COPY rvc FROM STDIN"] {
                let r = tokio::time::timeout(Duration::from_secs(4), query(&db, sql, &(), cache)).await;
                println!("{} {cache:?} {sql:?}: {:?}", setup.which, r.map(|r| r.map(|r| r.len()).map_err(|e| e.to_string())));
                for i in 0..3 {
                    let r = tokio::time::timeout(Duration::from_secs(4), query(&db, "SELECT 7 AS a", &(), Cache::Statement)).await;
                    match r { Ok(Ok(r)) => assert_eq!(r[0].get::<_, i32>(0), 7), e => println!("   then {i}: {:?}", e.map(|r| r.map(|r| r.len()).map_err(|e| e.to_string()))) }
                }
            }
        }
        let _ = tokio::time::timeout(Duration::from_secs(5), db.close()).await;
    }
}

// The server session lost the statement, in ways PgBouncer sees and doesn't.
#[tokio::test]
async fn rv_forgotten() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, "DROP TABLE IF EXISTS rvf; CREATE TABLE rvf (a int4); DROP TABLE IF EXISTS rvx; CREATE TABLE rvx (a float8); INSERT INTO rvx VALUES (7)").await;
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        let ins = "INSERT INTO rvf VALUES (1) RETURNING a";
        let sel = "SELECT a FROM rvx";
        let mut n = 0;
        for (i, gone) in ["DEALLOCATE ALL", "DISCARD ALL", "DO $$BEGIN EXECUTE 'DEALLOCATE ALL'; END$$"].into_iter().enumerate() {
            for round in 0..2 {
            for _ in 0..4 { query(&db, ins, &(), Cache::Statement).await.unwrap(); query(&db, sel, &(), Cache::Statement).await.unwrap(); n += 1; }
            for _ in 0..3 { let r = query(&db, gone, &(), Cache::None).await; if let Err(e) = r { println!("{} {gone}: {e}", setup.which); } }
            if i == 2 && setup.pooler && setup.caches { let (a, b) = (query(&db, ins, &(), Cache::Statement).await, query(&db, sel, &(), Cache::Statement).await); println!("{} {gone}: {:?} {:?}", setup.which, a.map(|_| ()), b.map(|_| ()).is_ok()); break; }
            let ty = if (i + round) % 2 == 0 { "int8" } else { "float8" };
            simple_rows(&d, &format!("ALTER TABLE rvx ALTER a TYPE {ty}")).await;
            for k in 0..6 {
                let r = tokio::time::timeout(B, query(&db, ins, &(), Cache::Statement)).await.expect("hung");
                match r { Ok(_) => n += 1, Err(e) => println!("{} after {gone} {k}: {e} {e:?}", setup.which) }
                let r = tokio::time::timeout(B, query(&db, sel, &(), Cache::Statement)).await.expect("hung");
                match r { Ok(r) => { let t = r[0].columns()[0].type_().clone(); assert_eq!(t.name(), ty); if ty == "int8" { assert_eq!(r[0].get::<_, i64>(0), 7) } else { assert_eq!(r[0].get::<_, f64>(0), 7.0) } }, Err(e) => println!("{} sel after {gone} {k}: {e}", setup.which) }
            }
            let c: i64 = simple_rows(&d, "SELECT count(*) FROM rvf").await[0].get(0).unwrap().parse().unwrap();
            assert_eq!(c, n, "{} {gone}", setup.which);
            }
        }
        println!("{} ok {n}", setup.which);
        db.close().await;
    }
}

// Every spelling of FETCH and EXECUTE I can think of.
#[tokio::test]
async fn rv_spelling() {
    let _s = SERIAL.lock().await;
    for setup in setups() {
        let (proxy, db) = setup.proxied().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        let all = async {
            for ty in ["float8", "int8"] {
                let run = async |s: &str| { query(&db, s, &(), Cache::None).await.unwrap(); };
                if ty == "int8" { run("CLOSE c").await; run("DEALLOCATE q").await; }
                run(&format!("DECLARE c CURSOR WITH HOLD FOR SELECT 7::{ty} AS v FROM generate_series(1,99)")).await;
                run(&format!("PREPARE q(int4) AS SELECT 7::{ty} AS v")).await;
                for sql in ["FETCH c", "fEtCh\n1\x0cFROM c", ";;FETCH c", "--x\rFETCH c", "--x\n--y\n\x0b;/*a/*b*/c*/ FETCH NEXT IN c", "/*/ **/*/FETCH c", "\u{c}FETCH c", "/***/FETCH c", "FETCH/**/c", "fetch\"c\"",
                    "EXECUTE q(1)", "execute/**/q (1)", "; EXECUTE\tq(1)", "/*é*/EXECUTE q(1)", "--\n\nExecute \"q\"(1)"] {
                    for cache in [Cache::Statement, Cache::Shape, Cache::Shape, Cache::Statement] {
                        let (r, trips) = proxy.trips(query(&db, sql, &(), cache)).await;
                        match r { Ok(r) => { assert_eq!(r[0].columns()[0].type_().name(), ty, "{} {sql:?}", setup.which); assert_eq!(r.len(), 1); assert_eq!(trips, if setup.caches { 2 } else { 4 }, "{} {sql:?}", setup.which); }
                          Err(e) => println!("{} {sql:?}: {e}", setup.which) }
                    }
                }
                for sql in ["EXPLAIN (COSTS OFF) EXECUTE q(1)", "EXPLAIN (COSTS OFF, ANALYZE, TIMING OFF, SUMMARY OFF) EXECUTE q(1)"] {
                    for _ in 0..2 { let r = query(&db, sql, &(), Cache::Statement).await.unwrap(); assert_eq!(r[0].columns()[0].type_().name(), "text"); }
                }
            }
            query(&db, "CLOSE c", &(), Cache::None).await.unwrap(); query(&db, "DEALLOCATE q", &(), Cache::None).await.unwrap();
        };
        held.only(0, all).await;
        held.let_go().await;
        db.close().await;
    }
}

mod dom {
    use morm::{PgDomain, model};
    #[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
    #[pg_type(name = "rv_dom")]
    pub struct Units(pub i64);
    #[model(table = "rv_par")]
    pub struct RvA { #[col(pk)] pub id: i64, pub v: Units }
    #[model(table = "rv_par")]
    pub struct RvB { #[col(pk)] pub id: i64, #[col(sql = "\"rv_dom\"")] pub v: String }
    #[derive(PgDomain, Clone, Debug, Default, PartialEq)]
    #[pg_type(name = "rv_dom")]
    pub struct Real(pub f64);
    #[model(table = "rv_par")]
    pub struct RvC { #[col(pk)] pub id: i64, pub v: Real }
}
// Public API only: two models of one table whose field is the same domain,
// one as a number and one as text: same SQL text, other carriers.
#[tokio::test]
async fn rv_two_models() {
    use dom::*;
    let _s = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS rv_par; DROP DOMAIN IF EXISTS rv_dom; CREATE DOMAIN rv_dom AS int8; CREATE TABLE rv_par (id int8 PRIMARY KEY, v rv_dom NOT NULL); INSERT INTO rv_par VALUES (1, 7), (2, 3472328296227680311)").await;
    for setup in setups() {
        let db = setup.pool().await;
        for _ in 0..3 {
            let a = db.select::<RvA>().filter().by(RvA::F.v, &Units(7)).count().await;
            println!("{} A v=7: {:?}", setup.which, a.map_err(|e| format!("{e} {e:?}").chars().take(200).collect::<String>()));
        }
        let c = db.select::<RvC>().filter().by(RvC::F.v, &Real(7.0)).count().await;
        println!("{} C v=7.0: {:?}", setup.which, c.map_err(|e| format!("{e} {e:?}").chars().take(200).collect::<String>()));
        for v in ["7", "00000007"] {
            let b = db.select::<RvB>().filter().by(RvB::F.v, &v.to_string()).count().await;
            println!("{} B v={v}: {:?}", setup.which, b.map_err(|e| format!("{e} {e:?}").chars().take(200).collect::<String>()));
            let b = db.select::<RvB>().filter().by(RvB::F.v, &v.to_string()).exists().await;
            println!("{} B v={v} exists: {:?}", setup.which, b.map_err(|e| format!("{e} {e:?}").chars().take(200).collect::<String>()));
        }
        db.close().await;
    }
}

mod mem {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::*};
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);
    pub static COUNT: AtomicUsize = AtomicUsize::new(0);
    pub struct A;
    fn add(n: usize) { let l = LIVE.fetch_add(n, Relaxed) + n; PEAK.fetch_max(l, Relaxed); COUNT.fetch_add(1, Relaxed); }
    unsafe impl GlobalAlloc for A {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { add(l.size()); unsafe { System.alloc(l) } }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Relaxed); unsafe { System.dealloc(p, l) } }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { let q = unsafe { System.realloc(p, l, n) }; add(n); LIVE.fetch_sub(l.size(), Relaxed); q }
    }
    pub fn mb(n: usize) -> f64 { n as f64 / (1 << 20) as f64 }
    pub fn live() -> usize { LIVE.load(Relaxed) }
    pub fn reset() -> usize { let l = live(); PEAK.store(l, Relaxed); l }
    pub fn peak() -> usize { PEAK.load(Relaxed) }
}
#[global_allocator]
static ALLOC: mem::A = mem::A;

async fn count_rows(db: &morm::Db, sql: &str, cache: Cache) -> morm::Result<u64> {
    db.run(morm::Query { text: sql, params: &(), cache, uncounted: false }, morm_tests::session::Count).await
}

// Memory of what's kept aside: one connection, a pool, a dropped call, a cancel, a stuck lookup, a refused one.
#[tokio::test]
async fn rv_memory() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    let Some(setup) = Setup::all().into_iter().find(|s| s.caches && s.pooler) else { return };
    let proxy = morm_tests::proxy::Proxy::to(&setup.host, setup.port.parse().unwrap()).await;
    let fresh = async |rows: u32| {
        simple_rows(&d, &format!("DROP TABLE IF EXISTS rvm, rvml; DROP TYPE IF EXISTS rvm_e CASCADE; CREATE TYPE rvm_e AS ENUM ('a');
            CREATE TABLE rvm (v text, pad text); INSERT INTO rvm SELECT 'a', repeat('x', 1000) FROM generate_series(1, {rows}); CREATE TABLE rvml (a int)")).await;
        Held::renew(&setup.host, &setup.port).await;
    };
    const SQL: &str = "SELECT v, pad FROM rvm";
    let change = "ALTER TABLE rvm ALTER v TYPE rvm_e USING v::rvm_e";
    // One connection: sizes either side of the limit.
    for rows in [4000, 8200, 12000, 16300, 16500, 40000, 200000] {
        fresh(rows).await;
        let db = setup.pool().await;
        assert_eq!(count_rows(&db, SQL, Cache::Statement).await.unwrap(), rows as u64);
        let base0 = mem::reset();
        count_rows(&db, SQL, Cache::Statement).await.unwrap();
        let plain = mem::peak() - base0;
        simple_rows(&d, change).await;
        Held::renew(&setup.host, &setup.port).await;
        let base = mem::reset();
        let r = count_rows(&db, SQL, Cache::Statement).await;
        let peak = mem::peak() - base;
        let left = mem::live() as i64 - base as i64;
        let again = count_rows(&db, SQL, Cache::Statement).await;
        println!("{rows} rows ({:.1} MB): {:?}; peak +{:.1} MB (ordinary read +{:.2}); left {left} B; again {:?}", rows as f64 * 1021.0 / 1048576.0, r.map_err(|e| format!("{e:?}")), mem::mb(peak), mem::mb(plain), again.map_err(|e| e.to_string()));
        db.close().await;
    }
    // A pool of 12 at once (the server side is 3 sessions, so 3 at a time).
    fresh(16000).await;
    let db = setup.pool_at(&setup.host, &setup.port, 12).await;
    let all = || futures_util::future::join_all((0..12).map(|_| count_rows(&db, SQL, Cache::Statement)));
    for _ in 0..3 { for r in all().await { r.unwrap(); } }
    simple_rows(&d, change).await;
    Held::renew(&setup.host, &setup.port).await;
    let base = mem::reset();
    for r in all().await { assert_eq!(r.unwrap(), 16000); }
    println!("12 at once: peak +{:.1} MB, left {}", mem::mb(mem::peak() - base), mem::live() as i64 - base as i64);
    db.close().await;
    // Dropped while keeping, over and over.
    fresh(16000).await;
    let mut dropped = 0;
    let db = setup.pool_at(&setup.host, &setup.port, 2).await;
    for i in 0..30u64 {
        simple_rows(&d, "DROP TYPE IF EXISTS rvm_e2; ALTER TABLE rvm ALTER v TYPE text").await;
        for _ in 0..4 { let _ = count_rows(&db, "SELECT v, pad FROM rvm LIMIT 1", Cache::Statement).await; let _ = count_rows(&db, SQL, Cache::Statement).await; }
        simple_rows(&d, &format!("DROP TYPE IF EXISTS rvm_e; CREATE TYPE rvm_e AS ENUM ('a'); {change}")).await;
        Held::renew(&setup.host, &setup.port).await;
        if tokio::time::timeout(Duration::from_millis(1 + i * 2 / 3), count_rows(&db, SQL, Cache::Statement)).await.is_err() { dropped += 1 }
        if i % 10 == 9 { tokio::time::sleep(Duration::from_millis(600)).await; println!("  {} drops of {}: live {:.2} MB", dropped, i + 1, mem::mb(mem::live())); }
    }
    assert_eq!(count_rows(&db, SQL, Cache::Statement).await.unwrap(), 16000);
    db.close().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    println!("after close: live {:.2} MB", mem::mb(mem::live()));
    // A cancel among the rows kept.
    fresh(3000).await;
    let slow = "SELECT v, pg_sleep(0.002)::text AS s FROM rvm";
    let db = setup.pool().await;
    simple_rows(&d, "TRUNCATE rvm; INSERT INTO rvm VALUES ('a')").await;
    count_rows(&db, slow, Cache::Statement).await.unwrap();
    simple_rows(&d, &format!("INSERT INTO rvm SELECT 'a' FROM generate_series(1,2000); {change}")).await;
    Held::renew(&setup.host, &setup.port).await;
    let (r, _) = tokio::join!(count_rows(&db, slow, Cache::Statement), async {
        tokio::time::sleep(Duration::from_millis(800)).await;
        simple_rows(&d, "SELECT pg_cancel_backend(pid) FROM pg_stat_activity WHERE query LIKE '%pg_sleep(0.002)%' AND pid <> pg_backend_pid() AND state = 'active'").await;
    });
    println!("cancelled: {:?}", r.map_err(|e| match e { Error::Postgres(p) => format!("{:?}", p.code()), e => format!("{e:?}") }));
    println!("then: {:?}", count_rows(&db, SQL, Cache::Statement).await.map_err(|e| e.to_string()));
    db.close().await;
    // A lookup that never answers.
    fresh(3000).await;
    let db = setup.pool_at("127.0.0.1", &proxy.port.to_string(), 1).await;
    count_rows(&db, SQL, Cache::Statement).await.unwrap();
    simple_rows(&d, change).await;
    Held::renew(&setup.host, &setup.port).await;
    let t = std::time::Instant::now();
    let (r, ()) = proxy.preparing(async { let r = tokio::time::timeout(Duration::from_secs(1), count_rows(&db, SQL, Cache::Statement)).await.is_err(); (r, t.elapsed(), tokio::time::timeout(Duration::from_secs(8), count_rows(&db, SQL, Cache::Statement)).await.map_err(|_| "still stuck after 8 s"), t.elapsed()) }, tokio::time::sleep(Duration::from_secs(3))).await;
    println!("stuck lookup: timed out {:?} at {:?}; next call {:?} at {:?}", r.0, r.1, r.2.map(|r| r.map_err(|e| e.to_string())), r.3);
    db.close().await;
    // A lookup Postgres refuses: a write.
    fresh(10).await;
    simple_rows(&d, "DROP ROLE IF EXISTS rvlow").await;
    let db = setup.pool().await;
    let ins = "INSERT INTO rvm VALUES ('a', 'n') RETURNING v";
    count_rows(&db, ins, Cache::Statement).await.unwrap();
    simple_rows(&d, change).await;
    Held::renew(&setup.host, &setup.port).await;
    let held: Vec<_> = { simple_rows(&d, "SET allow_system_table_mods = on; ALTER TABLE pg_catalog.pg_enum RENAME TO pg_enum_x").await; vec![()] };
    for _ in 0..3 { println!("refused lookup: {:?}", count_rows(&db, ins, Cache::Statement).await.map_err(|e| format!("{e} {e:?}").chars().take(250).collect::<String>())); }
    let _ = held;
    simple_rows(&d, "ALTER TABLE pg_catalog.pg_enum_x RENAME TO pg_enum").await;
    println!("rows now {:?}", simple_rows(&d, "SELECT count(*) FROM rvm").await[0].get(0));
    for _ in 0..3 { println!("then: {:?}", count_rows(&db, ins, Cache::Statement).await.map_err(|e| e.to_string())); }
    db.close().await;
}

mod costm { use morm::model;
  #[model(table = "rv_cost")] pub struct RvCost { #[col(pk)] pub id: i64, pub a: i32, pub b: i64, pub c: f64, pub d: String, pub e: String, pub f: bool, pub g: i32, pub h: i64, pub i: i16 } }
#[tokio::test]
async fn rv_cost() {
    use futures_util::TryStreamExt as _;
    use std::sync::atomic::Ordering::Relaxed;
    use std::time::Instant;
    let _s = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, "CREATE TABLE IF NOT EXISTS rv_cost (id int8 PRIMARY KEY, a int4 NOT NULL, b int8 NOT NULL, c float8 NOT NULL, d text NOT NULL, e text NOT NULL, f bool NOT NULL, g int4 NOT NULL, h int8 NOT NULL, i int2 NOT NULL); INSERT INTO rv_cost SELECT i, i, i, i, 'abc', 'defgh', true, i, i, 1 FROM generate_series(1, 10000) i ON CONFLICT DO NOTHING; ANALYZE rv_cost").await;
    let setup = Setup::all().into_iter().find(|s| s.caches).unwrap();
    for setup in [setup, Setup::direct()] {
        let db = setup.pool().await;
        let plain = connect_to(&format!("host={} port={} user=postgres dbname=postgres", setup.host, setup.port)).await;
        let sql = "SELECT id, a, b, c, d, e, f, g, h, i FROM rv_cost WHERE id <= ($1::int8)";
        let st = plain.prepare(sql).await.unwrap();
        for rows in [1i64, 10, 10000] {
            let n = if rows > 100 { 60 } else { 3000 };
            let (mut best, mut al) = ([f64::MAX; 3], [0usize; 3]);
            for _ in 0..8 {
                for k in 0..3 {
                    let (t, c) = (Instant::now(), mem::COUNT.load(Relaxed));
                    for _ in 0..n {
                        let got = match k {
                            0 => db.run(morm::Query { text: sql, params: &(Free(&rows),), cache: Cache::Statement, uncounted: false }, morm_tests::session::Count).await.unwrap(),
                            1 => if rows == 1 { db.get::<costm::RvCost>(1).await.unwrap().is_some() as u64 } else { db.select::<costm::RvCost>().filter().q("id <= $1", &[&rows]).limit(20000).fetch().await.unwrap().len() as u64 },
                            _ => { let mut s = std::pin::pin!(plain.query_raw(&st, [&rows]).await.unwrap()); let mut c = 0; while let Some(_) = s.try_next().await.unwrap() { c += 1 } c }
                        };
                        assert_eq!(got, rows as u64);
                    }
                    best[k] = best[k].min(t.elapsed().as_secs_f64() * 1e6 / n as f64);
                    al[k] = (mem::COUNT.load(Relaxed) - c) / n;
                }
            }
            println!("{:<24} {rows:>5} rows: raw {:.1} us {} allocs | model {:.1} us {} allocs | plain {:.1} us {} allocs", setup.which, best[0], al[0], best[1], al[1], best[2], al[2]);
        }
        db.close().await;
    }
}

// Choice 59: how often a CALL fails after each of several quick changes.
#[tokio::test]
async fn rv_call_stale() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, "DROP PROCEDURE IF EXISTS rvcall; CREATE PROCEDURE rvcall(INOUT v float8) LANGUAGE plpgsql AS 'BEGIN v := 7; END'").await;
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        for s in [0, 1, 2, 0, 1, 2] { held.only(s, query(&db, "CALL rvcall(NULL)", &(), Cache::Statement)).await.0.unwrap(); }
        for (k, ty) in ["int8", "float8", "int8", "float8"].into_iter().enumerate() {
            simple_rows(&d, &format!("DROP PROCEDURE rvcall; CREATE PROCEDURE rvcall(INOUT v {ty}) LANGUAGE plpgsql AS 'BEGIN v := 7; END'")).await;
            let mut line = String::new();
            for s in [0, 0, 0, 1, 1, 1, 2, 2, 2, 0, 1, 2] {
                let r = held.only(s, query(&db, "CALL rvcall(NULL)", &(), Cache::Statement)).await.0;
                line += &match r { Ok(r) => { let t = r[0].columns()[0].type_().name().to_owned(); let v = r[0].get::<_, Raw>(0).0.unwrap(); let want = if ty == "int8" { 7i64.to_be_bytes() } else { 7f64.to_be_bytes() }; if t == ty && v == want { format!("{s}ok ") } else { format!("{s}WRONG({t} {v:?}) ") } }, Err(Error::Postgres(e)) => format!("{s}{} ", e.code().unwrap().code()), Err(e) => format!("{s}{e:?} ") };
            }
            println!("{} change {k}: {line}", setup.which);
        }
        held.let_go().await;
        db.close().await;
    }
}

// A composite's field changes type: its OID stays. What a FromSql written by hand reads.
struct Inner(String);
impl<'a> FromSql<'a> for Inner {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let tokio_postgres::types::Kind::Composite(f) = ty.kind() else { return Err("no composite".into()) };
        let real = u32::from_be_bytes(raw[4..8].try_into()?);
        let v = &raw[12..];
        Ok(Inner(format!("driver says {} (the bytes say oid {real}): {}", f[0].type_(), match *f[0].type_() { Type::FLOAT8 => format!("{:?}", f64::from_sql(f[0].type_(), v)?), Type::INT8 => i64::from_sql(f[0].type_(), v)?.to_string(), _ => "?".into() })))
    }
    fn accepts(_: &Type) -> bool { true }
}
#[tokio::test]
async fn rv_composite() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, "DROP TABLE IF EXISTS rvcomp; DROP TYPE IF EXISTS rvc_t; CREATE TYPE rvc_t AS (x float8); CREATE TABLE rvcomp (a int); INSERT INTO rvcomp VALUES (1)").await;
        let db = setup.pool().await;
        for cache in [Cache::Statement, Cache::None] {
            simple_rows(&d, "DROP TYPE rvc_t; CREATE TYPE rvc_t AS (x float8)").await;
            let sql = "SELECT ROW(7)::rvc_t AS c FROM rvcomp";
            for _ in 0..2 { query(&db, sql, &(), cache).await.unwrap(); }
            simple_rows(&d, "ALTER TYPE rvc_t ALTER ATTRIBUTE x TYPE int8").await;
            for _ in 0..2 { let r = query(&db, sql, &(), cache).await; println!("{} {cache:?}: {}", setup.which, r.map(|r| r[0].get::<_, Inner>(0).0).unwrap_or_else(|e| e.to_string())); }
        }
        db.close().await;
    }
}

// Behind the PgBouncer that requires TLS, on 6618.
async fn tls_pool(max: u32) -> morm::Db {
    let dir = std::env::temp_dir().join("rv-tls"); std::fs::create_dir_all(&dir).unwrap(); let path = dir.join("morm.toml");
    std::fs::write(&path, format!("[database]\nhost = \"127.0.0.1\"\nport = 6618\nuser = \"postgres\"\nname = \"postgres\"\nsslmode = \"require\"\npooler = \"transaction\"\n[pool]\nmin = 1\nmax = {max}\n")).unwrap();
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    morm::Db::connect().await.unwrap()
}
// Nothing held: sessions round robin.
async fn tls_held() -> Held { Held(vec![]) }

mod st { use morm::model;
  #[model(table = "rv_st", extensions = "citext")] pub struct RvSt { #[col(pk)] pub id: i64, pub v: String, pub n: i32 } }
#[tokio::test]
async fn rv_stream() {
    use st::RvSt;
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups().into_iter().chain([Setup { host: "127.0.0.1".into(), port: "6618".into(), pooler: true, caches: true, which: "TLS" }]) {
        for pad in [1, 900] {
            simple_rows(&d, &format!("DROP TABLE IF EXISTS rv_st; DROP EXTENSION IF EXISTS citext CASCADE; CREATE EXTENSION citext SCHEMA public; CREATE TABLE rv_st (id int8 PRIMARY KEY, v text NOT NULL, n int4 NOT NULL); INSERT INTO rv_st SELECT i, i || repeat('x', {pad}), i FROM generate_series(1, 20000) i")).await;
            let tls = setup.which == "TLS";
            if setup.pooler && !tls { Held::renew(&setup.host, &setup.port).await; }
            let db = if tls { tls_pool(1).await } else { setup.pool().await };
            let stream = async |stop: i64| { let (mut n, mut sum) = (0i64, 0i64); let r = tokio::time::timeout(B, db.select::<RvSt>().filter().order().stream(|r| { n += 1; sum += r.id; assert!(r.v.starts_with(&r.id.to_string()) && r.n as i64 == r.id); if n == stop { Err(Error::NotFound) } else { Ok(()) } })).await.expect("hung"); (r.map_err(|e| e.to_string().chars().take(60).collect::<String>()), n, sum) };
            let mut out = vec![];
            for stop in [0, 5, 0] { out.push(stream(stop).await); }
            simple_rows(&d, "ALTER TABLE rv_st ALTER v TYPE citext, ALTER n TYPE int8").await;
            for stop in [5, 0, 7, 0, 0] { out.push(stream(stop).await); let g = db.get::<RvSt>(3).await.map(|r| r.unwrap().n); out.push((g.map(|n| n as u64).map_err(|e| e.to_string().chars().take(60).collect::<String>()), -1, 0)); }
            println!("{} pad {pad}: {out:?}", setup.which);
            db.close().await;
        }
    }
}

// Over the limit in a pool of several connections: how many calls fail, one caller retrying at once.
#[tokio::test]
async fn rv_over_pool() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    let Some(setup) = Setup::all().into_iter().find(|s| s.caches && s.pooler) else { return };
    simple_rows(&d, "DROP TABLE IF EXISTS rvo; DROP TYPE IF EXISTS rvo_e; CREATE TYPE rvo_e AS ENUM ('a'); CREATE TABLE rvo (v text, pad text); INSERT INTO rvo SELECT 'a', repeat('x', 1000) FROM generate_series(1, 20000)").await;
    Held::renew(&setup.host, &setup.port).await;
    let db = setup.pool_at(&setup.host, &setup.port, 8).await;
    let sql = "SELECT v, pad FROM rvo"; let small = "SELECT v FROM rvo LIMIT 1";
    let all = async |sql: &str| futures_util::future::join_all((0..8).map(|_| count_rows(&db, sql, Cache::Statement))).await;
    for _ in 0..3 { for r in all(sql).await { r.unwrap(); } for r in all(small).await { r.unwrap(); } }
    simple_rows(&d, "ALTER TABLE rvo ALTER v TYPE rvo_e USING v::rvo_e").await;
    Held::renew(&setup.host, &setup.port).await;
    for k in 0..4 { let r = all(sql).await; println!("round {k} {}: {} of 8 SchemaChanged, {} ok", setup.which, r.iter().filter(|r| matches!(r, Err(Error::SchemaChanged))).count(), r.iter().filter(|r| r.is_ok()).count()); }
    db.close().await;
}

// SELECT * whose columns swap names, types alike: are values found by name the right ones?
#[tokio::test]
async fn rv_names() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, "DROP TABLE IF EXISTS rvn; CREATE TABLE rvn (a int8, b int8); INSERT INTO rvn VALUES (1, 2)").await;
        if setup.pooler { Held::renew(&setup.host, &setup.port).await; }
        let db = setup.pool().await;
        let q = async || { let r = query(&db, "SELECT * FROM rvn", &(), Cache::Statement).await.unwrap(); (r[0].get::<_, i64>("a"), r[0].get::<_, i64>("b")) };
        for _ in 0..4 { assert_eq!(q().await, (1, 2)); }
        simple_rows(&d, "ALTER TABLE rvn RENAME a TO t; ALTER TABLE rvn RENAME b TO a; ALTER TABLE rvn RENAME t TO b").await;
        if setup.pooler { Held::renew(&setup.host, &setup.port).await; }
        let mut out = vec![]; for _ in 0..4 { out.push(q().await); }
        println!("names {}: {out:?} (right is (2, 1))", setup.which);
        db.close().await;
    }
}

#[tokio::test]
async fn rv_write() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    for setup in setups() {
        simple_rows(&d, "DROP TABLE IF EXISTS rvw; CREATE TABLE rvw (v int8)").await;
        let db = setup.pool().await;
        let sql = "INSERT INTO rvw VALUES ($1) RETURNING v";
        for _ in 0..2 { query(&db, sql, &(Free(&5i64),), Cache::Statement).await.unwrap(); }
        let r = query(&db, sql, &(Free(&7f64),), Cache::Statement).await.map(|r| r[0].get::<_, i64>(0)).map_err(|e| format!("{e:?}").chars().take(110).collect::<String>());
        println!("write {}: {r:?}; stored {:?}", setup.which, simple_rows(&d, "SELECT v FROM rvw").await.iter().map(|r| r.get(0).unwrap().to_owned()).collect::<Vec<_>>());
        db.close().await;
    }
}

// ---- check 2: every pair of parameter shapes, prepared with one and run with the other.
mod sh {
    use morm::{PgComposite, PgDomain, PgEnum};
    #[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)] #[pg_type(name = "rs_en")] pub enum En { #[default] A, B }
    #[derive(PgDomain, Clone, Debug, Default, PartialEq)] #[pg_type(name = "rs_dl")] pub struct DomList(pub Vec<i32>);
    #[derive(PgDomain, Clone, Debug, Default, PartialEq)] #[pg_type(name = "rs_dt")] pub struct DomText(pub String);
    #[derive(PgDomain, Clone, Debug, Default, PartialEq)] #[pg_type(name = "rs_de")] pub struct DomEn(pub En);
    #[derive(PgComposite, Clone, Debug, Default, PartialEq)] #[pg_type(name = "rs_co")] pub struct Co { pub a: i64, pub b: Option<String> }
}
type Bx = Box<dyn std::error::Error + Sync + Send>;
/// Written by hand: writes its own bytes whatever the type, or refuses another type.
struct Hand { carrier: Type, bytes: Vec<u8>, strict: bool }
impl morm::Param for Hand {
    fn cast(&self) -> &'static str { "" }
    fn carrier(&self) -> Type { self.carrier.clone() }
    fn is_null(&self) -> bool { false }
    fn encode(&self, c: &Type, out: &mut bytes::BytesMut) -> Result<tokio_postgres::types::IsNull, Bx> {
        if self.strict && *c != self.carrier { return Err(format!("only as {}", self.carrier.name()).into()); }
        out.extend_from_slice(&self.bytes); Ok(tokio_postgres::types::IsNull::No)
    }
}
fn kinds(co: Type, coa: Type) -> Vec<(&'static str, Box<dyn morm::Param + Send>)> {
    use sh::*;
    let pair = |a: i32| { let mut b = vec![0, 0, 0, 2]; for (o, v) in [(20u32, 7i64.to_be_bytes().to_vec()), (25, b"x".to_vec())] { b.extend(o.to_be_bytes()); b.extend((v.len() as i32).to_be_bytes()); b.extend(v); } let _ = a; b };
    let _ = coa;
    vec![
        ("i64", Box::new(5i64)), ("i64big", Box::new(5_000_000_000i64)), ("i32", Box::new(5i32)), ("i16", Box::new(5i16)), ("u8", Box::new(5u8)), ("u32", Box::new(5u32)), ("u64", Box::new(5u64)), ("i128", Box::new(5i128)),
        ("f64", Box::new(5f64)), ("f32", Box::new(5f32)), ("bool", Box::new(true)), ("String", Box::new("5".to_string())), ("char", Box::new('5')), ("bytes", Box::new(vec![0u8, 0, 0, 5])),
        ("none i64", Box::new(None::<i64>)), ("none text", Box::new(None::<String>)), ("none list", Box::new(None::<Vec<i64>>)), ("some i32", Box::new(Some(5i32))),
        ("[i64]", Box::new(vec![5i64, 6])), ("[i32]", Box::new(vec![5i32, 6])), ("[i16]", Box::new(vec![5i16])), ("[empty i64]", Box::new(Vec::<i64>::new())), ("[opt i64]", Box::new(vec![Some(5i64), None])), ("[f64]", Box::new(vec![5f64])), ("[text]", Box::new(vec!["a".to_string()])), ("[bool]", Box::new(vec![true])),
        ("enum", Box::new(En::A)), ("[enum]", Box::new(vec![En::A, En::B])), ("dom list", Box::new(DomList(vec![1, 2]))), ("dom text", Box::new(DomText("t".into()))), ("dom enum", Box::new(DomEn(En::A))), ("comp", Box::new(Co { a: 7, b: Some("x".into()) })), ("[comp]", Box::new(vec![Co { a: 7, b: None }])),
        ("ts", Box::new(morm::Timestamp::from_unix_micros(1))), ("numeric", Box::new("5.10".parse::<morm::Numeric>().unwrap())), ("json", Box::new(serde_json::json!({"a": 1}))), ("ip", Box::new("10.0.0.1".parse::<std::net::IpAddr>().unwrap())),
        ("range", Box::new(morm::Range::Bounds { lower: std::ops::Bound::Included(1i32), upper: std::ops::Bound::Excluded(5i32) })),
        ("hand unknown", Box::new(Hand { carrier: Type::UNKNOWN, bytes: b"5".to_vec(), strict: false })),
        ("hand unknown strict", Box::new(Hand { carrier: Type::UNKNOWN, bytes: b"5".to_vec(), strict: true })),
        ("hand int4 loose", Box::new(Hand { carrier: Type::INT4, bytes: 5i32.to_be_bytes().to_vec(), strict: false })),
        ("hand int4 strict", Box::new(Hand { carrier: Type::INT4, bytes: 5i32.to_be_bytes().to_vec(), strict: true })),
        ("hand comp", Box::new(Hand { carrier: co.clone(), bytes: pair(0), strict: false })),
        ("hand comp strict", Box::new(Hand { carrier: co, bytes: pair(0), strict: true })),
    ]
}
fn flat(r: morm::Result<Vec<Row>>) -> String {
    match r { Ok(r) => show(&r).join("/"), Err(e) => { let mut t = e.to_string(); let mut s = std::error::Error::source(&e); while let Some(x) = s { t += &format!(" <- {x}"); s = x.source(); } t.replace('\n', " ").chars().take(200).collect() } }
}
#[tokio::test]
async fn rv_shapes() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, "DROP DOMAIN IF EXISTS rs_de, rs_dl, rs_dt; DROP TYPE IF EXISTS rs_co, rs_en CASCADE; CREATE TYPE rs_en AS ENUM ('a', 'b'); CREATE DOMAIN rs_de AS rs_en; CREATE DOMAIN rs_dl AS int4[]; CREATE DOMAIN rs_dt AS text; CREATE TYPE rs_co AS (a int8, b text)").await;
    let oid: u32 = simple_rows(&d, "SELECT 'rs_co'::regtype::oid").await[0].get(0).unwrap().parse().unwrap();
    let co = Type::new("rs_co".into(), oid, tokio_postgres::types::Kind::Composite(vec![tokio_postgres::types::Field::new("a".into(), Type::INT8), tokio_postgres::types::Field::new("b".into(), Type::TEXT)]), "public".into());
    let ks = kinds(co.clone(), co);
    let out = std::env::var("RV_OUT").unwrap();
    for setup in setups().into_iter().filter(|s| s.caches) {
        Held::renew(&setup.host, &setup.port).await;
        let db = setup.pool().await;
        let mut lines = String::new();
        let who = if setup.pooler { "pooled" } else { "direct" };
        for (i, (a, av)) in ks.iter().enumerate() { for (j, (b, bv)) in ks.iter().enumerate() {
            let (av, bv): (&dyn morm::Param, &dyn morm::Param) = (&**av, &**bv);
            for sql in [format!("SELECT $1 AS p{i}_{j}"), format!("SELECT $1::text AS t{i}_{j}, {j}")] {
                let mut one = vec![];
                for v in [av, bv, av] { one.push(flat(tokio::time::timeout(B, query(&db, &sql, &[v][..], Cache::Statement)).await.expect("hung"))); }
                lines += &format!("{a} -> {b} {}: {}\n", &sql[..9.min(sql.len())], one.join(" || "));
            }
        } }
        // Random lists: another number of values, or others in some places.
        let mut r = Rng(0x1234567);
        for n in 0..1500 {
            let k = r.n(5) as usize;
            let first: Vec<usize> = (0..k).map(|_| r.n(ks.len() as u64) as usize).collect();
            let mut line = format!("list {n} {:?}:", first.iter().map(|i| ks[*i].0).collect::<Vec<_>>());
            let sql = format!("SELECT {n} AS n{}", (1..=k).map(|i| format!(", ${i} AS c{i}")).collect::<String>());
            for turn in 0..4 {
                let mut now = first.clone();
                if turn > 0 && turn < 3 { match r.n(4) { 0 => { now.pop(); } 1 => now.push(r.n(ks.len() as u64) as usize), 2 => now.clear(), _ => for x in &mut now { if r.n(2) == 0 { *x = r.n(ks.len() as u64) as usize } } } }
                let v: Vec<&dyn morm::Param> = now.iter().map(|i| { let p: &dyn morm::Param = &*ks[*i].1; p }).collect();
                line += &format!(" || {}", flat(tokio::time::timeout(B, query(&db, &sql, &v[..], Cache::Statement)).await.expect("hung")));
            }
            lines += &line; lines += "\n";
        }
        std::fs::write(format!("{out}-{who}.txt"), lines).unwrap();
        db.close().await;
    }
}

#[tokio::test]
async fn rv_stmts() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    let out = std::env::var("RV_OUT").unwrap();
    let many = format!("SELECT {}", (0..1600).map(|i| format!("{i} AS c{i}")).collect::<Vec<_>>().join(", "));
    let long = format!("SELECT 1 AS {}", "n".repeat(100));
    let cases: Vec<&str> = vec![
        "", ";", ";;", " /* x */ ; -- y", "SELECT 1;", "SELECT 1 ; ;", "SELECT 1\0", "SELECT", "SELECT FROM generate_series(1, 3)", "SELECT FROM rvs", "TABLE rvs", "SELECT * FROM rvs WHERE false", &many, &long, "SELECT 1, 2, 3",
        "BEGIN", "COMMIT", "ROLLBACK", "SAVEPOINT a", "START TRANSACTION READ ONLY", "DECLARE c CURSOR FOR SELECT 1", "DECLARE c CURSOR WITH HOLD FOR SELECT 1", "CLOSE ALL", "LISTEN rvx", "NOTIFY rvx, 'a'", "SELECT pg_notify('rvx', 'b')", "UNLISTEN *", "SET work_mem = '2MB'", "RESET work_mem", "SHOW work_mem", "SHOW ALL",
        "PREPARE rvp AS SELECT 1", "EXPLAIN SELECT 1", "EXPLAIN (ANALYZE, COSTS off, TIMING off, SUMMARY off, BUFFERS off) SELECT 1", "MERGE INTO rvs USING (SELECT 1 AS i) s ON rvs.id = s.i WHEN MATCHED THEN UPDATE SET v = v WHEN NOT MATCHED THEN INSERT VALUES (1, 1)", "INSERT INTO rvs VALUES (1, 1) ON CONFLICT DO NOTHING", "INSERT INTO rvs VALUES (1, 1)", "INSERT INTO rvs SELECT i, i FROM generate_series(100, 110) i ON CONFLICT (id) DO UPDATE SET v = 0 RETURNING v", "UPDATE rvs SET v = v WHERE false RETURNING *", "UPDATE rvs SET v = 1/0", "DELETE FROM rvs WHERE id > 1 RETURNING id",
        "CREATE TABLE rvs_a AS SELECT 1 AS a", "SELECT 1 AS a INTO rvs_b", "CREATE TABLE IF NOT EXISTS rvs (a int)", "DROP TABLE IF EXISTS nosuch", "DROP TABLE nosuch", "TRUNCATE rvs_t", "LOCK TABLE rvs", "ANALYZE rvs", "REINDEX TABLE rvs", "CREATE INDEX CONCURRENTLY IF NOT EXISTS rvs_i ON rvs (v)", "VACUUM rvs", "REFRESH MATERIALIZED VIEW rvs_m", "COMMENT ON TABLE rvs IS 'x'", "GRANT SELECT ON rvs TO postgres", "CHECKPOINT",
        "COPY rvs TO STDOUT", "COPY (SELECT 1) TO STDOUT (FORMAT binary)", "COPY rvs FROM STDIN", "COPY nosuch TO STDOUT", "DO $$ BEGIN RAISE NOTICE 'hi'; END $$", "DO $$ BEGIN PERFORM 1/0; END $$", "SELECT rvs_n()", "CALL rvs_p()", "CALL rvs_po(NULL, 5)", "CALL nosuch()",
        "SELECT 1/(500 - i) AS v FROM generate_series(1, 2000) i", "SELECT repeat('x', 100000) AS v FROM generate_series(1, 5)", "INSERT INTO rvs_d VALUES (1, 99) RETURNING a", "INSERT INTO rvs_d VALUES (1, 99)", "SELECT 'a'::rvs_e AS e, ROW(1, 2) AS r, ARRAY['a']::rvs_e[] AS ea", "SELECT ROW(1,'a')::rvs_c AS c", "SELECT NULL AS n, NULL::rvs_e AS e", "SELECT '[1,2)'::int4range, '1'::xml", "SELECT 1/0", "SELECT nosuch", "SELEC 1", "SELECT 1; SELECT 2", "SELECT $1", "SELECT $1::int8", "SELECT pg_sleep(0.01)", "SELECT set_config('statement_timeout', '0', false)", "SELECT txid_current() > 0 AS t", "FETCH 1 FROM nosuch", "EXECUTE nosuch", "DEALLOCATE nosuch", "WITH RECURSIVE t(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM t WHERE n < 5) SELECT * FROM t", "SELECT (rvs).* FROM rvs", "SELECT rvs FROM rvs LIMIT 1", "SELECT * FROM rvs, rvs_t", "INSERT INTO rvs_ro VALUES (1)", "SELECT pg_terminate_backend(pg_backend_pid())",
    ];
    for setup in setups().into_iter().filter(|s| s.caches) {
        let mut lines = String::new();
        for sql in &cases {
            simple_rows(&d, "DROP TABLE IF EXISTS rvs_a, rvs_b, rvs_d, rvs_dp; DROP MATERIALIZED VIEW IF EXISTS rvs_m; DROP TABLE IF EXISTS rvs, rvs_t; DROP TYPE IF EXISTS rvs_e, rvs_c; CREATE TYPE rvs_e AS ENUM ('a'); CREATE TYPE rvs_c AS (a int, b text); CREATE TABLE rvs (id int8 PRIMARY KEY, v int4); INSERT INTO rvs VALUES (1, 1), (2, 2); CREATE TABLE rvs_t (); CREATE MATERIALIZED VIEW rvs_m AS SELECT 1; CREATE TABLE rvs_dp (a int PRIMARY KEY); CREATE TABLE rvs_d (a int, b int REFERENCES rvs_dp DEFERRABLE INITIALLY DEFERRED);
                CREATE OR REPLACE FUNCTION rvs_n() RETURNS int LANGUAGE plpgsql AS 'BEGIN RAISE NOTICE ''n''; RETURN 1; END'; CREATE OR REPLACE PROCEDURE rvs_p() LANGUAGE plpgsql AS 'BEGIN COMMIT; END'; CREATE OR REPLACE PROCEDURE rvs_po(INOUT a int, b int) LANGUAGE plpgsql AS 'BEGIN a := b; END'").await;
            Held::renew(&setup.host, &setup.port).await;
            let db = setup.pool().await;
            for turn in 0..4 {
                let r = if turn % 2 == 0 { flat(tokio::time::timeout(B, query(&db, sql, &(), Cache::Statement)).await.expect("hung")) } else {
                    let q = morm::Query { text: sql, params: &(), cache: Cache::Statement, uncounted: false };
                    match tokio::time::timeout(B, db.run(q, morm_tests::session::Count)).await.expect("hung") { Ok(n) => format!("count {n}"), Err(e) => flat(Err(e)) } };
                let next = flat(tokio::time::timeout(B, query(&db, "SELECT 1 AS next", &(), Cache::Statement)).await.expect("hung"));
                let s: String = sql.chars().take(70).collect();
                let h = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); r.hash(&mut h); h.finish() };
                lines += &format!("{s:?} {turn}: {} #{} {h:x} | {next}\n", r.chars().take(150).collect::<String>(), r.len());
            }
            db.close().await;
        }
        std::fs::write(format!("{out}-{}.txt", if setup.pooler { "pooled" } else { "direct" }), lines).unwrap();
    }
}

// A composite built from constants, cached, whose attribute changes type; with and without the reset.
#[tokio::test]
async fn rv_const() {
    let _s = SERIAL.lock().await;
    let d = direct().await;
    let sqls = [("row text", "SELECT (ROW(7)::rkc)::text AS t"), ("literal", "SELECT '(7)'::rkc::text AS t"), ("row param", "SELECT (ROW(g + 6)::rkc)::text AS t FROM generate_series(1, 1) g"), ("bare", "SELECT ROW(7)::rkc AS t"), ("array", "SELECT ARRAY[ROW(7)::rkc]::text AS t"), ("function", "SELECT rkcf() AS t"), ("write", "INSERT INTO rkcl SELECT (ROW(7)::rkc)::text RETURNING t")];
    for setup in setups() { for cache in [Cache::Statement, Cache::None] { for (reset, after) in [("no reset", ""), ("reset", "block")] {
        
        for (name, sql) in sqls {
            simple_rows(&d, "DROP TYPE IF EXISTS rkc CASCADE; CREATE TYPE rkc AS (v float8); DROP TABLE IF EXISTS rkcl; CREATE TABLE rkcl (t text); CREATE OR REPLACE FUNCTION rkcf() RETURNS text LANGUAGE plpgsql AS 'BEGIN RETURN (ROW(7)::rkc)::text; END'").await;
            Held::renew(&setup.host, &setup.port).await;
            let db = setup.pool().await;
            for _ in 0..12 { query(&db, sql, &(), cache).await.unwrap(); }
            if after == "block" { let c = connect_to(&format!("host={} port={} user=postgres dbname=postgres", setup.host, setup.port)).await; simple_rows(&c, include_str!("../../.claude/scratch/my/block.sql")).await; } else { simple_rows(&d, "ALTER TYPE rkc ALTER ATTRIBUTE v TYPE int8").await; }
            let mut seen = std::collections::BTreeMap::<String, u32>::new();
            for _ in 0..30 {
                let k = match query(&db, sql, &(), cache).await { Ok(r) => { let b = r[0].get::<_, Raw>(0).0.unwrap(); if name == "bare" { let v = i64::from_be_bytes(b[12..20].try_into().unwrap()); format!("({v})") } else { String::from_utf8(b).unwrap() } } Err(Error::Postgres(e)) => e.code().map_or("?".into(), |c| c.code().to_owned()), Err(e) => format!("{e:?}").chars().take(30).collect() };
                *seen.entry(k).or_default() += 1;
            }
            println!("{}, {cache:?}, {reset}, {name}: {seen:?}", setup.which);
            db.close().await;
        }
    } } }
}
