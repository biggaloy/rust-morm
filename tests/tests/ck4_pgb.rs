//! check 4 probe behind PgBouncer: never committed.
use std::time::{Duration, Instant};
use morm::{Cache, Conn, Db, model};
use morm_tests::{connect_to, session, simple_rows};
use tokio_postgres::Client;

#[model(table = "ckp")]
pub struct Ckp { #[col(pk)] pub id: i64, pub v: f64, pub tag: String }

fn base() -> u16 { std::env::var("CK_BASE").unwrap().parse().unwrap() } // off
fn pg() -> u16 { std::env::var("CK_PG").unwrap().parse().unwrap() }
async fn direct() -> Client { connect_to(&format!("host=127.0.0.1 port={} user=postgres dbname=postgres", pg())).await }
async fn pool(port: u16, caches: bool, max: u32) -> Db {
    let c = if caches { "" } else { "statement_cache = 0\nshape_cache = 0\n" };
    let text = format!("[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"postgres\"\nname = \"postgres\"\nsslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = {max}\n{c}");
    let p = std::env::temp_dir().join(format!("ck4-{}.toml", std::process::id()));
    std::fs::write(&p, text).unwrap();
    unsafe { std::env::set_var("MORM_CONFIG", &p) };
    Db::connect().await.unwrap()
}
fn short<T: std::fmt::Debug>(r: Result<T, morm::Error>) -> String { match r { Ok(v) => format!("ok {v:?}"), Err(e) => format!("ERR {}", format!("{e:?}").chars().take(170).collect::<String>()) } }

// B: caches off behind 1.26.1 with max_prepared_statements=200, raw SQL before and after an ALTER
#[tokio::test]
async fn b_caches_off_behind_keeping_pgbouncer() {
    let d = direct().await;
    for (name, port) in [("1.26.1 mps=200", 6426), ("1.26.1 mps=0", 6446), ("1.20.1", 6420)] {
        simple_rows(&d, "DROP TABLE IF EXISTS ckp; CREATE TABLE ckp(id int8 primary key, v float8 not null, tag text not null); INSERT INTO ckp SELECT i, 1.5, 'x' FROM generate_series(1,300) i").await;
        let db = pool(base() + port, false, 1).await;
        let q = "SELECT id, tag FROM ckp";
        for _ in 0..9 { assert_eq!(session::rows(&db, q).await.unwrap().len(), 300); }
        simple_rows(&d, "ALTER TABLE ckp ALTER tag TYPE varchar(40)").await;
        let mut out = vec![];
        for _ in 0..9 { out.push(short(session::rows(&db, q).await.map(|r| r.len()))); }
        println!("{name}: after ALTER TYPE: {out:?}");
        let held = simple_rows(&d, "SELECT 1").await.len(); let _ = held;
        db.close().await;
        let db = pool(base() + port, false, 1).await;
        println!("{name}: a new pool: {}", short(session::rows(&db, q).await.map(|r| r.len())));
        db.close().await;
    }
}

// C: caches on behind 1.26.1, a prepare on one session, the run on another, a type changed between
#[tokio::test]
async fn c_prepare_and_run_on_two_sessions() {
    use std::sync::Arc; use tokio::io::{AsyncReadExt, AsyncWriteExt}; use tokio::sync::Notify;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let d = direct().await;
    let port = base() + 6426;
    for how in ["cached", "unnamed"] { for to in ["int8", "timestamptz"] {
        let from = if to == "int8" { "float8" } else { "time" };
        simple_rows(&d, &format!("DROP TABLE IF EXISTS ckp; CREATE TABLE ckp(id int8 primary key, v {from} not null, tag text not null); INSERT INTO ckp VALUES (1, {}, 'x')", if to == "int8" {"1.5"} else {"'12:00'"})).await;
        // proxy to PgBouncer that can hold the next named Bind
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap(); let pp = l.local_addr().unwrap().port();
        let hold = Arc::new(AtomicBool::new(false)); let held_n = Arc::new(Notify::new()); let go = Arc::new(Notify::new());
        { let (hold, held_n, go) = (hold.clone(), held_n.clone(), go.clone());
          tokio::spawn(async move { while let Ok((c, _)) = l.accept().await { let s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap(); let _=(c.set_nodelay(true), s.set_nodelay(true));
            let (mut cr, mut cw) = c.into_split(); let (mut sr, mut sw) = s.into_split();
            tokio::spawn(async move { let _ = tokio::io::copy(&mut sr, &mut cw).await; });
            let (hold, held_n, go) = (hold.clone(), held_n.clone(), go.clone());
            tokio::spawn(async move { let mut tagged = false; loop { let h = if tagged {5} else {4}; let mut m = vec![0; h]; if cr.read_exact(&mut m).await.is_err() { break } let n = u32::from_be_bytes(m[h-4..].try_into().unwrap()) as usize; m.resize(h + n - 4, 0); if cr.read_exact(&mut m[h..]).await.is_err() { break } tagged = true;
                if m[0] == b'B' && m[6] != 0 && hold.swap(false, SeqCst) { held_n.notify_one(); go.notified().await; }
                if sw.write_all(&m).await.is_err() { break } } }); } }); }
        let db = pool(pp, true, 1).await;
        session::rows(&db, "SELECT 1").await.unwrap();
        // every server session held by a transaction, so the test says which is free
        let mut h = vec![]; for _ in 0..3 { let c = connect_to(&format!("host=127.0.0.1 port={port} user=postgres dbname=postgres")).await; simple_rows(&c, "BEGIN; SELECT 1").await; h.push(c); }
        let tag = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let sql = format!("SELECT v, pg_backend_pid() AS pid, {tag}::int8 AS tag FROM ckp");
        let cache = if how == "cached" { Cache::Statement } else { Cache::None };
        simple_rows(&h[0], "COMMIT").await;
        let change = format!("ALTER TABLE ckp ALTER v TYPE {to} USING {}", if to == "int8" { "42" } else { "'2026-01-02 03:04:05Z'::timestamptz" });
        let r = if how == "cached" {
            let first = session::query(&db, &sql, &(), cache).await.unwrap(); println!("first on pid {}", first[0].get::<_, i32>(1));
            simple_rows(&h[0], "BEGIN; SELECT 1").await;
            simple_rows(&d, &change).await;
            simple_rows(&h[1], "COMMIT").await;
            session::query(&db, &sql, &(), cache).await
        } else {
            hold.store(true, SeqCst);
            tokio::join!(session::query(&db, &sql, &(), cache), async { held_n.notified().await; simple_rows(&h[0], "BEGIN; SELECT 1").await; simple_rows(&d, &change).await; simple_rows(&h[1], "COMMIT").await; go.notify_one(); }).0
        };
        let truth = simple_rows(&d, "SELECT v FROM ckp").await[0].get(0).unwrap().to_owned();
        match r { Ok(r) => { let ty = r[0].columns()[0].type_().clone(); let v = if from == "float8" { format!("{:?}", r[0].try_get::<_, f64>(0).map_err(|e| e.to_string())) } else { format!("{:?}", r[0].try_get::<_, time::Time>(0).map_err(|e| e.to_string())) };
            println!("{how} {from}->{to}: on pid {} described as {ty}, read {v}; the row holds {truth}", r[0].get::<_, i32>(1)); }
          Err(e) => println!("{how} {from}->{to}: ERR {e:?}") }
        for c in &h { let _ = c.simple_query("COMMIT").await; }
        db.close().await;
    } }
}

// Choice 40: many raw runs, caches on, behind 1.26.1
#[tokio::test]
async fn d_churn() {
    let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS ckp; CREATE TABLE ckp(id int8 primary key, v float8 not null, tag text not null); INSERT INTO ckp SELECT i, 1.5, 'x' FROM generate_series(1,300) i; CREATE EXTENSION IF NOT EXISTS pg_stat_statements; SELECT pg_stat_statements_reset()").await;
    let n: usize = std::env::var("CK_RUNS").map_or(20000, |s| s.parse().unwrap());
    let db = pool(base() + 6426, true, 6).await;
    let admin = connect_to(&format!("host=127.0.0.1 port={} user=postgres dbname=pgbouncer", base() + 6426)).await;
    // the same through a plain client of PgBouncer, to see each server session
    let see = async |tag: &str| {
        let rss: String = std::process::Command::new("sh").arg("-c").arg("ps -o rss= -p $(cat $CK_PGB_PID)").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap();
        let mem = simple_rows(&admin, "SHOW MEM").await.iter().filter(|r| r.get(0).unwrap().contains("prepared")).map(|r| format!("{}:used={} free={}", r.get(0).unwrap(), r.get(2).unwrap(), r.get(3).unwrap())).collect::<Vec<_>>();
        let b = simple_rows(&d, "SELECT count(*) FROM pg_stat_activity WHERE application_name LIKE '%' AND backend_type='client backend'").await;
        println!("{tag}: pgbouncer rss {rss} kB {mem:?} backends {:?}", b[0].get(0));
        let mut seen = std::collections::BTreeMap::new();
        for _ in 0..12 {
            let r = session::rows(&db, "SELECT pg_backend_pid(), (SELECT count(*) FROM pg_prepared_statements), (SELECT sum(total_bytes)::int8 FROM pg_backend_memory_contexts), (SELECT count(*) FROM pg_prepared_statements WHERE statement LIKE '%hot%' AND statement NOT LIKE '%pg_prepared%')").await.unwrap();
            seen.insert(r[0].get::<_, i32>(0), (r[0].get::<_, i64>(1), r[0].get::<_, i64>(2), r[0].get::<_, i64>(3)));
        }
        println!("   sessions (statements, bytes, hot kept): {seen:?}");
    };
    let hot: Vec<String> = (0..50).map(|i| format!("SELECT /* hot */ count(*), {i} FROM ckp a JOIN ckp b USING (id) JOIN ckp c USING (id) WHERE a.v > $1")).collect();
    let hotrun = async |rounds: usize| { let t = Instant::now(); for _ in 0..rounds { for h in &hot { let v = 1.0f64; session::query(&db, h, &[&v as &dyn morm::Param][..], Cache::Statement).await.unwrap(); } } t.elapsed() / (rounds * hot.len()) as u32 };
    for _ in 0..8 { hotrun(1).await; }
    see("start").await;
    println!("hot statements, no raw load: {:?} each", hotrun(20).await);
    for phase in 0..3 {
        let t = Instant::now();
        for _ in 0..n / 4 {
            let f = || session::rows(&db, "SELECT id FROM ckp WHERE id = 7");
            let r = tokio::join!(f(), f(), f(), f()); r.0.unwrap(); r.1.unwrap(); r.2.unwrap(); r.3.unwrap();
        }
        println!("{n} raw runs in {:?}", t.elapsed());
        see(&format!("after phase {phase}")).await;
    }
    // hot statements mixed with raw load: a hot run per 250 raw ones
    let mut total = Duration::ZERO; let mut k = 0;
    for r in 0..100 { for _ in 0..250 { session::rows(&db, "SELECT id FROM ckp WHERE id = 7").await.unwrap(); }
        let v = 1.0f64; let t = Instant::now(); session::query(&db, &hot[r % 50], &[&v as &dyn morm::Param][..], Cache::Statement).await.unwrap(); total += t.elapsed(); k += 1; }
    println!("hot statement after eviction: {:?} each", total / k);
    println!("hot statements again, warm: {:?} each", { hotrun(3).await; hotrun(20).await });
    let st = simple_rows(&d, "SELECT calls, query FROM pg_stat_statements WHERE query LIKE 'SELECT id FROM ckp%'").await;
    for r in &st { println!("pg_stat_statements: {:?} {:?}", r.get(0), r.get(1)); }
    db.close().await;
}

#[model(table = "cki")]
pub struct Cki { #[col(pk)] pub id: i64, pub n: i32 }

// E: raw runs evict an app's cached statement from PgBouncer's server sessions; then a type changes
#[tokio::test]
async fn e_eviction_then_a_type_change() {
    let d = direct().await;
    for raw in [0usize, 900] {
        simple_rows(&d, "DROP TABLE IF EXISTS cki; CREATE TABLE cki(id int8 primary key, n int4 not null); INSERT INTO cki VALUES (1, 7)").await;
        let db = pool(base() + 6426, true, 1).await;
        let read = || async { db.select::<Cki>().filter().order().all().fetch().await };
        // on every server session
        let mut pids = std::collections::BTreeSet::new();
        for _ in 0..30 { read().await.unwrap(); pids.insert(session::pid(&db).await); read().await.unwrap(); }
        for i in 0..raw { session::rows(&db, if i % 2 == 0 { "SELECT 1" } else { "SELECT 2" }).await.unwrap(); }
        simple_rows(&d, "ALTER TABLE cki ALTER n TYPE int8").await;
        let mut out = vec![];
        for _ in 0..12 { out.push(match read().await { Ok(r) => format!("ok {}", r[0].n), Err(e) => format!("ERR {}", format!("{e}").chars().take(60).collect::<String>()) }); }
        println!("{raw} raw runs, {} sessions, then int -> bigint: {out:?}", pids.len());
        db.close().await;
    }
}

#[model(table = "ckf")]
pub struct Ckf { #[col(pk)] pub id: i64, pub n: f64 }

// F: E's variants: how the server copy went, and whether the generation was raised
#[tokio::test]
async fn f_variants() {
    let d = direct().await;
    let admin = connect_to(&format!("host=127.0.0.1 port={} user=postgres dbname=pgbouncer", base() + 6426)).await;
    for how in ["nothing", "raw 900", "raw 150", "RECONNECT"] { for raised in [false, true] { for to in ["int4 int8", "float8 int8"] {
        simple_rows(&d, "DROP SCHEMA IF EXISTS _morm; CREATE SCHEMA _morm; COMMENT ON SCHEMA _morm IS 'morm statement generation 5'").await;
        let (from, to) = to.split_once(' ').unwrap();
        let t = if from == "int4" { "cki" } else { "ckf" };
        simple_rows(&d, &format!("DROP TABLE IF EXISTS {t}; CREATE TABLE {t}(id int8 primary key, n {from} not null); INSERT INTO {t} VALUES (1, 7)")).await;
        let db = pool(base() + 6426, true, 2).await;
        let read = || async { if from == "int4" { db.select::<Cki>().filter().order().all().fetch().await.map(|r| r[0].n.to_string()) } else { db.select::<Ckf>().filter().order().all().fetch().await.map(|r| format!("{:?}", r[0].n)) } };
        for _ in 0..30 { let r = tokio::join!(read(), read()); r.0.unwrap(); r.1.unwrap(); }
        if let Some(n) = how.strip_prefix("raw ") { for _ in 0..n.parse::<usize>().unwrap() / 2 { let f = || session::rows(&db, "SELECT 1"); let r = tokio::join!(f(), f()); r.0.unwrap(); r.1.unwrap(); } }
        if how == "RECONNECT" { simple_rows(&admin, "RECONNECT").await; tokio::time::sleep(Duration::from_millis(300)).await; for _ in 0..4 { tokio::join!(session::pid(&db), session::pid(&db)); } }
        let g = if raised { "; COMMENT ON SCHEMA _morm IS 'morm statement generation 6'" } else { "" };
        simple_rows(&d, &format!("BEGIN; ALTER TABLE {t} ALTER n TYPE {to}{g}; COMMIT")).await;
        let mut out = std::collections::BTreeMap::new();
        for _ in 0..40 { let k = match read().await { Ok(r) => format!("ok {r}"), Err(e) => format!("ERR {}", format!("{e}").chars().take(40).collect::<String>()) }; *out.entry(k).or_insert(0) += 1; }
        println!("{how:10} raised {raised:5} {from}->{to}: {out:?}");
        db.close().await;
    } } }
    simple_rows(&d, "DROP SCHEMA _morm").await;
}

// G: what a raw run costs, caches off, behind each PgBouncer, and what the server logs
#[tokio::test]
async fn g_costs_off() {
    let d = direct().await;
    simple_rows(&d, "ALTER SYSTEM SET log_statement='all'").await; simple_rows(&d, "SELECT pg_reload_conf()").await; tokio::time::sleep(Duration::from_millis(300)).await;
    let log = || std::fs::read_to_string(std::env::var("CK_LOG").unwrap()).unwrap();
    for (name, port) in [("1.26.1 mps=200", 6426), ("1.26.1 mps=0", 6446), ("1.20.1", 6420)] {
        let db = pool(base() + port, false, 1).await;
        for _ in 0..6 { session::rows(&db, "SELECT 5 AS ckg").await.unwrap(); }
        let from = log().len();
        session::rows(&db, "SELECT 5 AS ckg").await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        println!("== {name}"); for l in log()[from..].lines() { println!("   {}", l.chars().skip(40).take(170).collect::<String>()); }
        db.close().await;
    }
    simple_rows(&d, "ALTER SYSTEM RESET log_statement").await; simple_rows(&d, "SELECT pg_reload_conf()").await;
}

// H: a CALL that commits, then meets a 0A000 of its own, runs twice?
#[tokio::test]
async fn h_call_twice() {
    let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS ckh, ckh2; CREATE TABLE ckh(n int); CREATE TABLE ckh2(a int);
      CREATE OR REPLACE PROCEDURE ckproc() LANGUAGE plpgsql AS $$ BEGIN INSERT INTO ckh VALUES (1); COMMIT;
        DEALLOCATE ALL; EXECUTE 'PREPARE ckq AS SELECT * FROM ckh2'; EXECUTE 'ALTER TABLE ckh2 ADD b' || (random()*1e9)::int || ' int'; EXECUTE 'EXECUTE ckq'; END $$").await;
    for caches in [true, false] { simple_rows(&d, "TRUNCATE ckh").await;
        let db = pool(pg(), caches, 1).await;
        let r = session::rows(&db, "CALL ckproc()").await;
        println!("caches {caches}: {} ; the procedure's committed insert ran {:?} times", short(r.map(|r| r.len())), simple_rows(&d, "SELECT count(*) FROM ckh").await[0].get(0));
        db.close().await; }
}

// I: bytes cut small both ways, large values, caches off
#[tokio::test]
async fn i_cut_bytes() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let d = direct().await;
    simple_rows(&d, "CREATE EXTENSION IF NOT EXISTS citext; DROP TABLE IF EXISTS ckp; CREATE TABLE ckp(id int8 primary key, v float8 not null, tag text not null); INSERT INTO ckp SELECT i, 1.5, repeat('P' || chr(1), 200) FROM generate_series(1,1500) i").await;
    let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap(); let pp = l.local_addr().unwrap().port();
    let port = pg();
    tokio::spawn(async move { while let Ok((c, _)) = l.accept().await { let s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let _ = (c.set_nodelay(true), s.set_nodelay(true));
        let (mut cr, mut cw) = c.into_split(); let (mut sr, mut sw) = s.into_split();
        tokio::spawn(async move { let mut b = vec![0; 4096]; let mut k = 0usize; while let Ok(n) = sr.read(&mut b).await { if n == 0 { break } let mut at = 0; while at < n { k += 1; let e = n.min(at + 1 + (k * 7) % 613); if cw.write_all(&b[at..e]).await.is_err() { return } at = e; if k % 3 == 0 { tokio::task::yield_now().await } } } });
        tokio::spawn(async move { let mut b = vec![0; 97]; while let Ok(n) = cr.read(&mut b).await { if n == 0 || sw.write_all(&b[..n]).await.is_err() { break } } }); } });
    let db = pool(pp, false, 1).await;
    for _ in 0..3 {
        assert_eq!(db.select::<Ckp>().filter().all().fetch().await.unwrap().len(), 1500);
        let big = "B\0s1P".replace('\0', "x").repeat(600_000);
        let r = session::query(&db, "SELECT length($1::text)", &[&big as &dyn morm::Param][..], Cache::None).await.unwrap();
        assert_eq!(r[0].get::<_, i32>(0) as usize, big.len());
        let r = session::query(&db, "SELECT 'P' || $1::text, 'x'::citext", &[&big as &dyn morm::Param][..], Cache::None).await.unwrap();
        assert_eq!(r[0].get::<_, String>(0).len(), big.len() + 1);
        let n = db.select::<Ckp>().filter().qc(Ckp::F.tag, "<>", &big).all().fetch().await.unwrap().len(); assert_eq!(n, 1500);
    }
    db.close().await;
    simple_rows(&d, "ALTER TABLE ckp ALTER tag TYPE citext").await;
    let db = pool(pp, false, 1).await;
    for _ in 0..5 { let r = tokio::time::timeout(Duration::from_secs(20), db.select::<Ckp>().filter().all().fetch()).await.expect("hang"); println!("{}", short(r.map(|r| r.len()))); }
    db.close().await;
}

// J: a column added, SELECT * and RETURNING *, caches off behind a PgBouncer that keeps statements
#[tokio::test]
async fn j_add_column() {
    let d = direct().await;
    for (name, port, caches) in [("1.26.1 mps=200 off", 6426, false), ("1.26.1 mps=200 on", 6426, true), ("1.20.1 off", 6420, false)] {
        simple_rows(&d, "DROP TABLE IF EXISTS ckj; CREATE TABLE ckj(id int8, n int4); INSERT INTO ckj VALUES (1, 7)").await;
        let db = pool(base() + port, caches, 1).await;
        let (a, b) = ("SELECT * FROM ckj WHERE id = 1", "INSERT INTO ckj(id) VALUES (2) RETURNING *");
        for _ in 0..6 { session::rows(&db, a).await.unwrap(); session::rows(&db, b).await.unwrap(); }
        simple_rows(&d, "ALTER TABLE ckj ADD extra text").await;
        let mut ok = (0, 0); let mut last = String::new();
        for _ in 0..10 { match session::rows(&db, a).await { Ok(_) => ok.0 += 1, Err(e) => last = short::<()>(Err(e)) } if session::rows(&db, b).await.is_ok() { ok.1 += 1 } }
        db.close().await;
        let db = pool(base() + port, caches, 1).await; let n = session::rows(&db, a).await.is_ok();
        println!("{name}: after ADD COLUMN, SELECT * ok {}/10, INSERT .. RETURNING * ok {}/10, a new pool ok {n} {last}", ok.0, ok.1);
        db.close().await;
    }
}

// K: what the watch costs (release build)
#[tokio::test]
async fn k_watch_cost() {
    let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS cki; CREATE TABLE cki(id int8 primary key, n int4 not null); INSERT INTO cki SELECT i, 7 FROM generate_series(1,200000) i; ANALYZE cki").await;
    let port = pg();
    for round in 0..3 { for caches in [false, true] {
        let db = pool(port, caches, 1).await;
        let t = Instant::now(); for _ in 0..10 { assert_eq!(db.select::<Cki>().filter().all().fetch().await.unwrap().len(), 200_000); } let big = t.elapsed() / 10;
        let t = Instant::now(); for i in 0..20_000i64 { db.select::<Cki>().filter().by(Cki::F.id, &(i + 1)).all().fetch().await.unwrap(); } let small = t.elapsed() / 20_000;
        println!("round {round} caches {caches}: 200k rows {big:?}, one row {small:?}");
        db.close().await;
    } }
}
