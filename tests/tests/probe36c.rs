//! S15-36: what a described run costs.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use morm::{Cache, Conn, Db, model};
use morm_tests::connect_to;
use morm_tests::session::query;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); BYTES.fetch_add(l.size() as u64, Ordering::Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); unsafe { System.realloc(p, l, n) } }
}
#[global_allocator]
static A: Counting = Counting;

#[model(table = "w36")]
pub struct Wide { #[col(pk)] pub id: i64, pub c1: i64, pub c2: i32, pub c3: String, pub c4: String, pub c5: bool, pub c6: i64, pub c7: i32, pub c8: String, pub c9: f64 }

async fn pool(port: &str, describe: bool) -> Db {
    let text = format!("[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"postgres\"\nname = \"postgres\"\nsslmode = \"disable\"\npooler = \"transaction\"\n[pool]\nmin = 1\nmax = 1\n");
    let dir = std::env::temp_dir().join(format!("p36c-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    unsafe { std::env::set_var("MORM_CONFIG", &path); if describe { std::env::remove_var("MORM_NO_DESCRIBE") } else { std::env::set_var("MORM_NO_DESCRIBE", "1") } };
    Db::connect().await.unwrap()
}
/// Counts the bytes each way.
async fn counting(port: &str) -> (String, Arc<[AtomicU64; 2]>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let p = l.local_addr().unwrap().port().to_string();
    let n: Arc<[AtomicU64; 2]> = Arc::default(); let m = n.clone(); let to = format!("127.0.0.1:{port}");
    tokio::spawn(async move { while let Ok((c, _)) = l.accept().await {
        let s = tokio::net::TcpStream::connect(&to).await.unwrap(); let _ = (c.set_nodelay(true), s.set_nodelay(true));
        let (mut cr, mut cw) = c.into_split(); let (mut sr, mut sw) = s.into_split(); let (a, b) = (m.clone(), m.clone());
        tokio::spawn(async move { let mut buf = vec![0; 65536]; while let Ok(k @ 1..) = cr.read(&mut buf).await { a[0].fetch_add(k as u64, Ordering::Relaxed); if sw.write_all(&buf[..k]).await.is_err() { break } } });
        tokio::spawn(async move { let mut buf = vec![0; 65536]; while let Ok(k @ 1..) = sr.read(&mut buf).await { b[1].fetch_add(k as u64, Ordering::Relaxed); if cw.write_all(&buf[..k]).await.is_err() { break } } });
    } });
    (p, n)
}
fn med(mut v: Vec<Duration>) -> f64 { v.sort(); v[v.len() / 2].as_nanos() as f64 / 1000.0 }

#[tokio::test]
async fn cost() {
    let direct = format!("host=127.0.0.1 port={} user=postgres dbname=postgres", std::env::var("P36_DIRECT").unwrap());
    let port = std::env::var("P36_POOL").unwrap();
    let d = connect_to(&direct).await;
    d.batch_execute("DROP TABLE IF EXISTS w36; CREATE TABLE w36(id int8 primary key, c1 int8 NOT NULL, c2 int4 NOT NULL, c3 text NOT NULL, c4 text NOT NULL, c5 bool NOT NULL, c6 int8 NOT NULL, c7 int4 NOT NULL, c8 text NOT NULL, c9 float8 NOT NULL); INSERT INTO w36 SELECT g, g, 1, 'hello world', 'some text', true, g, 2, 'more', 1.5 FROM generate_series(1,200000) g; VACUUM ANALYZE w36").await.unwrap();
    let text = "SELECT \"id\", \"c1\", \"c2\", \"c3\", \"c4\", \"c5\", \"c6\", \"c7\", \"c8\", \"c9\" FROM \"w36\"";
    let (on, off) = (pool(&port, true).await, pool(&port, false).await);
    let plain = connect_to(&format!("host=127.0.0.1 port={port} user=postgres dbname=postgres")).await;
    let (p1, n1) = counting(&port).await; let (p0, n0) = counting(&port).await;
    let (con, coff) = (pool(&p1, true).await, pool(&p0, false).await);
    for (what, lim, rounds) in [("1 row, 10 columns", 1_i64, 20_000), ("50 rows, 10 columns", 50, 6_000), ("200,000 rows, 10 columns", 200_000, 30)] {
        let sql = format!("{text} WHERE \"id\" <= ($1::int8)");
        let st = plain.prepare_typed(&sql, &[tokio_postgres::types::Type::INT8]).await.unwrap();
        for db in [&on, &off, &con, &coff] { for _ in 0..5 { query(db, &sql, &(&lim,), Cache::Statement).await.unwrap(); } }
        let (mut a, mut b, mut c) = (vec![], vec![], vec![]);
        for i in 0..rounds {
            for k in 0..3 { let t = Instant::now(); match (i + k) % 3 {
                0 => { let r = query(&on, &sql, &(&lim,), Cache::Statement).await.unwrap(); a.push(t.elapsed()); assert_eq!(r.len() as i64, lim); }
                1 => { let r = query(&off, &sql, &(&lim,), Cache::Statement).await.unwrap(); b.push(t.elapsed()); assert_eq!(r.len() as i64, lim); }
                _ => { let r = plain.query(&st, &[&lim]).await.unwrap(); c.push(t.elapsed()); assert_eq!(r.len() as i64, lim); }
            } }
        }
        let n = rounds.min(1000) as u64;
        let mut per = vec![];
        for (db, cnt) in [(&con, &n1), (&coff, &n0)] {
            let s = (ALLOCS.load(Ordering::Relaxed), BYTES.load(Ordering::Relaxed), cnt[0].load(Ordering::Relaxed), cnt[1].load(Ordering::Relaxed));
            for _ in 0..n { query(db, &sql, &(&lim,), Cache::Statement).await.unwrap(); }
            per.push(((ALLOCS.load(Ordering::Relaxed) - s.0) as f64 / n as f64, (BYTES.load(Ordering::Relaxed) - s.1) as f64 / n as f64, (cnt[0].load(Ordering::Relaxed) - s.2) as f64 / n as f64, (cnt[1].load(Ordering::Relaxed) - s.3) as f64 / n as f64));
        }
        let tail = |v: &Vec<Duration>| { let mut v = v.clone(); v.sort(); v[v.len() * 95 / 100].as_nanos() as f64 / 1000.0 };
        println!("{what}: median us described {:.1} not {:.1} plain driver {:.1} | p95 {:.1} {:.1} {:.1} | per read (allocs, alloc bytes, sent, received) described {:?} not {:?}", med(a.clone()), med(b.clone()), med(c.clone()), tail(&a), tail(&b), tail(&c), per[0], per[1]);
    }
    for db in [on, off, con, coff] { db.close().await; }
    let _ = <Wide as morm::Model>::SELECT;
}
