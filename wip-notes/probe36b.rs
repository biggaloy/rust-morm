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
#[allow(dead_code)]
fn short(e: impl std::fmt::Display + std::fmt::Debug) -> String {
    let d = format!("{e}"); let mut s = if d == "db error" { format!("{e:?}").split("message: ").nth(1).unwrap_or("?").to_owned() } else { d }; s.truncate(110); s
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
            let r = &rows[0];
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


use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;

/// A proxy to `port` that hands bytes on in pieces of 1 to `chop`, or holds
/// the next Bind of a named statement while `hold` is set.
struct Px { port: u16, hold: Arc<AtomicBool>, held: Arc<Notify>, go: Arc<Notify> }
async fn proxy(port: &str, chop: usize) -> Px {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let px = Px { port: l.local_addr().unwrap().port(), hold: Default::default(), held: Default::default(), go: Default::default() };
    let (hold, held, go) = (px.hold.clone(), px.held.clone(), px.go.clone());
    let to = format!("127.0.0.1:{port}");
    tokio::spawn(async move {
        while let Ok((c, _)) = l.accept().await {
            let s = tokio::net::TcpStream::connect(&to).await.unwrap();
            c.set_nodelay(true).unwrap(); s.set_nodelay(true).unwrap();
            let (mut cr, mut cw) = c.into_split(); let (mut sr, mut sw) = s.into_split();
            let (hold, held, go) = (hold.clone(), held.clone(), go.clone());
            tokio::spawn(async move {
                let mut b = vec![0; 65536]; let mut k = 1;
                while let Ok(n @ 1..) = cr.read(&mut b).await {
                    // Every run is its own write here: a B at the start.
                    if b[..n].windows(10).any(|w| w == [b'E', 0, 0, 0, 9, 0, 0, 0, 0, 0]) && hold.swap(false, Ordering::SeqCst) { held.notify_one(); go.notified().await; }
                    let mut r = &b[..n];
                    while !r.is_empty() { let m = if chop == 0 { r.len() } else { k = k % chop + 1; k.min(r.len()) }; if sw.write_all(&r[..m]).await.is_err() { return } r = &r[m..]; if chop > 0 { tokio::task::yield_now().await; } }
                }
                let _ = sw.shutdown().await;
            });
            tokio::spawn(async move {
                let mut b = vec![0; 65536]; let mut k = 3;
                while let Ok(n @ 1..) = sr.read(&mut b).await {
                    let mut r = &b[..n];
                    while !r.is_empty() { let m = if chop == 0 { r.len() } else { k = k % chop + 1; k.min(r.len()) }; if cw.write_all(&r[..m]).await.is_err() { return } r = &r[m..]; if chop > 0 { tokio::task::yield_now().await; } }
                }
                let _ = cw.shutdown().await;
            });
        }
    });
    px
}
const SETUP: &str = "DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, v float8 NOT NULL); INSERT INTO q36_r VALUES (1, 7)";
const CHANGE: &str = "ALTER TABLE q36_r ALTER v TYPE bigint";

#[tokio::test]
async fn b_race() {
    let _s = SERIAL.lock().await; let d = direct().await;
    for cache in [Cache::None, Cache::Statement] {
        simple_rows(&d, SETUP).await;
        let px = proxy(var("P36_POOL"), 0).await;
        let db = pool(&px.port.to_string(), true, true, 1).await;
        let mut b = vec![]; for _ in 0..2 { b.push(raw(&db, "SELECT v FROM q36_r", cache).await); }
        px.hold.store(true, Ordering::SeqCst);
        let (r, ()) = tokio::join!(raw(&db, "SELECT v FROM q36_r", cache), async { px.held.notified().await; simple_rows(&d, CHANGE).await; reconnect().await; px.go.notify_one(); });
        println!("race {cache:?} | before {} | held run {r} | next {}", show(b), raw(&db, "SELECT v FROM q36_r", cache).await);
        db.close().await;
    }
}

#[tokio::test]
async fn c_evicted() {
    let _s = SERIAL.lock().await; let d = direct().await;
    simple_rows(&d, "DROP TABLE IF EXISTS q36_f; CREATE TABLE q36_f(id int8 primary key, v float8 NOT NULL); INSERT INTO q36_f VALUES (1, 7)").await;
    let db = pool(var("P36_POOL"), true, true, 1).await;
    let mut b = vec![]; for _ in 0..3 { b.extend(model_case!(db, QFloat, "list")); }
    for _ in 0..900 { raw(&db, "SELECT 1", Cache::None).await; }
    simple_rows(&d, "ALTER TABLE q36_f ALTER v TYPE bigint").await;
    let mut a = vec![]; for _ in 0..6 { a.extend(model_case!(db, QFloat, "list")); }
    println!("S15-29 after 900 raw | before {} | after {}", show(b), show(a));
    db.close().await;
}

#[tokio::test]
async fn d_big() {
    let _s = SERIAL.lock().await; let d = direct().await;
    for (mb, text) in [(8, "8 MB"), (40, "40 MB")] {
        simple_rows(&d, &format!("DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, v float8 NOT NULL, pad text NOT NULL); INSERT INTO q36_r SELECT g, 7, repeat('x', 1000) FROM generate_series(1,{}) g", mb * 1000)).await;
        let db = pool(var("P36_POOL"), true, true, 1).await;
        let b = raw(&db, "SELECT v, id FROM q36_r, LATERAL (SELECT pad) p ORDER BY id", Cache::Statement).await;
        let sql = "SELECT v, pad FROM q36_r";
        let cut = |s: String| { let mut s = s.replace('x', ""); s.truncate(120); s };
        let b2 = cut(raw(&db, sql, Cache::Statement).await);
        simple_rows(&d, CHANGE).await; tokio::time::sleep(std::time::Duration::from_millis(1500)).await; reconnect().await; tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let mut a = vec![]; for _ in 0..3 { a.push(cut(raw(&db, sql, Cache::Statement).await)); }
        println!("big {text} | before {b} {b2} | after {}", show(a));
        db.close().await;
    }
}

#[tokio::test]
async fn e_old_plan_alive() {
    let _s = SERIAL.lock().await; let d = direct().await;
    simple_rows(&d, SETUP).await;
    let db = pool(var("P36_POOL"), true, true, 1).await;
    let mut b = vec![]; for _ in 0..9 { b.push(raw(&db, "SELECT v FROM q36_r", Cache::Statement).await); }
    simple_rows(&d, CHANGE).await;
    let mut a = vec![]; for _ in 0..12 { a.push(raw(&db, "SELECT v FROM q36_r", Cache::Statement).await); }
    println!("sessions still holding it | before {} | after {}", show(b), show(a));
    db.close().await;
}

#[tokio::test]
async fn f_off() {
    let _s = SERIAL.lock().await; let d = direct().await;
    let port = var("P36_OFF");
    for (name, change) in [("float->bigint", CHANGE)] {
        simple_rows(&d, SETUP).await;
        let db = pool(port, true, false, 1).await;
        let mut b = vec![]; for _ in 0..3 { b.push(raw(&db, "SELECT v FROM q36_r", Cache::Statement).await); }
        simple_rows(&d, change).await;
        let mut a = vec![]; for _ in 0..6 { a.push(raw(&db, "SELECT v FROM q36_r", Cache::Statement).await); }
        println!("off | raw {name} | before {} | after {}", show(b), show(a));
        db.close().await;
    }
    simple_rows(&d, "DROP TABLE IF EXISTS q36_f; CREATE TABLE q36_f(id int8 primary key, v float8 NOT NULL); INSERT INTO q36_f VALUES (1, 7)").await;
    let db = pool(port, true, false, 1).await;
    let b = model_case!(db, QFloat, "get");
    simple_rows(&d, "ALTER TABLE q36_f ALTER v TYPE bigint").await;
    let a = model_case!(db, QFloat, "get");
    println!("off | model get float->bigint | before {} | after {}", show(b), show(a));
    db.close().await;
}

/// Values are always 7 whatever the type; anything else is a wrong read.
#[tokio::test]
async fn g_stress() {
    let _s = SERIAL.lock().await; let d = direct().await;
    let secs: u64 = std::env::var("P36_SECS").map_or(10, |s| s.parse().unwrap());
    let chop: usize = std::env::var("P36_CHOP").map_or(0, |s| s.parse().unwrap());
    simple_rows(&d, "DROP TABLE IF EXISTS q36_x, q36_log; CREATE TABLE q36_x(id int8 primary key, a int4 NOT NULL DEFAULT 11, v float8 NOT NULL); INSERT INTO q36_x(id, v) SELECT g, 7 FROM generate_series(1,300) g; CREATE TABLE q36_log(k int8 primary key, v float8 NOT NULL)").await;
    let px = proxy(var("P36_POOL"), chop).await;
    let db = Arc::new(pool(&px.port.to_string(), true, true, 6).await);
    let stop = Arc::new(AtomicBool::new(false)); let key = Arc::new(AtomicU64::new(0));
    let (ok, wrong, err, inserted) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(std::sync::Mutex::new(BTreeMap::<String, u64>::new())), Arc::new(AtomicU64::new(0)));
    let mut tasks = vec![];
    for t in 0..18_u64 {
        let (db, stop, key, ok, wrong, err, inserted) = (db.clone(), stop.clone(), key.clone(), ok.clone(), wrong.clone(), err.clone(), inserted.clone());
        tasks.push(tokio::spawn(async move {
            let mut i = t;
            while !stop.load(Ordering::Relaxed) {
                i += 1;
                let cache = if i % 7 == 0 { Cache::None } else { Cache::Statement };
                let k; let sql = match i % 4 {
                    0 => "SELECT v FROM q36_x ORDER BY id".to_owned(),
                    1 => "SELECT * FROM q36_x WHERE id < 50".to_owned(),
                    2 => "SELECT id, v, a FROM q36_x WHERE id = 3".to_owned(),
                    _ => { k = key.fetch_add(1, Ordering::Relaxed); format!("INSERT INTO q36_log(k, v) VALUES ({}, 7) RETURNING v", k) }
                };
                // The insert's text is its own, so bind nothing and vary through a shared text half the time.
                let done = if std::env::var_os("P36_CANCEL").is_some() {
                    let us = 100 + (i * 7919) % 6000;
                    match tokio::time::timeout(std::time::Duration::from_micros(us), query(&*db, &sql, &(), cache)).await { Ok(r) => r, Err(_) => { *err.lock().unwrap().entry("cut off".into()).or_default() += 1; continue } }
                } else { query(&*db, &sql, &(), cache).await };
                match done {
                    Ok(rows) => {
                        if i % 4 == 3 { inserted.fetch_add(1, Ordering::Relaxed); }
                        let want = match i % 4 { 0 => 300, 1 => 49, _ => 1 };
                        let mut good = rows.len() == want;
                        for r in &rows { for c in 0..r.len() {
                            let v: Result<AnyV, _> = r.try_get(c);
                            let v = v.map_or_else(|e| format!("x:{e}"), |v| v.0);
                            let v = v.split_once(':').unwrap().1.to_owned();
                            good &= match r.columns()[c].name() { "v" => v.parse::<f64>() == Ok(7.0), "a" => v.parse::<f64>() == Ok(11.0), "w" => v == "13", "id" => v.parse::<f64>().is_ok_and(|x| (1.0..=300.0).contains(&x)), _ => false };
                        } }
                        if good { ok.fetch_add(1, Ordering::Relaxed); } else {
                            if wrong.fetch_add(1, Ordering::Relaxed) < 3 { let r = &rows[0]; println!("   WRONG {sql} {cache:?} {:?} {}", r.columns().iter().map(|c| (c.name().to_owned(), c.type_().clone())).collect::<Vec<_>>(), r.try_get::<_, AnyV>(0).map_or_else(|e| e.to_string(), |v| v.0)); }
                        }
                    }
                    Err(e) => { *err.lock().unwrap().entry(short(e)).or_default() += 1; }
                }
            }
        }));
    }
    let start = std::time::Instant::now(); let mut changes = 0;
    while start.elapsed().as_secs() < secs {
        for c in ["ALTER TABLE q36_x ALTER v TYPE bigint; ALTER TABLE q36_log ALTER v TYPE bigint", "ALTER TABLE q36_x ALTER a TYPE text", "ALTER TABLE q36_x ADD w int4 NOT NULL DEFAULT 13", "ALTER TABLE q36_x ALTER v TYPE float8; ALTER TABLE q36_log ALTER v TYPE float8", "CREATE EXTENSION IF NOT EXISTS citext; ALTER TABLE q36_x ALTER a TYPE citext", "ALTER TABLE q36_x DROP w", "ALTER TABLE q36_x ALTER a TYPE int4 USING a::text::int4"] {
            simple_rows(&d, c).await; changes += 1;
            if changes % 2 == 0 { reconnect().await; } else { tokio::time::sleep(std::time::Duration::from_millis(60)).await; }
        }
    }
    stop.store(true, Ordering::Relaxed);
    for t in tasks { t.await.unwrap(); }
    let n = simple_rows(&d, "SELECT count(*) FROM q36_log").await;
    println!("stress chop {chop} | {changes} changes | right {} | WRONG {} | errors {:?} | inserts answered {} rows {}", ok.load(Ordering::Relaxed), wrong.load(Ordering::Relaxed), err.lock().unwrap(), inserted.load(Ordering::Relaxed), n[0].get(0).unwrap());
    let after = raw(&db, "SELECT v::int4 FROM q36_x WHERE id = 1", Cache::Statement).await;
    let left = simple_rows(&d, "SELECT count(*) FROM pg_stat_activity WHERE datname = 'postgres' AND state LIKE 'idle in tr%'").await;
    println!("   after the stress {after}, sessions left in a transaction {}, {:?}", left[0].get(0).unwrap(), db.pool_stats());
    db.close().await;
}

#[tokio::test]
async fn h_params() {
    use morm::convert::Free;
    let _s = SERIAL.lock().await; let d = direct().await;
    for (pooled, what) in [(true, "pooled"), (false, "direct")] {
        for (to, using) in [("bigint", "v::bigint"), ("numeric", "v::numeric"), ("text", "v::text"), ("timestamptz", "to_timestamp(v)")] {
            simple_rows(&d, "DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, v float8); INSERT INTO q36_r VALUES (1, 7)").await;
            let db = pool(var(if pooled { "P36_POOL" } else { "P36_DIRECT" }), pooled, true, 1).await;
            let (ins, sel) = ("INSERT INTO q36_r(id, v) VALUES (($1::int8), ($2::float8)) RETURNING v::text", "SELECT id::text FROM q36_r WHERE v = ($1::float8) ORDER BY id");
            let mut out = vec![];
            for k in 0..6_i64 {
                if k == 3 { simple_rows(&d, &format!("ALTER TABLE q36_r ALTER v TYPE {to} USING {using}")).await; if pooled { reconnect().await; } }
                let a = query(&db, ins, &(Free(&(k + 10)), Free(&9.0_f64)), Cache::Statement).await.map_or_else(|e| format!("{e:?}").split("message: ").nth(1).unwrap_or("?")[..60].to_owned(), |r| r[0].get::<_, String>(0));
                let b = query(&db, sel, &(Free(&9.0_f64),), Cache::Statement).await.map_or_else(|e| format!("{e:?}").split("message: ").nth(1).unwrap_or("?")[..60].to_owned(), |r| r.len().to_string());
                out.push(format!("insert {a} / found {b}"));
            }
            println!("param {what} | float8 -> {to} | {}", show(out));
            db.close().await;
        }
    }
}

/// An error among a changed result's rows, and a never-met type over the cap.
#[tokio::test]
async fn i_errors() {
    let _s = SERIAL.lock().await; let d = direct().await;
    simple_rows(&d, "CREATE EXTENSION IF NOT EXISTS citext").await;
    for (to, using) in [("bigint", "v::bigint"), ("citext", "v::text::citext")] {
        for (name, sql) in [("read", "SELECT v, 10 / (id - 3000) AS x FROM q36_r ORDER BY id"), ("write", "INSERT INTO q36_r SELECT id + 100000, v, 1 FROM q36_r RETURNING v, 10 / (id - 103000)")] {
            simple_rows(&d, "DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, v float8, k int4 DEFAULT 1); INSERT INTO q36_r SELECT g, 7 FROM generate_series(1, 2999) g").await;
            let db = pool(var("P36_POOL"), true, true, 1).await;
            let b = raw(&db, sql, Cache::Statement).await;
            simple_rows(&d, &format!("DELETE FROM q36_r WHERE id > 3000; INSERT INTO q36_r VALUES (3000, 7); ALTER TABLE q36_r ALTER v TYPE {to} USING {using}")).await; reconnect().await;
            let mut a = vec![]; for _ in 0..2 { a.push(raw(&db, sql, Cache::Statement).await); }
            let n = simple_rows(&d, "SELECT count(*) FROM q36_r").await;
            println!("error among rows {name} -> {to} | before {b} | after {} | rows {} | next {}", show(a), n[0].get(0).unwrap(), raw(&db, "SELECT v FROM q36_r WHERE id = 1", Cache::Statement).await);
            db.close().await;
        }
    }
    simple_rows(&d, "DROP TABLE IF EXISTS q36_r; CREATE TABLE q36_r(id int8 primary key, v text); INSERT INTO q36_r SELECT g, 'x' FROM generate_series(1, 2000) g").await;
    let db = pool(var("P36_POOL"), true, true, 1).await;
    let sql = "INSERT INTO q36_r SELECT id + 100000 * (SELECT 1 + max(id) / 100000 FROM q36_r), v FROM q36_r WHERE id <= 2000 RETURNING v";
    let b = raw(&db, sql, Cache::Statement).await;
    simple_rows(&d, "ALTER TABLE q36_r ALTER v TYPE citext").await; reconnect().await;
    let mut a = vec![]; for _ in 0..3 { a.push(raw(&db, sql, Cache::Statement).await); }
    let n = simple_rows(&d, "SELECT count(*) FROM q36_r").await;
    println!("cap {:?} citext write | before {b} | after {} | rows {}", std::env::var("P36_CAP").ok(), show(a), n[0].get(0).unwrap());
    db.close().await;
}
