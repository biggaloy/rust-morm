//! Review 2 probe for step 15 (never committed). Run with --test-threads=1.

use morm::{Conn, Db, Error, Model, PgEnum, model};
use morm_tests::scene::{Scene, scene};
use morm_tests::session;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

struct Count;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicI64 = AtomicI64::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_add(l.size() as i64, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as i64, Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_add(n as i64 - l.size() as i64, Ordering::Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static A: Count = Count;

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "pr_state")]
pub enum PrState {
    #[default]
    New,
    Paid,
}

#[morm::columns]
pub struct PrAddr {
    pub city: String,
}

#[model(table = "pr")]
#[view(pub PrOut, fields = "id, n, label")]
pub struct Pr {
    #[col(pk)]
    pub id: i64,
    pub vendor: i64,
    pub n: i32,
    pub note: Option<String>,
    pub state: PrState,
    #[col(name = "full_name")]
    pub label: String,
    #[col(flatten)]
    pub ship: PrAddr,
}

const TABLES: &str = "
    CREATE TYPE pr_state AS ENUM ('new', 'paid');
    CREATE TABLE pr (id int8 PRIMARY KEY, vendor int8 NOT NULL, n int4 NOT NULL, note text,
                     state pr_state NOT NULL, full_name text NOT NULL, ship_city text NOT NULL);
    INSERT INTO pr SELECT g, g % 1000, (g * 7919) % 100000, CASE WHEN g % 3 = 0 THEN NULL ELSE 'x' || g END,
        CASE WHEN g % 2 = 0 THEN 'new' ELSE 'paid' END::pr_state, 'L' || (g * 31 % 997), 'C' || (g % 13)
        FROM generate_series(1, 200000) g;
    CREATE INDEX pr_vendor ON pr (vendor);
    CREATE INDEX pr_n ON pr (n);
    ANALYZE pr;
";

async fn setup(name: &str, pool: &str) -> (Scene, Db) {
    let s = scene(&format!("p2_{name}"), None).await;
    s.sql(TABLES).await;
    let db = s.db(pool).await;
    (s, db)
}

const F: __PrColumns = Pr::F;

// S15-2: every limit agrees with fetch, with order and filters.
#[tokio::test]
async fn p1_limits_agree() {
    let (_s, db) = setup("agree", "").await;
    for n in [0_i64, 1, 2, 3, 150, 199, 200, 201, 1000, i64::MAX] {
        for custom in [false, true] {
            macro_rules! check {
                ($mk:expr, $label:expr) => {{
                    let mk = || {
                        let f = $mk;
                        if custom { f.custom_plan() } else { f }
                    };
                    let rows = mk().limit(n).fetch().await.unwrap();
                    let cnt = mk().limit(n).count().await.unwrap();
                    let ex = mk().limit(n).exists().await.unwrap();
                    let opt = mk().limit(n).fetch_opt().await.unwrap();
                    let one = mk().limit(n).fetch_one().await;
                    assert_eq!(cnt as usize, rows.len(), "{} n={n} custom={custom}", $label);
                    assert_eq!(ex, !rows.is_empty(), "{} n={n}", $label);
                    assert_eq!(opt.is_some(), !rows.is_empty(), "{} n={n}", $label);
                    assert_eq!(one.is_ok(), !rows.is_empty(), "{} n={n}", $label);
                    if let Some(o) = opt {
                        assert!(format!("{:?}", o) == format!("{:?}", rows[0]), "{} first n={n}", $label);
                    }
                }};
            }
            check!(db.select::<Pr>().filter().by(F.vendor, &5).order(), "by+order");
            check!(
                db.select::<Pr>().filter().qc(F.n, ">", &50_000).by(F.vendor, &7)
                    .order_by_allowed("-n", (F.n, F.id)),
                "qc+q+by+allowed"
            );
            check!(
                db.select::<Pr>().filter_cols((F.id, F.n)).q("n % 2 = 0", &[]).by(F.vendor, &9)
                    .order_by_allowed("ship.city", (F.ship.city, F.id)),
                "cols+q"
            );
            check!(db.select::<Pr>().filter().by(F.vendor, &5000), "empty");
            let rows = db.get_all_by(F.vendor, &11).limit(n).fetch().await.unwrap();
            assert_eq!(db.get_all_by(F.vendor, &11).limit(n).count().await.unwrap() as usize, rows.len());
            assert_eq!(db.get_all_by(F.vendor, &11).limit(n).exists().await.unwrap(), !rows.is_empty());
        }
    }
    // fetch_val under a limit
    let v = db.select::<Pr>().filter_cols((F.n,)).by(F.id, &10).limit(0).fetch_val().await;
    println!("fetch_val limit(0): {v:?}");
    let v = db.select::<Pr>().filter_cols((F.n,)).by(F.id, &10).limit(5).fetch_val().await;
    println!("fetch_val limit(5): {v:?}");
    // get_q exists/count
    let c = db.get_q::<Pr>().by(F.vendor, &5).count().await.unwrap();
    println!("get_q count {c}");
    // limit with unlimited count compare
    assert_eq!(db.select::<Pr>().filter().by(F.vendor, &5).count().await.unwrap(), 200);
    println!("p1 ok");
}

async fn explain(c: &tokio_postgres::Client, text: &str) -> String {
    let mut out = Vec::new();
    for m in c.simple_query(&format!("EXPLAIN (GENERIC_PLAN, COSTS OFF) {text}")).await.unwrap() {
        if let tokio_postgres::SimpleQueryMessage::Row(r) = m { out.push(r.get(0).unwrap().to_owned()); }
    }
    out.join("\n")
}

// S15-2: plans of the limited count/exists texts, generic and custom.
#[tokio::test]
async fn p2_plans() {
    let (s, db) = setup("plans", "max = 1\n").await;
    let raw = s.client().await;
    for _ in 0..2 {
    let _ = db.select::<Pr>().filter().tag("pp.c").by(F.vendor, &5).limit(10).count().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.cu").by(F.vendor, &5).count().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.e").by(F.vendor, &5).limit(10).exists().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.eu").by(F.vendor, &5).exists().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.r").qc(F.n, "<", &100).order_by_allowed("n", (F.n,)).limit(10).count().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.ru").qc(F.n, "<", &100).count().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.f").qc(F.n, "<", &100).limit(10).fetch_one().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.all").limit(10).count().await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pp.allu").count().await.unwrap();
    }
    let texts = session::rows(&db, "SELECT statement FROM pg_prepared_statements WHERE statement LIKE '%pp.%' ORDER BY 1")
        .await
        .unwrap();
    for r in &texts {
        let t = session::text(r, 0);
        println!("=== {t}");
        println!("{}", explain(&raw, &t).await);
    }
    // timing: limited count over the whole table vs unlimited, custom
    for (lbl, sql) in [
        ("count lim 10", "EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF) SELECT count(*) FROM (SELECT 1 FROM pr LIMIT 10) t"),
        ("count by vendor lim 10 generic", "SELECT 1"),
    ] {
        let rows = session::rows(&db, sql).await.unwrap();
        println!("--- {lbl}\n{}", rows.iter().map(|r| session::text(r, 0)).collect::<Vec<_>>().join("\n"));
    }
}

async fn per_call<Fut: std::future::Future>(runs: u32, mut f: impl FnMut() -> Fut) -> f64 {
    for _ in 0..5 {
        f().await;
    }
    let a = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..runs {
        f().await;
    }
    (ALLOCS.load(Ordering::Relaxed) - a) as f64 / runs as f64
}

// S15-4: allocations per call beside raw tokio-postgres, below and past the cap.
#[tokio::test]
async fn p3_allocations() {
    let (s, db) = setup("alloc", "max = 1\n").await;
    let raw = s.client().await;
    // texts morm sends
    let _ = db.get::<Pr>(5_i64).await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pa.c").by(F.vendor, &5).limit(10).count().await.unwrap();
    let long = || {
        db.select::<Pr>().filter().tag("pa.long")
            .by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5)
            .by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5)
            .by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5).by(F.vendor, &5)
            .by(F.vendor, &5).by(F.vendor, &5).limit(10).count()
    };
    let _ = long().await.unwrap();
    let _ = long().await.unwrap();
    let _ = db.get::<Pr>(5_i64).await.unwrap();
    let _ = db.select::<Pr>().filter().tag("pa.c").by(F.vendor, &5).limit(10).count().await.unwrap();
    let st = session::rows(&db, "SELECT statement FROM pg_prepared_statements").await.unwrap();
    let st: Vec<String> = st.iter().map(|r| session::text(r, 0)).collect();
    let find = |needle: &str| st.iter().find(|t| t.contains(needle)).unwrap().clone();
    let get_text = st.iter().find(|t| t.contains("\"id\" = ") || t.contains("WHERE \"id\"")).cloned().unwrap_or_default();
    println!("get text: {get_text}");
    let c_text = find("pa.c");
    let long_text = find("pa.long");
    let gs = raw.prepare(&get_text).await.unwrap();
    let cs = raw.prepare(&c_text).await.unwrap();
    let ls = raw.prepare(&long_text).await.unwrap();
    let five = 5_i64;
    let ten = 10_i64;
    let longp: Vec<&(dyn tokio_postgres::types::ToSql + Sync)> =
        (0..14).map(|_| &five as &(dyn tokio_postgres::types::ToSql + Sync)).chain(std::iter::once(&ten as _)).collect();
    let n = 300;
    let r_get = per_call(n, || async { let r = raw.query_opt(&gs, &[&five]).await.unwrap().unwrap(); let _: (Option<String>, String, String) = (r.get(3), r.get(5), r.get(6)); }).await;
    let m_get = per_call(n, || async { db.get::<Pr>(5_i64).await.unwrap(); }).await;
    let r_c = per_call(n, || async { raw.query_one(&cs, &[&five, &ten]).await.unwrap(); }).await;
    let m_c = per_call(n, || async { db.select::<Pr>().filter().tag("pa.c").by(F.vendor, &5).limit(10).count().await.unwrap(); }).await;
    let r_l = per_call(n, || async { raw.query_one(&ls, &longp).await.unwrap(); }).await;
    let m_l = per_call(n, || async { long().await.unwrap(); }).await;
    println!("below cap: get raw {r_get:.2} morm {m_get:.2}; count raw {r_c:.2} morm {m_c:.2}; long(15 params) raw {r_l:.2} morm {m_l:.2}");
    let built0 = morm::__private::counters().3;
    // past the cap: 20,000 shapes seen once, hot calls between
    let prefixes: Vec<&'static str> = (0..40_000).map(|i| &*Box::leak(format!("cold{i}").into_boxed_str())).collect();
    let live0 = LIVE.load(Ordering::Relaxed);
    let t = std::time::Instant::now();
    let mut lives = Vec::new();
    for (i, p) in prefixes.iter().enumerate() {
        let _ = Pr::F.alias(p).table();
        if i % 500 == 0 {
            db.get::<Pr>(5_i64).await.unwrap();
            db.select::<Pr>().filter().tag("pa.c").by(F.vendor, &5).limit(10).count().await.unwrap();
            long().await.unwrap();
        }
        if (i + 1) % 5000 == 0 {
            lives.push((i + 1, LIVE.load(Ordering::Relaxed) - live0));
        }
    }
    let el = t.elapsed();
    println!("40,000 cold shapes in {el:?} ({:.0} ns each); live bytes after each 5000: {lives:?}", el.as_nanos() as f64 / 40_000.0);
    let built1 = morm::__private::counters().3;
    println!("texts built during cold run: {} (cold shapes 40,000)", built1 - built0);
    let m_get2 = per_call(n, || async { db.get::<Pr>(5_i64).await.unwrap(); }).await;
    let m_c2 = per_call(n, || async { db.select::<Pr>().filter().tag("pa.c").by(F.vendor, &5).limit(10).count().await.unwrap(); }).await;
    let m_l2 = per_call(n, || async { long().await.unwrap(); }).await;
    let built2 = morm::__private::counters().3;
    println!("past cap: get morm {m_get2:.2}; count morm {m_c2:.2}; long morm {m_l2:.2}; texts built in the hot runs: {}", built2 - built1);
}

// S15-5: by-name reader.
fn read_named<M: Model>(rows: &[morm::Row]) -> morm::Result<Vec<M>> {
    use morm::__private::{ModelReadNamed, Reader};
    let choice = <ModelReadNamed<M> as Reader>::choose(rows[0].columns());
    let mut reader = <ModelReadNamed<M> as Reader>::new();
    assert!(reader.chosen(&choice));
    rows.iter().map(|row| reader.read(row)).collect()
}

fn key(p: &Pr) -> (i64, i64, i32, Option<String>, PrState, String, String) {
    (p.id, p.vendor, p.n, p.note.clone(), p.state, p.label.clone(), p.ship.city.clone())
}

#[tokio::test]
async fn p4_by_name() {
    let (s, db) = setup("named", "").await;
    println!("p4: first select");
    let want: Vec<_> = tokio::time::timeout(std::time::Duration::from_secs(15), db.select::<Pr>().filter().by(F.vendor, &3).order_by_allowed("id", (F.id,)).all().fetch()).await.expect("first select hung").unwrap();
    println!("p4: first select done");
    let want: Vec<_> = want.iter().map(key).collect();
    let q = |sel: &str| format!("SELECT {sel} FROM pr WHERE vendor = 3 ORDER BY id");
    let try_ = |label: &str, rows: &[morm::Row]| {
        let named = read_named::<Pr>(rows).map(|v| v.iter().map(key).collect::<Vec<_>>());
        let plain = Pr::from_row_named(&rows[0]).map(|p| key(&p));
        let dec = Pr::__decoders_named(rows[0].columns()).is_some();
        match &named {
            Ok(v) => println!("{label}: named ok, equal={}, choice={dec}, from_row_named ok={}", *v == want, plain.is_ok()),
            Err(e) => println!("{label}: named err {e:?}; choice={dec}; from_row_named: {:?}", plain.err()),
        }
    };
    let star = tokio::time::timeout(std::time::Duration::from_secs(15), session::rows(&db, &q("*"))).await.expect("SELECT * hung").unwrap();
    try_("star (enum as enum)", &star);
    try_("star state::text first", &session::rows(&db, &q("state::text AS state, *")).await.unwrap());
    try_("reordered with text enum", &session::rows(&db, &q("ship_city, full_name, 1 AS z, state::text AS state, note, n, vendor, id, 'e' AS extra")).await.unwrap());
    try_("missing ship_city", &session::rows(&db, &q("id, vendor, n, note, state::text AS state, full_name")).await.unwrap());
    // swapped same-type columns by alias
    try_("swapped id/vendor names", &session::rows(&db, &q("vendor AS id, id AS vendor, n, note, state::text AS state, full_name, ship_city")).await.unwrap());
    s.sql("ALTER TABLE pr ALTER n TYPE int8").await;
    try_("n widened, reordered", &session::rows(&db, &q("ship_city, full_name, state::text AS state, note, n, vendor, id, 2 AS extra")).await.unwrap());
    s.sql("ALTER TABLE pr ALTER vendor TYPE int4").await;
    try_("vendor narrowed to int4", &session::rows(&db, &q("ship_city, full_name, state::text AS state, note, n, vendor, id")).await.unwrap());
    s.sql("ALTER TABLE pr ALTER full_name TYPE varchar(50)").await;
    try_("full_name varchar", &session::rows(&db, &q("ship_city, full_name, state::text AS state, note, n, vendor, id")).await.unwrap());
    // view
    let rows = session::rows(&db, &q("full_name, 1 AS q, n, id")).await.unwrap();
    let v = read_named::<PrOut>(&rows);
    println!("view by name after widen: {:?}", v.map(|v| v.len()));
    let d = PrOut::__decoders_named(rows[0].columns());
    println!("view choice: {}", d.is_some());
    // filter reads still work after the changes
    println!("filter after changes: {:?}", db.select::<Pr>().filter().by(F.vendor, &3).count().await);
    println!("filter_cols after changes: {:?}", db.select::<Pr>().filter_cols((F.n, F.vendor)).by(F.id, &3).fetch_one().await);
}

// S15-6: field names, flattened paths, column names refused.
#[tokio::test]
async fn p5_sort_names() {
    let (_s, db) = setup("sort", "").await;
    let r = |inp: &'static str| db.select::<Pr>().filter_cols((F.id,)).by(F.vendor, &4).order_by_allowed(inp, (F.label, F.ship.city, F.id)).limit(3).fetch();
    for inp in ["label", "-label", "ship.city", "-ship.city", "id", "full_name", "ship_city", "city", "ship", "Label", "-", ""] {
        match r(inp).await {
            Ok(v) => println!("{inp:>12}: ok {v:?}"),
            Err(e) => println!("{inp:>12}: {e:?}"),
        }
    }
    // get_all_by variant
    let x = db.get_all_by(F.vendor, &4).order_by_allowed("-ship.city", (F.ship.city,)).limit(2).fetch().await;
    println!("get_all_by sort flattened: {:?}", x.map(|v| v.iter().map(|p| p.ship.city.clone()).collect::<Vec<_>>()));
    let e = db.select::<Pr>().filter().by(F.note, &None::<String>).count().await;
    println!("none: {e:?}");
    if let Err(e) = e { println!("display: {e}"); }
    let e = db.get_q::<Pr>().by(F.note, &Some(None::<String>).flatten()).one().await;
    println!("none get_q: {:?}", e.err());
    let _ = Error::InvalidOrder;
}

// The hang on 17: an uncast enum in an unnamed run.
#[tokio::test]
async fn p7_uncast_enum() {
    for round in 0..3 {
        let (s, db) = setup(&format!("hang{round}"), "").await;
        let raw = s.client().await;
        let t = std::time::Duration::from_secs(10);
        let r = tokio::time::timeout(t, raw.query("SELECT * FROM pr WHERE id = 1", &[])).await;
        println!("round {round} raw query: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
        let r = tokio::time::timeout(t, raw.query_typed("SELECT * FROM pr WHERE id = 2", &[])).await;
        println!("round {round} raw query_typed: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
        let r = tokio::time::timeout(t, session::rows(&db, "SELECT * FROM pr WHERE id = 3")).await;
        println!("round {round} morm unnamed: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
        let r = tokio::time::timeout(t, session::rows(&db, "SELECT * FROM pr WHERE id = 4")).await;
        println!("round {round} morm unnamed again: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
    }
}

// The hang, by result size: a fresh client each time, so the type isn't cached.
#[tokio::test]
async fn p8_hang_by_size() {
    let (s, db) = setup("hangsize", "max = 1\n").await;
    let t = std::time::Duration::from_secs(10);
    for n in [1, 10, 50, 100, 200, 1000, 20000] {
        let sql = format!("SELECT * FROM pr ORDER BY id LIMIT {n}");
        let raw = s.client().await;
        let r = tokio::time::timeout(t, raw.query_typed(&sql, &[])).await;
        println!("n={n} raw query_typed fresh client: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
        let raw = s.client().await;
        let r = tokio::time::timeout(t, raw.query(&sql, &[])).await;
        println!("n={n} raw query (prepared) fresh client: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
    }
    // morm's unnamed run, on a fresh pool each time
    for n in [1, 200, 20000] {
        let db2 = s.db("max = 1\n").await;
        let sql = format!("SELECT * FROM pr ORDER BY id LIMIT {n}");
        let r = tokio::time::timeout(t, session::rows(&db2, &sql)).await;
        println!("n={n} morm unnamed fresh pool: {:?}", r.map(|r| r.map(|v| v.len()).map_err(|e| e.to_string())));
    }
    drop(db);
}

// S15-13: other forms of a limited count and exists, after the plan cache settles.
#[tokio::test]
async fn p9_other_forms() {
    let (s, _db) = setup("forms", "").await;
    let c = s.client().await;
    let forms = [
        ("sub", "SELECT count(*) FROM (SELECT 1 FROM pr WHERE n < ($1::int4) LIMIT ($2::int8)) t", "100, 1000"),
        ("least", "SELECT least(count(*), ($2::int8)) FROM pr WHERE n < ($1::int4)", "100, 1000"),
        ("ex_sub", "SELECT EXISTS (SELECT 1 FROM pr WHERE n < ($1::int4) LIMIT ($2::int8))", "100, 1000"),
        ("ex_and", "SELECT ($2::int8) > 0 AND EXISTS (SELECT 1 FROM pr WHERE n < ($1::int4))", "100, 1000"),
        ("ex_and0", "SELECT ($2::int8) > 0 AND EXISTS (SELECT 1 FROM pr WHERE n < ($1::int4))", "100, 0"),
        ("ex_rare_sub", "SELECT EXISTS (SELECT 1 FROM pr WHERE n < ($1::int4) LIMIT ($2::int8))", "-5, 1000"),
        ("ex_rare_and", "SELECT ($2::int8) > 0 AND EXISTS (SELECT 1 FROM pr WHERE n < ($1::int4))", "-5, 1000"),
        ("v_sub", "SELECT count(*) FROM (SELECT 1 FROM pr WHERE vendor = ($1::int8) LIMIT ($2::int8)) t", "5, 1000"),
        ("v_least", "SELECT least(count(*), ($2::int8)) FROM pr WHERE vendor = ($1::int8)", "5, 1000"),
    ];
    for (name, text, args) in forms {
        c.simple_query(&format!("PREPARE {name} AS {text}")).await.unwrap();
        for _ in 0..10 {
            c.simple_query(&format!("EXECUTE {name}({args})")).await.unwrap();
        }
        let mut out = Vec::new();
        for m in c.simple_query(&format!("EXPLAIN (ANALYZE, BUFFERS, COSTS OFF, TIMING OFF, SUMMARY OFF) EXECUTE {name}({args})")).await.unwrap() {
            if let tokio_postgres::SimpleQueryMessage::Row(r) = m { out.push(r.get(0).unwrap().to_owned()); }
        }
        let mut res = String::new();
        for m in c.simple_query(&format!("EXECUTE {name}({args})")).await.unwrap() {
            if let tokio_postgres::SimpleQueryMessage::Row(r) = m { res = r.get(0).unwrap_or("NULL").to_owned(); }
        }
        let gc = c.simple_query(&format!("SELECT generic_plans || '/' || custom_plans FROM pg_prepared_statements WHERE name = '{name}'")).await.unwrap();
        let gc = gc.iter().find_map(|m| if let tokio_postgres::SimpleQueryMessage::Row(r) = m { Some(r.get(0).unwrap().to_owned()) } else { None }).unwrap();
        println!("=== {name} ({args}) = {res}, generic/custom {gc}\n{}", out.join("\n"));
    }
}

// S15-2: which plan the server settles on after repeats, and its cost.
#[tokio::test]
async fn p6_settled_plans() {
    let (_s, db) = setup("settle", "max = 1\n").await;
    for _ in 0..12 {
        db.select::<Pr>().filter().tag("ps.cnt").qc(F.n, "<", &100).limit(1000).count().await.unwrap();
        db.select::<Pr>().filter().tag("ps.cntu").qc(F.n, "<", &100).count().await.unwrap();
        db.select::<Pr>().filter().tag("ps.ex").qc(F.n, "<", &100).limit(1000).exists().await.unwrap();
        db.select::<Pr>().filter().tag("ps.fetch").qc(F.n, "<", &100).limit(1000).fetch().await.unwrap();
        db.select::<Pr>().filter().tag("ps.vc").by(F.vendor, &5).limit(1000).count().await.unwrap();
        db.select::<Pr>().filter().tag("ps.vcu").by(F.vendor, &5).count().await.unwrap();
    }
    let rows = session::rows(&db, "SELECT name, generic_plans, custom_plans, statement FROM pg_prepared_statements WHERE statement LIKE '%ps.%' ORDER BY statement").await.unwrap();
    for r in &rows {
        let (name, g, c, t) = (session::text(r, 0), session::text(r, 1), session::text(r, 2), session::text(r, 3));
        println!("=== {t}\n  generic={g} custom={c}");
        let args = if t.contains("vendor") { if t.contains("$2") { "(5, 1000)" } else { "(5)" } } else if t.contains("$2") { "(100, 1000)" } else { "(100)" };
        let ex = session::rows(&db, &format!("EXPLAIN (ANALYZE, BUFFERS, COSTS OFF, TIMING OFF, SUMMARY OFF) EXECUTE \"{name}\" {args}")).await.unwrap();
        for e in &ex { println!("  {}", session::text(e, 0)); }
    }
}
