//! Reviewer's own tests, not for commit.
use std::time::{Duration, Instant};
use morm::{Cache, Db};
use morm_tests::scene::{PLAIN, Scene, scene};
use morm_tests::session;
use morm_tests::simple_rows;
use morm_tests::wait::{self, Exit, Gate};
use tokio_postgres::Client;

async fn count(s: &Scene, c: &Client) -> i64 {
    let sql = format!("SELECT count(*) FROM pg_stat_activity WHERE datname = '{}' AND backend_type = 'client backend' AND application_name <> '{PLAIN}'", s.name);
    simple_rows(c, &sql).await[0].get(0).unwrap().parse().unwrap()
}
async fn pid(db: &Db) -> morm::Result<i32> {
    Ok(session::rows(db, "SELECT pg_backend_pid()").await?[0].get(0))
}
fn sig(pid: i32, s: &str) { assert!(std::process::Command::new("kill").arg(s).arg(pid.to_string()).status().unwrap().success()); }

/// H1: the read at open hangs, its call is dropped, its server process never answers.
#[tokio::test]
async fn h1_dropped_open_after_login_place() {
    let s = scene("rev_h1", None).await;
    let c = s.client().await;
    let db = s.db("max = 1\nwait_timeout = \"1s\"\nservers = \"several\"\n").await;
    pid(&db).await.unwrap();
    let locker = s.client().await;
    simple_rows(&locker, "BEGIN; LOCK TABLE pg_description IN ACCESS EXCLUSIVE MODE").await;
    db.__raise_generation();
    let r = tokio::time::timeout(Duration::from_secs(10), async { wait::dropped_once(pid(&db), wait::blocked(&c)).await }).await;
    r.unwrap();
    let rows = simple_rows(&c, "SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'").await;
    let p: i32 = rows[0].get(0).unwrap().parse().unwrap();
    sig(p, "-STOP");
    simple_rows(&locker, "COMMIT").await;
    let t = Instant::now();
    let mut out = vec![];
    for _ in 0..4 {
        out.push(format!("{:?} at {:?}", pid(&db).await.map_err(|e| e.to_string()), t.elapsed()));
    }
    println!("H1 while hung (wait_timeout 1s): {out:#?} count={} stats size={}", count(&s, &c).await, db.pool_stats().size);
    sig(p, "-CONT");
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!("H1 after: {:?}", pid(&db).await.is_ok());
}

/// H2: logins that hang are cut off by connect_timeout; how many server processes?
#[tokio::test]
async fn h2_login_cut_off() {
    let s = scene("rev_h2", None).await;
    let c = s.client().await;
    s.file(&s.config("max = 1\nwait_timeout = \"5s\"\n").replace("[pool]", "connect_timeout = \"300ms\"\n\n[pool]"));
    let db = Db::connect().await.unwrap();
    pid(&db).await.unwrap();
    let locker = s.client().await;
    simple_rows(&c, "SELECT 1").await;
    simple_rows(&locker, "BEGIN; LOCK TABLE pg_authid IN ACCESS EXCLUSIVE MODE").await;
    db.__raise_generation();
    for i in 0..6 {
        let t = Instant::now();
        let r = pid(&db).await.map_err(|e| format!("{e}"));
        let n = simple_rows(&c, "SELECT count(DISTINCT pid) FROM pg_locks WHERE NOT granted").await;
        println!("H2 call {i}: {r:?} in {:?}; server processes waiting in login: {}", t.elapsed(), n[0].get(0).unwrap());
    }
    simple_rows(&locker, "COMMIT").await;
}

const ROW_A2: &str = "CREATE TYPE st AS ENUM ('a'); \
     CREATE TABLE bad (v text); INSERT INTO bad VALUES ('_morm_retired_x'); \
     CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$";

/// H1b: as H1 for the extra: the replacement's open dropped after login, hung.
#[tokio::test]
async fn h1b_extra_and_share() {
    let s = scene("rev_h1b", None).await;
    s.sql(ROW_A2).await;
    let c = s.client().await;
    let rows = simple_rows(&c, "SELECT (current_setting('max_connections')::int - current_setting('superuser_reserved_connections')::int - coalesce(current_setting('reserved_connections', true), '0')::int - 5) / 3").await;
    let db = s.db(&format!("max = 1\nwait_timeout = \"1s\"\nprocesses = {}\nservers = \"several\"\nstale_cooldown = \"60s\"\n\n[pools.b]\nmin = 1\nmax = 1\n[pools.d]\nmin = 1\nmax = 2\n", rows[0].get(0).unwrap())).await;
    let b = db.pool("b").await.unwrap();
    pid(&db).await.unwrap();
    let locker = s.client().await;
    let pause = morm::__private::pause_extra_open(&db);
    let old = pid(&db).await.unwrap();
    let mut call = Box::pin(session::query(&db, "SELECT f_bad()", &(), Cache::Statement));
    tokio::select! { _ = &mut call => panic!(), () = pause.reached() => {} }
    simple_rows(&locker, "BEGIN; LOCK TABLE pg_description IN ACCESS EXCLUSIVE MODE").await;
    pause.release();
    wait::dropped_once(call, wait::blocked(&c)).await;
    let rows = simple_rows(&c, &format!("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND pid <> {old}")).await;
    println!("H1b blocked {}", rows.len());
    let p: i32 = rows[0].get(0).unwrap().parse().unwrap();
    sig(p, "-STOP");
    simple_rows(&locker, "COMMIT").await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let free = morm::__private::take_extra(&b);
    if free { morm::__private::give_extra(&b); }
    println!("H1b 3 s after the drop, wait_timeout 1 s: extra given back: {free}");
    let config = db.pool_stats().size;
    println!("size {config}");
    let d = b.pool("d");
    drop(db);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let d = d.await;
    println!("H1b pool d (max 2) after the first pool closed: {:?}", d.as_ref().map(|d| d.__limits()).map_err(|e| e.to_string()));
    sig(p, "-CONT");
}

/// H3: a checkout waiting for a place while a connection is idle.
#[tokio::test]
async fn h3_idle_while_waiting() {
    let s = scene("rev_h3", None).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    let db = s.db("max = 2\nmin = 1\nmax_queries = 2\nwait_timeout = \"3s\"\n").await;
    // A: one connection that has run one query, its exit to be held
    let g0 = Gate::numbered(s.client().await, 0);
    let g1 = Gate::numbered(s.client().await, 1);
    g0.close().await; g1.close().await;
    let sa = format!("SELECT pg_backend_pid(), hold_exit() FROM {}", Gate::wait_at(0));
    let sb = format!("SELECT pg_backend_pid() FROM {}", Gate::wait_at(1));
    let mut a = Box::pin(session::rows(&db, &sa));
    tokio::select! { _ = &mut a => panic!(), () = g0.reached(1) => {} }
    let mut b = Box::pin(session::rows(&db, &sb));
    tokio::select! { _ = &mut b => panic!(), () = g1.reached(1) => {} }
    g0.open().await;
    let pa: i32 = a.await.unwrap()[0].get(0);
    let exit = Exit::held(s.client().await, pa).await;
    // A reaches max_queries and retires
    assert_eq!(pid(&db).await.unwrap(), pa);
    exit.begun().await;
    let t = Instant::now();
    let mut x = Box::pin(pid(&db));
    assert!(tokio::time::timeout(Duration::from_millis(300), x.as_mut()).await.is_err());
    g1.open().await;
    let pb: i32 = b.await.unwrap()[0].get(0);
    println!("H3 b is idle now: idle={} size={}", db.pool_stats().idle, db.pool_stats().size);
    let y = tokio::time::timeout(Duration::from_millis(1500), x.as_mut()).await;
    println!("H3 x after 1.5 s more, with an idle connection: {:?} idle={}", y.is_err().then_some("still waiting"), db.pool_stats().idle);
    let r = x.await;
    println!("H3 x: {r:?} (b {pb}) after {:?}, processes {}", t.elapsed(), count(&s, &c).await);
    exit.let_go().await;
}
/// H3b: the same when x waited for its slot first: PoolBusy with an idle connection.
#[tokio::test]
async fn h3b_pool_busy_with_idle() {
    let s = scene("rev_h3b", None).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    let db = s.db("max = 2\nmin = 1\nmax_queries = 2\nwait_timeout = \"3s\"\n").await;
    let g0 = Gate::numbered(s.client().await, 0);
    let g1 = Gate::numbered(s.client().await, 1);
    g0.close().await; g1.close().await;
    pid(&db).await.unwrap();
    let sa = Exit::stopping_at(&Gate::wait_at(0));
    let mut a = Box::pin(session::rows(&db, &sa));
    tokio::select! { _ = &mut a => panic!(), () = g0.reached(1) => {} }
    let sb = format!("SELECT pg_backend_pid() FROM {}", Gate::wait_at(1));
    let mut b = Box::pin(session::rows(&db, &sb));
    tokio::select! { _ = &mut b => panic!(), () = g1.reached(1) => {} }
    let pa: i32 = simple_rows(&c, "SELECT pid FROM pg_stat_activity WHERE datname = current_database() AND query LIKE 'DO $$%'").await[0].get(0).unwrap().parse().unwrap();
    let exit = Exit::held(s.client().await, pa).await;
    let mut x = Box::pin(pid(&db));
    assert!(tokio::time::timeout(Duration::from_millis(300), x.as_mut()).await.is_err());
    g0.open().await; a.await.unwrap();
    tokio::select! { r = &mut x => panic!("{r:?}"), () = exit.begun() => {} }
    assert!(tokio::time::timeout(Duration::from_millis(100), x.as_mut()).await.is_err());
    let t = Instant::now();
    g1.open().await; b.await.unwrap();
    let r = x.await;
    println!("H3b x: {r:?} after {:?} with b idle", t.elapsed());
    let t = Instant::now();
    println!("H3b a later call: {:?} in {:?}", pid(&db).await, t.elapsed());
    exit.let_go().await;
}
/// H3c: after the replace action, three of four exits slow: four quick calls at once.
#[tokio::test]
async fn h3c_after_replace() {
    let s = scene("rev_h3c", None).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    let db = s.db("max = 4\nmin = 4\nwait_timeout = \"3s\"\n").await;
    let sql = format!("SELECT pg_backend_pid(), hold_exit() FROM {}", Gate::WAIT);
    let calls = futures_util::future::join_all((0..4).map(|_| session::rows(&db, &sql)));
    let rows = Gate::new(s.client().await).together(4, calls).await;
    let mut exits = vec![];
    for r in rows.into_iter().skip(1) { exits.push(Exit::held(s.client().await, r.unwrap()[0].get(0)).await); }
    db.__raise_generation();
    let t = Instant::now();
    let calls = futures_util::future::join_all((0..4).map(|_| async { let r = pid(&db).await; (r, t.elapsed()) })).await;
    println!("H3c four SELECTs at once: {calls:?}");
    println!("H3c processes {}", count(&s, &c).await);
    for e in exits { e.let_go().await; }
}

fn rng(seed: &mut u64) -> u64 { *seed ^= *seed << 13; *seed ^= *seed >> 7; *seed ^= *seed << 17; *seed }

/// S: everything at once, two pools, dropped calls at random points, panics, kills, holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 6)]
async fn stress() {
    use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
    use std::sync::Arc;
    let secs: u64 = std::env::var("REV_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    let s = scene("rev_stress", None).await;
    s.sql(ROW_A2).await;
    let c = s.client().await;
    // a budget of 9: a 4, b 4, one extra for both
    let rows = simple_rows(&c, "SELECT (current_setting('max_connections')::int - current_setting('superuser_reserved_connections')::int - coalesce(current_setting('reserved_connections', true), '0')::int - 5) / 9").await;
    let pool = "min = 1\nmax = 4\nmax_queries = 7\nwait_timeout = \"20s\"\nstale_cooldown = \"1s\"\nservers = \"several\"\nmax_holds = 2\n";
    s.file(&format!("{}processes = {}\nmax_lifetime = \"400ms\"\n\n[pools.b]\n{pool}", s.config(pool).replace("[database]\n", "[database]\napplication_name = \"pa\"\n"), rows[0].get(0).unwrap()));
    let a = Db::connect().await.unwrap();
    let b = Arc::new(a.pool("b").await.unwrap());
    let a = Arc::new(a);
    println!("limits {:?} {:?}", a.__limits(), b.__limits());
    for db in [&a, &b] { let clock = session::stop_clock(db); tokio::spawn(async move { loop { tokio::time::sleep(Duration::from_millis(30)).await; clock.advance(Duration::from_secs(1)); } }); }
    let peak = Arc::new(AtomicI64::new(0));
    let w = { let (peak, client, name) = (peak.clone(), s.client().await, s.name.clone());
        tokio::spawn(async move { loop {
            let n: i64 = simple_rows(&client, &format!("SELECT count(*) FROM pg_stat_activity WHERE datname = '{name}' AND backend_type='client backend' AND application_name <> '{PLAIN}'")).await[0].get(0).unwrap().parse().unwrap();
            peak.fetch_max(n, SeqCst); } }) };
    let end = Instant::now() + Duration::from_secs(secs);
    let errs = Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::<String, u64>::new()));
    let mut ts = vec![];
    for i in 0..16u64 {
        let (db, errs) = (if i % 2 == 0 { a.clone() } else { b.clone() }, errs.clone());
        ts.push(tokio::spawn(async move {
            let mut r = 0x9E3779B97F4A7C15u64.wrapping_mul(i + 1);
            while Instant::now() < end {
                let k = rng(&mut r) % 100;
                let cut = Duration::from_micros(rng(&mut r) % 6000);
                let db = db.clone();
                let bad = k % 2 == 0;
                let res = match k {
                    0..=39 => tokio::time::timeout(cut, async { session::query(&*db, if bad { "SELECT f_bad()" } else { "SELECT 1 FROM generate_series(1, 2000)" }, &(), Cache::Statement).await.map(|_| ()) }).await.unwrap_or(Ok(())),
                    40..=79 => session::query(&*db, if bad { "SELECT f_bad()" } else { "SELECT 1" }, &(), Cache::Statement).await.map(|_| ()),
                    80..=83 => session::rows(&*db, "DO $$ BEGIN FOR i IN 1..60 LOOP EXECUTE format('CREATE TEMP TABLE IF NOT EXISTS t%s ()', i); END LOOP; END $$").await.map(|_| ()),
                    84 => { db.__raise_generation(); Ok(()) }
                    85..=86 => session::rows(&*db, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = current_database() AND application_name <> 'morm-tests-plain' AND pid <> pg_backend_pid() ORDER BY random() LIMIT 1").await.map(|_| ()),
                    87..=90 => match tokio::time::timeout(cut * 3, async { let h = db.hold().await?; session::rows(&h, "SELECT 1").await?; h.release().await; Ok::<_, morm::Error>(()) }).await { Ok(r) => r, Err(_) => Ok(()) },
                    91 => { let j = tokio::spawn(async move { let h = db.hold().await; let _ = h; std::panic::resume_unwind(Box::new("x")); }); let _: Result<(), _> = j.await; Ok(()) }
                    _ => { let j = tokio::spawn(async move { let _ = session::query(&*db, "SELECT f_bad()", &(), Cache::Statement).await; }); tokio::time::sleep(cut).await; j.abort(); Ok(()) }
                };
                if let Err(e) = res { let m: String = e.to_string().chars().take(70).collect(); *errs.lock().unwrap().entry(m).or_default() += 1; }
            }
        }));
    }
    for t in ts { t.await.unwrap(); }
    tokio::time::sleep(Duration::from_millis(600)).await;
    w.abort();
    println!("peak {} (bound 9)", peak.load(SeqCst));
    println!("errors {:#?}", errs.lock().unwrap());
    println!("a {:?} repl, {:?} gen; b {:?} {:?}", a.pool_stats().stale_replacements, a.pool_stats().replaced_stale_generation, b.pool_stats().stale_replacements, b.pool_stats().replaced_stale_generation);
    // nothing leaked: the extra is free, and each pool gives max at once
    assert!(morm::__private::take_extra(&a)); morm::__private::give_extra(&a);
    for db in [&a, &b] {
        let g = Gate::new(s.client().await);
        let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
        let t = Instant::now();
        let r = g.together(4, futures_util::future::join_all((0..4).map(|_| session::rows(&**db, &sql)))).await;
        assert!(r.iter().all(|r| r.is_ok()));
        println!("four at once in {:?}", t.elapsed());
    }
    assert!(peak.load(SeqCst) <= 9);
}

/// R: a runtime shut down while an old process is ending and calls wait; the budget comes back.
#[test]
fn runtime_shutdown() {
    let rt = || tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let keep = rt();
    let (s, b, free0) = keep.block_on(async {
        let s = std::sync::Arc::new(scene("rev_rt", None).await);
        s.sql(ROW_A2).await;
        Exit::setup(&s.client().await).await;
        let b = s.db("max = 1\nwait_timeout = \"30s\"\nprocesses = 8\n").await;
        let mut n = 0; while morm::__private::take_extra(&b) { n += 1; } for _ in 0..n { morm::__private::give_extra(&b); }
        (s, b, n)
    });
    let r2 = rt();
    let (db, exit) = r2.block_on(async {
        let db = std::sync::Arc::new(s.db("max = 2\nwait_timeout = \"30s\"\nprocesses = 8\n").await);
        let p: i32 = session::rows(&*db, "SELECT pg_backend_pid(), hold_exit()").await.unwrap()[0].get(0);
        let s2 = s.clone(); let exit = keep.spawn(async move { Exit::held(s2.client().await, p).await }).await.unwrap();
        session::query(&*db, "SELECT f_bad()", &(), Cache::Statement).await.unwrap_err();
        exit.begun().await;
        db.__raise_generation();
        for _ in 0..3 { let db = db.clone(); tokio::spawn(async move { let _ = pid(&db).await; }); }
        tokio::time::sleep(Duration::from_millis(100)).await;
        (db, exit)
    });
    r2.shutdown_background();
    drop(db);
    keep.block_on(async {
        let t = Instant::now();
        loop {
            let mut n = 0; while morm::__private::take_extra(&b) { n += 1; } for _ in 0..n { morm::__private::give_extra(&b); }
            if n == free0 { println!("R budget back after {:?}", t.elapsed()); break; }
            assert!(t.elapsed() < Duration::from_secs(5), "{n} of {free0}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    keep.block_on(async move { println!("R old process still exiting: {}", exit.has_begun().await); exit.let_go().await; drop(b); drop(s); });
}

/// Q: question 11's facts.
#[tokio::test]
async fn q11() {
    for how in ["drop", "close"] {
    let s = scene("rev_q11", None).await;
    s.sql(ROW_A2).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    let rows = simple_rows(&c, "SELECT (current_setting('max_connections')::int - current_setting('superuser_reserved_connections')::int - coalesce(current_setting('reserved_connections', true), '0')::int - 5) / 5").await;
    let conf = format!("max = 4\nmin = 4\nwait_timeout = \"60s\"\nprocesses = {}\n", rows[0].get(0).unwrap());
    let db = s.db(&conf).await;
    let sql = format!("SELECT pg_backend_pid(), hold_exit() FROM {}", Gate::WAIT);
    let calls = futures_util::future::join_all((0..4).map(|_| session::rows(&db, &sql)));
    let rows = Gate::new(s.client().await).together(4, calls).await;
    let mut exits = vec![];
    for r in rows { exits.push(Exit::held(s.client().await, r.unwrap()[0].get(0)).await); }
    if how == "close" { db.close().await; }
    drop(db);
    for e in &exits { e.begun().await; }
    let t = Instant::now();
    let db = s.db(&conf).await;
    println!("Q11 {how}: new pool limits {:?} in {:?}; processes {} of a budget of 5", db.__limits(), t.elapsed(), count(&s, &c).await);
    for e in exits { e.let_go().await; }
    // and a pool closed while its extra's old process is ending
    let p: i32 = session::rows(&db, "SELECT pg_backend_pid(), hold_exit()").await.unwrap()[0].get(0);
    let e = Exit::held(s.client().await, p).await;
    session::query(&db, "SELECT f_bad()", &(), Cache::Statement).await.unwrap_err();
    e.begun().await;
    drop(db);
    let t = Instant::now();
    let c2 = conf.replace("60s", "2s");
    let db = s.db(&c2).await;
    println!("Q11 {how}: after a close with the extra's old process ending: limits {:?} in {:?}", db.__limits(), t.elapsed());
    e.let_go().await;
    }
}
/// Q2: closed with the extra's old process ending, which ends 300 ms later.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn q11b() {
    for budget in [5, 6, 5, 5, 5, 5] {
    let s = scene("rev_q11b", None).await;
    s.sql(ROW_A2).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    let rows = simple_rows(&c, &format!("SELECT (current_setting('max_connections')::int - current_setting('superuser_reserved_connections')::int - coalesce(current_setting('reserved_connections', true), '0')::int - 5) / {budget}")).await;
    let conf = format!("max = 4\nmin = 1\nwait_timeout = \"60s\"\nprocesses = {}\n", rows[0].get(0).unwrap());
    let db = s.db(&conf).await;
    let p: i32 = session::rows(&db, "SELECT pg_backend_pid(), hold_exit()").await.unwrap()[0].get(0);
    let e = Exit::held(s.client().await, p).await;
    session::query(&db, "SELECT f_bad()", &(), Cache::Statement).await.unwrap_err();
    e.begun().await;
    drop(db);
    let t0 = Instant::now();
    let (db, ()) = tokio::join!(s.db(&conf), async { tokio::time::sleep(Duration::from_millis(300)).await; e.let_go().await; });
    println!("Q11b budget {budget}: reopened, limits {:?} in {:?}", db.__limits(), t0.elapsed());
    }
}
/// D: one wait_timeout over the slot and 53300.
#[tokio::test]
async fn deadline_53300() {
    let s = scene("rev_dl", None).await;
    let c = s.client().await;
    simple_rows(&c, "DROP ROLE IF EXISTS rev_r1").await;
    simple_rows(&c, "CREATE ROLE rev_r1 LOGIN").await;
    let conf = s.config("max = 1\nmax_queries = 1\nwait_timeout = \"2s\"\n").replace(&format!("user = \"{}\"", morm_tests::endpoints().user), "user = \"rev_r1\"");
    s.file(&conf);
    let db = Db::connect().await.unwrap();
    let g = Gate::new(s.client().await); g.close().await;
    let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
    let mut a = Box::pin(session::rows(&db, &sql));
    tokio::select! { _ = &mut a => panic!(), () = g.reached(1) => {} }
    simple_rows(&c, "ALTER ROLE rev_r1 CONNECTION LIMIT 0").await;
    let t = Instant::now();
    let mut x = Box::pin(pid(&db));
    assert!(tokio::time::timeout(Duration::from_secs(1), x.as_mut()).await.is_err());
    g.open().await; a.await.unwrap();
    let r = x.await;
    println!("D waited 1 s for its slot, then 53300: {:?} after {:?}", r.map_err(|e| e.to_string()), t.elapsed());
    let t = Instant::now();
    println!("D alone: {:?} after {:?}", pid(&db).await.map_err(|e| e.to_string()), t.elapsed());
    simple_rows(&c, "ALTER ROLE rev_r1 CONNECTION LIMIT -1").await;
    println!("D then {:?}", pid(&db).await.is_ok());
    drop(db);
}
/// H5: the old connection's process hangs (never answers) as it's replaced beside.
#[tokio::test]
async fn h5_old_hangs() {
    for cache in [Cache::None, Cache::Statement] {
    let s = scene("rev_h5", None).await;
    s.sql(ROW_A2).await;
    let db = s.db("max = 1\nwait_timeout = \"1s\"\nprocesses = 1\nstale_cooldown = \"60s\"\n").await;
    let room = |db: &Db| { let mut n = 0; while morm::__private::take_extra(db) { n += 1; } for _ in 0..n { morm::__private::give_extra(db); } n };
    let free = room(&db);
    let old = pid(&db).await.unwrap();
    session::query(&db, "SELECT 1", &(), Cache::Statement).await.unwrap();
    let pause = morm::__private::pause_extra_open(&db);
    let mut call = Box::pin(session::query(&db, "SELECT f_bad()", &(), cache));
    tokio::select! { _ = &mut call => panic!(), () = pause.reached() => {} }
    sig(old, "-STOP");
    pause.release();
    let _ = call.await;
    let t = Instant::now();
    for _ in 0..3 { tokio::time::sleep(Duration::from_millis(1500)).await; println!("H5 {cache:?} extra back after {:?} (wait_timeout 1 s): {}", t.elapsed(), room(&db) == free); }
    sig(old, "-CONT");
    tokio::time::sleep(Duration::from_millis(300)).await;
    println!("H5 {cache:?} once it answers: {}", room(&db) == free);
    drop(db);
    }
}
/// B: other ways out of the pool: a released hold, a dropped hold, idle, a cancelled statement, discard.
#[tokio::test]
async fn branches() {
    let s = scene("rev_br", None).await;
    let c = s.client().await;
    Exit::setup(&c).await;
    for how in ["release", "drop hold", "idle", "cancel", "generation"] {
        let extra = if how == "idle" { "idle_timeout = \"200ms\"\nlast_idle_timeout = \"200ms\"\n" } else { "" };
        let db = s.db(&format!("max = 1\nmax_holds = 1\nwait_timeout = \"2s\"\n{extra}")).await;
        let q = "SELECT pg_backend_pid(), hold_exit()";
        let exit;
        match how {
            "release" | "drop hold" => {
                let h = db.hold().await.unwrap();
                let p: i32 = session::rows(&h, q).await.unwrap()[0].get(0);
                exit = Exit::held(s.client().await, p).await;
                if how == "release" { h.release().await } else { drop(h) }
            }
            "cancel" => {
                let p: i32 = session::rows(&db, q).await.unwrap()[0].get(0);
                exit = Exit::held(s.client().await, p).await;
                let _ = tokio::time::timeout(Duration::from_millis(200), session::rows(&db, "SELECT pg_sleep(60)")).await;
            }
            _ => {
                let p: i32 = session::rows(&db, q).await.unwrap()[0].get(0);
                exit = Exit::held(s.client().await, p).await;
                if how == "generation" { db.__raise_generation(); let _ = tokio::time::timeout(Duration::from_millis(1), pid(&db)).await; }
            }
        }
        exit.begun().await;
        let t = Instant::now();
        let mut x = Box::pin(pid(&db));
        let early = tokio::time::timeout(Duration::from_millis(500), x.as_mut()).await.is_ok();
        let n = count(&s, &c).await;
        exit.let_go().await;
        println!("B {how}: opened before the exit: {early}, processes {n}, then {:?} at {:?}", x.await.is_ok(), t.elapsed());
        drop(db);
    }
}
