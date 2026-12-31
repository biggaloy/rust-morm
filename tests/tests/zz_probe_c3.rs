//! Probe for step 15 check 3. Never committed.

use std::time::{Duration, Instant};

use morm::{Conn, model};
use morm_tests::scene::scene;
use morm_tests::session;

#[model(table = "big")]
pub struct Big {
    #[col(pk)]
    pub id: i64,
    pub mood: morm_tests::binary::Mood,
}

#[model(table = "bigo")]
pub struct BigOpt {
    #[col(pk)]
    pub id: i64,
    pub mood: Option<morm_tests::binary::Mood>,
}

const BOUND: Duration = Duration::from_secs(20);

const SETUP: &str = "
 CREATE TYPE mood AS ENUM ('calm', 'glad', 'cross');
 CREATE TYPE e1 AS ENUM ('x', 'y');
 CREATE TYPE e2 AS ENUM ('x', 'y');
 CREATE TYPE e3 AS ENUM ('x', 'y');
 CREATE TYPE e4 AS ENUM ('x', 'y');
 CREATE TYPE e5 AS ENUM ('x', 'y');
 CREATE TYPE e6 AS ENUM ('x', 'y');
 CREATE TYPE e7 AS ENUM ('x', 'y');
 CREATE TYPE e8 AS ENUM ('x', 'y');
 CREATE DOMAIN d2 AS e2;
 CREATE TYPE c4 AS (a int4, b e4);
 CREATE TYPE r5 AS RANGE (subtype = e5);
 CREATE TABLE big (id int8 PRIMARY KEY, mood mood NOT NULL);
 INSERT INTO big SELECT i, 'glad' FROM generate_series(1, 20000) i;
 CREATE TABLE bigo (id int8 PRIMARY KEY, mood mood);
 INSERT INTO bigo SELECT i, 'glad' FROM generate_series(1, 20000) i;
 CREATE TABLE t (id int8, a1 e1, a2 d2, a3 e3[], a4 c4, a5 r5, a6 e6, a7 e7, a8 e8);
 INSERT INTO t SELECT i, 'x', 'x', ARRAY['x'::e3], ROW(1, 'x')::c4, r5('x', 'y'), 'x', 'x', 'x'
   FROM generate_series(1, 20000) i;
";

async fn timed<T>(what: &str, f: impl Future<Output = morm::Result<T>>) -> String {
    let t = Instant::now();
    match tokio::time::timeout(BOUND, f).await {
        Err(_) => format!("{what}: HUNG ({BOUND:?})"),
        Ok(Ok(_)) => format!("{what}: ok in {:?}", t.elapsed()),
        Ok(Err(e)) => format!("{what}: error {e:?}"),
    }
}

#[tokio::test]
async fn probe() {
    let s = scene("c3_probe", None).await;
    s.sql(SETUP).await;
    let mut out = Vec::new();
    for (what, sql) in [
        ("enum", "SELECT a1 FROM t"),
        ("domain over enum", "SELECT a2 FROM t"),
        ("array of enum", "SELECT a3 FROM t"),
        ("composite with enum", "SELECT a4 FROM t"),
        ("range of enum", "SELECT a5 FROM t"),
    ] {
        let db = s.db("max = 1\n").await;
        out.push(timed(what, session::rows(&db, sql)).await);
        db.close().await;
    }
    // custom_plan reads
    let db = s.db("max = 1\n").await;
    out.push(
        timed(
            "custom_plan Big",
            db.select::<Big>().filter().custom_plan().order().all().fetch(),
        )
        .await,
    );
    db.close().await;
    let db = s.db("max = 1\n").await;
    out.push(
        timed(
            "custom_plan BigOpt",
            db.select::<BigOpt>().filter().custom_plan().order().all().fetch(),
        )
        .await,
    );
    db.close().await;

    // A held connection: FETCH from a cursor, EXECUTE of a prepared statement.
    let db = s.db("max = 2\n").await;
    {
        let held = db.hold().await.unwrap();
        session::rows(&held, "DECLARE c CURSOR WITH HOLD FOR SELECT a6 FROM t")
            .await
            .unwrap();
        if false { out.push(timed("FETCH from cursor of enum", session::rows(&held, "FETCH 20000 FROM c")).await); }
        held.release().await;
    }
    {
        let held = db.hold().await.unwrap();
        session::rows(&held, "PREPARE p AS SELECT a7 FROM t").await.unwrap();
        if false { out.push(timed("EXECUTE of enum", session::rows(&held, "EXECUTE p")).await); }
        held.release().await;
    }
    // A syntax error in a transaction: which error comes back?
    {
        let held = db.hold().await.unwrap();
        session::rows(&held, "BEGIN").await.unwrap();
        let r = session::rows(&held, "SELECT 1 FROM").await;
        out.push(format!(
            "syntax error in a tx: {:?}",
            r.as_ref().err().map(|e| format!("{e:?}"))
        ));
        let r2 = session::rows(&held, "SELECT 2").await;
        out.push(format!("after it, in the tx: {:?}", r2.as_ref().err().and_then(|e| match e { morm::Error::Postgres(p) => p.code().cloned(), _ => None })));
        session::rows(&held, "SET log_statement = 'all'").await.ok();
        let r3 = session::rows(&held, "SELECT * FROM nosuch_in_tx").await;
        out.push(format!("in-tx undefined: {:?}", r3.as_ref().err()));
        let _ = session::rows(&held, "ROLLBACK").await;
        // outside a tx, for comparison
        let r = session::rows(&held, "SELECT 1 FROM").await;
        out.push(format!(
            "syntax error outside a tx: {:?}",
            r.as_ref().err().map(|e| format!("{e:?}"))
        ));
        // An undefined table error position.
        let r = session::rows(&held, "SELECT * FROM nosuch").await;
        out.push(format!("undefined table: {:?}", r.as_ref().err()));
        // Statements left on the session after raw describes.
        session::rows(&held, "SELECT a8 FROM t LIMIT 5").await.unwrap();
        let left = session::rows(&held, "SELECT name, statement FROM pg_prepared_statements")
            .await
            .unwrap();
        out.push(format!(
            "left on held session: {:?}",
            left.iter()
                .map(|r| (session::text(r, 0), session::text(r, 1)))
                .collect::<Vec<_>>()
        ));
        held.release().await;
    }
    // Round trips: time 200 raw describes of a built-in-only statement.
    {
        let held = db.hold().await.unwrap();
        session::rows(&held, "SET log_statement = 'all'").await.ok();
        session::rows(&held, "SELECT 'rt-probe-marker-begin'").await.unwrap();
        session::rows(&held, "SELECT 1 AS rtprobe").await.unwrap();
        session::rows(&held, "SELECT 'rt-probe-marker-end'").await.unwrap();
        held.release().await;
    }
    db.close().await;
    for l in &out {
        eprintln!("PROBE {l}");
    }
}
