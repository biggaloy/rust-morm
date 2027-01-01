//! check 4 probe: never committed.
use std::time::Duration;
use morm::{Cache, Conn, Db, Error, model};
use morm_tests::scene::{Scene, scene};
use morm_tests::{endpoints, session, simple_rows};

#[model(table = "ck")]
pub struct Ck { #[col(pk)] pub id: i64, pub tag: String }

const MODES: [&str; 3] = ["direct", "pooled", "off"];
async fn db(s: &Scene, mode: &str, max: u32) -> Db {
    let caches = if mode == "off" { "statement_cache = 0\nshape_cache = 0\n" } else { "" };
    let mut text = s.config(&format!("max = {max}\n{caches}"));
    if mode != "direct" { text = text.replace("\n\n[pool]", "\npooler = \"transaction\"\n\n[pool]"); }
    s.file(&text);
    Db::connect().await.unwrap()
}
const SETUP: &str = "
 CREATE EXTENSION IF NOT EXISTS citext;
 CREATE TYPE e1 AS ENUM ('a','b'); CREATE TYPE e2 AS ENUM ('a','b'); CREATE TYPE e3 AS ENUM ('a','b');
 CREATE DOMAIN d1 AS e1; CREATE DOMAIN d2 AS d1; CREATE DOMAIN di AS int;
 CREATE TYPE inner_c AS (e e2, t text); CREATE TYPE outer_c AS (i inner_c, a inner_c[], d d2, r numrange);
 CREATE TYPE fr AS RANGE (subtype = float8);
 CREATE TABLE ck (id int8 PRIMARY KEY, tag text NOT NULL);
 CREATE TABLE every (id int8, e e1, d d2, da d2[], dia di[], c outer_c, ca outer_c[], r fr, m fr_multirange, ct citext, cta citext[]);
 INSERT INTO ck SELECT i, 'x' FROM generate_series(1,20000) i;
 INSERT INTO every SELECT i, 'a', 'b', ARRAY['a','b']::d2[], ARRAY[1,2]::di[],
   ROW(ROW('a','t')::inner_c, ARRAY[ROW('b','u')::inner_c], 'a', '[1,2]')::outer_c,
   ARRAY[ROW(ROW('a','t')::inner_c, ARRAY[ROW('b','u')::inner_c], 'a', '[1,2]')::outer_c],
   '[1,2]'::fr, '{[1,2]}'::fr_multirange, 'x', ARRAY['y']::citext[] FROM generate_series(1,20000) i;
 CREATE FUNCTION srf() RETURNS SETOF e3 LANGUAGE sql AS $$ SELECT 'a'::e3 FROM generate_series(1,20000) $$;
 CREATE PROCEDURE pr(INOUT x e3, INOUT y outer_c) LANGUAGE plpgsql AS $$ BEGIN x := 'b'; END $$;
";
#[tokio::test]
async fn hunt_hangs() {
    let s = scene("ck_hunt", None).await;
    s.sql(SETUP).await;
    for mode in MODES {
        for (sql, n) in [
            ("SELECT e FROM every", 20000), ("SELECT d FROM every", 20000), ("SELECT da FROM every", 20000),
            ("SELECT dia FROM every", 20000), ("SELECT c FROM every", 20000), ("SELECT ca FROM every", 20000),
            ("SELECT r, m FROM every", 20000), ("SELECT ct, cta FROM every", 20000), ("SELECT every FROM every", 20000),
            ("SELECT ROW(e, c) FROM every", 20000), ("SELECT * FROM every", 20000), ("SELECT srf()", 20000),
            ("TABLE every", 20000), ("WITH x AS (UPDATE every SET id = id RETURNING *) SELECT * FROM x", 20000),
            ("INSERT INTO every SELECT * FROM every RETURNING *", 20000),
            ("DELETE FROM every WHERE ctid IN (SELECT ctid FROM every OFFSET 20000) RETURNING *", 20000),
            ("CALL pr('a', NULL)", 1), ("EXPLAIN SELECT * FROM every", 1), ("SHOW work_mem", 1),
            (";;SELECT e FROM every", 20000), ("VALUES ('a'::e1),('b')", 2),
            ("VACUUM every", 0), ("SELECT DISTINCT ON (id) every FROM every", 20000),
        ] {
            let d = db(&s, mode, 1).await;
            let t = std::time::Instant::now();
            let r = tokio::time::timeout(Duration::from_secs(15), session::rows(&d, sql)).await;
            let out = match &r { Err(_) => "HANGS".into(), Ok(Ok(r)) => format!("{} rows", r.len()), Ok(Err(e)) => format!("ERR {e}") };
            let good = matches!(&r, Ok(Ok(r)) if r.len() == n);
            println!("{} {mode:7} {sql:60.60} {out:.200} {:?}", if good {"  "} else {"!!"}, t.elapsed());
            if r.is_ok() { d.close().await; }
        }
    }
}

#[tokio::test]
async fn cancels() {
    let s = scene("ck_cancel", None).await;
    s.sql(SETUP).await;
    for mode in MODES {
        let d = db(&s, mode, 3).await;
        let mut done = 0; let mut cut = 0;
        for i in 0..400u64 {
            let sqls = ["SELECT every FROM every LIMIT 3000", "INSERT INTO ck SELECT max(id)+1, 'z' FROM ck RETURNING id", "SELECT srf()", "SELECT ca FROM every LIMIT 10"];
            let f = |k: usize| { let d = &d; async move { tokio::time::timeout(Duration::from_micros(100 + (i * 37 + k as u64 * 911) % 9000), session::rows(d, sqls[k % 4])).await } };
            let r = tokio::join!(f(0), f(1), f(2), f(3), f(4));
            for ok in [r.0.is_ok(), r.1.is_ok(), r.2.is_ok(), r.3.is_ok(), r.4.is_ok()] { if ok { done += 1 } else { cut += 1 } }
        }
        let after = tokio::time::timeout(Duration::from_secs(20), session::rows(&d, "SELECT every FROM every")).await;
        let n = after.expect("hang after cancels").unwrap().len();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let c = s.client().await;
        let st = simple_rows(&c, "SELECT count(*) FILTER (WHERE state LIKE 'idle in%'), count(*) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid()").await;
        println!("{mode}: done {done} cut {cut} rows after {n}; idle in tx {:?} sessions {:?}; {:?}", st[0].get(0), st[0].get(1), d.pool_stats());
        d.close().await;
    }
}

// the caught lookup: slot and budget return, many times, concurrently
#[tokio::test]
async fn caught_many() {
    let s = scene("ck_caught", None).await;
    s.sql(SETUP).await;
    s.sql("ALTER TABLE ck ALTER tag TYPE citext").await;
    let d = db(&s, "off", 3).await;
    let t = std::time::Instant::now();
    let mut errs = 0;
    for _ in 0..50 {
        let f = || async { tokio::time::timeout(Duration::from_secs(20), d.select::<Ck>().filter().all().fetch()).await.expect("hang") };
        let r = tokio::join!(f(), f(), f(), f(), f(), f());
        for r in [r.0, r.1, r.2, r.3, r.4, r.5] { match r { Err(Error::SchemaMismatch(_)) => errs += 1, o => panic!("{:?}", o.map(|r| r.len())) } }
    }
    let e = d.select::<Ck>().filter().all().fetch().await.unwrap_err();
    println!("{errs} caught in {:?}\n{e}", t.elapsed());
    // known type on a connection: same read then works?
    for _ in 0..6 { session::rows(&d, "SELECT 'x'::citext").await.unwrap(); }
    let r = d.select::<Ck>().filter().all().fetch().await;
    println!("after raw citext on every connection: {:?}", r.map(|r| r.len()).map_err(|e| e.to_string().chars().take(80).collect::<String>()));
    tokio::time::sleep(Duration::from_millis(700)).await;
    let c = s.client().await;
    let st = simple_rows(&c, "SELECT count(*), coalesce(string_agg(state, ','),'') FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid()").await;
    println!("sessions left {:?} {:?} {:?}", st[0].get(0), st[0].get(1), d.pool_stats());
    d.close().await;
}

// statements that refuse a transaction block, or care about one
#[tokio::test]
async fn refuses_block() {
    let s = scene("ck_block", None).await;
    s.sql(SETUP).await;
    for mode in MODES {
        let d = db(&s, mode, 1).await;
        for sql in ["VACUUM ck", "CREATE INDEX CONCURRENTLY ON ck(tag)", "REINDEX TABLE CONCURRENTLY ck",
            "CREATE DATABASE ck_tmp_db", "DROP DATABASE ck_tmp_db", "ALTER SYSTEM SET work_mem = '4MB'", "ALTER SYSTEM RESET work_mem",
            "DO $$ BEGIN INSERT INTO ck VALUES (-1,'q'); COMMIT; DELETE FROM ck WHERE id=-1; END $$",
            "SELECT pg_export_snapshot()", "SELECT pg_current_xact_id_if_assigned()", "CHECKPOINT", "CLUSTER",
            "EXPLAIN ANALYZE SELECT * FROM every", "LISTEN x", "SELECT txid_current()", "SELECT set_config('work_mem','7MB',false)",
            "SELECT pg_advisory_lock(7)", "SELECT pg_advisory_unlock(7)", "SELECT 1 FROM ck FOR UPDATE", "COPY ck TO STDOUT",
            "BEGIN", "SELECT 1", "COMMIT", "SELECT"] {
            let r = tokio::time::timeout(Duration::from_secs(20), session::rows(&d, sql)).await;
            println!("{mode:7} {sql:50.50} {}", match r { Err(_) => "HANGS".into(), Ok(Ok(r)) => format!("ok {}", r.len()), Ok(Err(e)) => format!("ERR {e}") });
        }
        let _ = (endpoints(), Cache::None);
        d.close().await;
    }
}
