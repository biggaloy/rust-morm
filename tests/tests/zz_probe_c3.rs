//! Probe for step 15 check 3. Never committed.
#![allow(dead_code, unused)]
use std::time::{Duration, Instant};
use morm::{Conn, Db, Cache, model};
use morm_tests::scene::{scene, Scene};
use morm_tests::session;

#[model(table = "big")]
pub struct Big { #[col(pk)] pub id: i64, pub mood: morm_tests::binary::Mood }
#[model(table = "txt")]
pub struct Txt { #[col(pk)] pub id: i64, pub label: String }
#[model(table = "txt2")]
pub struct Txt2 { #[col(pk)] pub id: i64, pub label: String }
#[model(table = "priv")]
pub struct Priv { #[col(pk)] pub id: i64, pub mood: HidMood }

const BOUND: Duration = Duration::from_secs(8);
const N: i64 = 20000;

const SETUP: &str = "
 CREATE TYPE mood AS ENUM ('calm','glad','cross');
 CREATE TYPE e1 AS ENUM ('x','y'); CREATE TYPE e2 AS ENUM ('x','y'); CREATE TYPE e3 AS ENUM ('x','y');
 CREATE TYPE e4 AS ENUM ('x','y'); CREATE TYPE e5 AS ENUM ('x','y'); CREATE TYPE e6 AS ENUM ('x','y');
 CREATE TYPE e7 AS ENUM ('x','y'); CREATE TYPE e8 AS ENUM ('x','y'); CREATE TYPE e9 AS ENUM ('x','y');
 CREATE DOMAIN d2 AS e2; CREATE TYPE c4 AS (a int4, b e4); CREATE TYPE r5 AS RANGE (subtype = e5);
 CREATE TABLE big (id int8 PRIMARY KEY, mood mood NOT NULL);
 INSERT INTO big SELECT i,'glad' FROM generate_series(1,20000) i;
 CREATE TABLE txt (id int8 PRIMARY KEY, label text NOT NULL);
 INSERT INTO txt SELECT i,'x' FROM generate_series(1,20000) i;
 CREATE TABLE txt2 (id int8 PRIMARY KEY, label text NOT NULL);
 INSERT INTO txt2 SELECT i,'x' FROM generate_series(1,20000) i;
 CREATE TABLE t (id int8, a1 e1, a2 d2, a3 e3[], a4 c4, a5 r5, a6 e6, a7 e7, a8 e8, a9 e9, dd d2[]);
 INSERT INTO t SELECT i,'x','x',ARRAY['x'::e3],ROW(1,'x')::c4,r5('x','y'),'x','x','x','x',ARRAY['x']::d2[] FROM generate_series(1,20000) i;
 CREATE SCHEMA hid; CREATE TYPE hid.mood AS ENUM ('calm','glad');
 CREATE TABLE priv (id int8 PRIMARY KEY, mood hid.mood NOT NULL);
 INSERT INTO priv SELECT i,'glad' FROM generate_series(1,10) i;
 DROP ROLE IF EXISTS c3_low; CREATE ROLE c3_low LOGIN; GRANT SELECT ON priv, t TO c3_low;
";

async fn timed<T>(what: &str, f: impl Future<Output = morm::Result<T>>) -> bool {
    let t = Instant::now();
    match tokio::time::timeout(BOUND, f).await {
        Err(_) => { eprintln!("PROBE {what}: HUNG"); true }
        Ok(Ok(_)) => { eprintln!("PROBE {what}: ok {:?}", t.elapsed()); false }
        Ok(Err(e)) => { eprintln!("PROBE {what}: error {:.400}", format!("{e:?}")); false }
    }
}
async fn done(db: Db) { let _ = tokio::time::timeout(Duration::from_secs(3), db.close()).await; }

fn cfg(s: &Scene, conn: &str, pool: &str, user: Option<&str>) {
    let mut c = s.config(pool).replace("[database]\n", &format!("[database]\n{conn}"));
    if let Some(u) = user {
        let e = morm_tests::endpoints();
        c = c.replace(&format!("user = \"{}\"", e.user), &format!("user = \"{u}\""));
    }
    s.file(&c);
}
async fn open(s: &Scene, mode: &str) -> Db {
    match mode {
        "direct" => cfg(s, "", "max = 1\n", None),
        "pooled" => cfg(s, "pooler = \"transaction\"\n", "max = 1\n", None),
        "pinned" => cfg(s, "pooler = \"transaction\"\n", "max = 1\nstatement_cache = 0\nshape_cache = 0\n", None),
        "low" => cfg(s, "", "max = 1\n", Some("c3_low")),
        _ => unreachable!(),
    }
    Db::connect().await.unwrap()
}

#[tokio::test]
async fn types() {
    let s = scene("c3_types", None).await;
    s.sql(SETUP).await;
    for mode in ["direct", "pooled", "pinned"] {
        for (what, sql) in [
            ("enum", "SELECT a1 FROM t"), ("domain", "SELECT a2 FROM t"), ("enum[]", "SELECT a3 FROM t"),
            ("composite", "SELECT a4 FROM t"), ("range", "SELECT a5 FROM t"), ("domain[]", "SELECT dd FROM t"),
            ("whole row", "SELECT t FROM t"), ("nested comment", "/* a /* b */ c */ SELECT a6 FROM t"),
            ("FETCH/EXECUTE n/a; CTE", "WITH q AS (SELECT a7 FROM t) SELECT * FROM q"),
            ("undefined", "SELECT * FROM nosuch"),
        ] {
            let db = open(&s, mode).await;
            timed(&format!("{mode} {what}"), session::rows(&db, sql)).await;
            // the connection still works, nothing left
            if let Ok(Ok(r)) = tokio::time::timeout(BOUND, session::rows(&db, "SELECT name, statement FROM pg_prepared_statements")).await {
                for r in r { let st = session::text(&r,1); if !st.contains("pg_prepared_statements") { eprintln!("PROBE   {mode} {what} left: {} {:.60}", session::text(&r,0), st.replace('\n'," ")); } }
            }
            done(db).await;
        }
        let db = open(&s, mode).await;
        timed(&format!("{mode} model custom_plan"), db.select::<Big>().filter().custom_plan().order().all().fetch()).await;
        timed(&format!("{mode} model count"), db.select::<Big>().filter().count()).await;
        done(db).await;
    }
}

#[tokio::test]
async fn changed() {
    let s = scene("c3_changed", None).await;
    s.sql(SETUP).await;
    for mode in ["direct", "pooled", "pinned"] {
        // a text column becomes an enum under a running old binary
        let db = open(&s, mode).await;
        timed(&format!("{mode} Txt before"), db.select::<Txt>().filter().order().all().fetch()).await;
        timed(&format!("{mode} Txt before 2 (prepared)"), db.select::<Txt>().filter().order().all().fetch()).await;
        s.sql("ALTER TABLE txt ALTER label TYPE e8 USING label::e8").await;
        timed(&format!("{mode} Txt cached read after text->enum"), db.select::<Txt>().filter().order().all().fetch()).await;
        done(db).await;
        let db = open(&s, mode).await;
        timed(&format!("{mode} Txt custom_plan limit 100 after text->enum"), db.select::<Txt>().filter().custom_plan().order().limit(100).fetch()).await;
        done(db).await;
        let db = open(&s, mode).await;
        timed(&format!("{mode} Txt custom_plan all after text->enum"), db.select::<Txt>().filter().custom_plan().order().all().fetch()).await;
        done(db).await;
        let db = open(&s, mode).await;
        timed(&format!("{mode} Txt first use (new shape) after text->enum"), db.select::<Txt>().filter().order().all().fetch()).await;
        done(db).await;
        s.sql("ALTER TABLE txt ALTER label TYPE text USING label::text").await;
        if mode == "pinned" { continue; }
        // the type made again under the same name
        let db = open(&s, mode).await;
        timed(&format!("{mode} Big before"), db.select::<Big>().filter().custom_plan().order().all().fetch()).await;
        s.sql("ALTER TABLE big ALTER mood TYPE text; DROP TYPE mood; CREATE TYPE mood AS ENUM ('calm','glad','cross'); ALTER TABLE big ALTER mood TYPE mood USING mood::mood").await;
        timed(&format!("{mode} Big custom_plan, same conn, type made again"), db.select::<Big>().filter().custom_plan().order().all().fetch()).await;
        done(db).await;
        // raw: same text, type made again
        let db = open(&s, mode).await;
        timed(&format!("{mode} raw before"), session::rows(&db, "SELECT mood FROM big")).await;
        s.sql("ALTER TABLE big ALTER mood TYPE text; DROP TYPE mood; CREATE TYPE mood AS ENUM ('calm','glad','cross'); ALTER TABLE big ALTER mood TYPE mood USING mood::mood").await;
        timed(&format!("{mode} raw, same conn, type made again"), session::rows(&db, "SELECT mood FROM big")).await;
        done(db).await;
    }
}

#[tokio::test]
async fn errors() {
    let s = scene("c3_errors", None).await;
    s.sql(SETUP).await;
    // no USAGE on the type's schema
    let db = open(&s, "low").await;
    timed("low raw SELECT mood FROM priv", session::rows(&db, "SELECT mood FROM priv")).await;
    timed("low prepared read of Priv, 1st (unnamed)", db.select::<Priv>().filter().order().all().fetch()).await;
    timed("low Priv 2nd (prepared)", db.select::<Priv>().filter().order().all().fetch()).await;
    timed("low Priv get", db.get::<Priv>(1)).await;
    done(db).await;
    let c = { let e = morm_tests::endpoints(); morm_tests::connect_to(&format!("host={} port={} user=c3_low dbname={}", e.socket.0.display(), e.socket.1, s.name)).await };
    eprintln!("PROBE low plain driver query_typed: {:?}", c.query_typed("SELECT mood FROM priv", &[]).await.map(|r| r.len()).map_err(|e| e.to_string()));

    let db = open(&s, "direct").await;
    let held = db.hold().await.unwrap();
    for (w, q) in [("syntax", "SELECT 1 FROM"), ("undefined col", "SELECT nosuch FROM t")] {
        session::rows(&held, "BEGIN").await.unwrap();
        timed(&format!("in tx, {w}"), session::rows(&held, q)).await;
        let _ = session::rows(&held, "ROLLBACK").await;
        timed(&format!("outside, {w}"), session::rows(&held, q)).await;
    }
    eprintln!("PROBE plain driver: {:?}", s.client().await.query_typed("SELECT nosuch FROM t", &[]).await.map(|_| ()).map_err(|e| format!("{e:?}")));
    timed("DECLARE", session::rows(&held, "DECLARE c CURSOR WITH HOLD FOR SELECT a6 FROM t")).await;
    timed("FETCH 100", session::rows(&held, "FETCH 100 FROM c")).await;
    timed("PREPARE", session::rows(&held, "PREPARE p AS SELECT a7 FROM t")).await;
    let _ = tokio::time::timeout(Duration::from_secs(3), held.release()).await;
    done(db).await;
    for (w, pre, q) in [("FETCH", "DECLARE c CURSOR WITH HOLD FOR SELECT a6 FROM t", "FETCH 20000 FROM c"),
                   ("EXECUTE", "PREPARE p AS SELECT a7 FROM t", "EXECUTE p")] {
        let db = open(&s, "direct").await;
        let held = db.hold().await.unwrap();
        session::rows(&held, pre).await.unwrap();
        timed(&format!("{w} 20000"), session::rows(&held, q)).await;
        drop(held);
        done(db).await;
    }
}

// What one raw read sends.
#[tokio::test]
async fn cost() {
    let s = scene("c3_cost", None).await;
    s.sql(SETUP).await;
    s.sql("ALTER DATABASE morm_s14_c3_cost SET log_statement = 'all'").await;
    for mode in ["direct", "pooled", "pinned"] {
        let db = open(&s, mode).await;
        session::rows(&db, "SELECT 'warm'").await.unwrap();
        session::rows(&db, "SELECT a9 FROM t LIMIT 1").await.unwrap();
        let c = s.client().await;
        c.simple_query(&format!("SELECT 'MARK {mode} begin'")).await.unwrap();
        session::rows(&db, "SELECT 1 AS probed").await.unwrap();
        c.simple_query(&format!("SELECT 'MARK {mode} end; enum'")).await.unwrap();
        session::rows(&db, "SELECT a9 FROM t LIMIT 2").await.unwrap();
        c.simple_query(&format!("SELECT 'MARK {mode} end enum'")).await.unwrap();
        done(db).await;
    }
    done(open(&s, "direct").await).await;
}

use bytes::BytesMut;
use morm::{Fits, SqlType};
use morm::convert::Free;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type};
type BoxError = Box<dyn std::error::Error + Sync + Send>;





#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HidMood(pub String);

impl serde::Serialize for HidMood {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'a> FromSql<'a> for HidMood {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        Ok(HidMood(std::str::from_utf8(raw)?.to_owned()))
    }

    fn accepts(ty: &Type) -> bool {
        ty.name() == "mood"
    }
}

impl ToSql for HidMood {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TEXT
    }

    tokio_postgres::types::to_sql_checked!();
}

impl SqlType for HidMood {
    const CAST: &'static str = "hid.mood";
    const CAST_LIST: &'static str = "hid.mood[]";
    const CARRIER: Type = Type::TEXT;
    const LIST_CARRIER: Type = Type::TEXT_ARRAY;
    const CARRIES: &'static [&'static str] = &["hid.mood"];
    const CARRIES_LIST: &'static [&'static str] = &["hid.mood[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl Fits<HidMood> for HidMood {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        self.to_sql_checked(carrier, out)
    }
}


#[tokio::test]
async fn more() {
    let s = scene("c3_more", None).await;
    s.sql(SETUP).await;
    s.sql("CREATE EXTENSION citext").await;
    let db = open(&s, "direct").await;
    let held = db.hold().await.unwrap();
    for q in ["SELECT 1 UNION SELECT 1, 2", "INSERT INTO txt(id) VALUES (1, 'a')", "SELECT * INTO zz FROM txt", "SELECT id INTO TEMP zz2 FROM txt LIMIT 3"] {
        session::rows(&held, "BEGIN").await.unwrap();
        timed(&format!("in tx: {q}"), session::rows(&held, q)).await;
        let _ = session::rows(&held, "ROLLBACK").await;
        timed(&format!("outside: {q}"), session::rows(&held, q)).await;
    }
    eprintln!("PROBE plain driver union: {:?}", s.client().await.query_typed("SELECT 1 UNION SELECT 1, 2", &[]).await.map(|_| ()).map_err(|e| format!("{e:?}")));
    held.release().await; done(db).await;
    for n in [100, 20000] { for mode in ["direct", "pooled", "pinned"] {
        s.sql("ALTER TABLE txt ALTER label TYPE text").await;
        let db = open(&s, mode).await;
        for _ in 0..2 { timed(&format!("{mode} citext {n} before"), db.select::<Txt>().filter().order().limit(n).fetch()).await; }
        s.sql("ALTER TABLE txt ALTER label TYPE citext").await;
        timed(&format!("{mode} citext {n} after, cached shape"), db.select::<Txt>().filter().order().limit(n).fetch()).await;
        done(db).await;
        let db = open(&s, mode).await;
        timed(&format!("{mode} citext {n} after, first use"), db.select::<Txt>().filter().order().limit(n).fetch()).await;
        done(db).await;
    } }
}

#[model(table = "ex")]
pub struct Ex { #[col(pk)] pub id: i64, #[col(expr = "tag")] pub tag2: String }
#[tokio::test]
async fn last() {
    let s = scene("c3_last", None).await;
    s.sql(SETUP).await;
    s.sql("CREATE EXTENSION citext; CREATE TABLE ex (id int8 PRIMARY KEY, tag citext); INSERT INTO ex SELECT i, 'x' FROM generate_series(1,20000) i").await;
    for n in [100, 20000] {
        let db = open(&s, "direct").await;
        timed(&format!("expr citext, no schema change, limit {n}, first use"), db.select::<Ex>().filter().order().limit(n).fetch()).await;
        done(db).await;
    }
    // the type isn't found by its name any more, though reads don't need the name
    let db = open(&s, "direct").await;
    s.sql("ALTER TYPE mood RENAME TO mood2").await;
    timed("renamed type: count, 1st", db.select::<Big>().filter().count()).await;
    timed("renamed type: count, 2nd", db.select::<Big>().filter().count()).await;
    timed("renamed type: filter_cols id, 1st", db.select::<Big>().filter_cols((Big::F.id,)).order().limit(3).fetch()).await;
    done(db).await;
    s.sql("ALTER TYPE mood2 RENAME TO mood").await;
    let db = open(&s, "low").await;
    timed("low count Priv 1st", db.select::<Priv>().filter().count()).await;
    timed("low count Priv 2nd", db.select::<Priv>().filter().count()).await;
    timed("low exists Priv custom_plan", db.select::<Priv>().filter().custom_plan().exists()).await;
    done(db).await;
    for mode in ["direct","pooled","pinned"] {
        let db = open(&s, mode).await;
        timed(&format!("{mode} params"), session::query(&db, "SELECT a1, $1 AS a, $2 AS b FROM t WHERE id = $2 LIMIT 5", &(Free(&7i64), Free(&9i64)), Cache::None)).await;
        done(db).await;
    }
}
