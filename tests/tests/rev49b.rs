//! Reviewer: how long a session with many temporary tables takes, and quick-call latency after a replace action.
use std::time::Instant;
use morm_tests::scene::scene; use morm_tests::{session, simple_rows}; use morm_tests::wait::Gate;
#[tokio::test]
async fn real_slow() {
    let s = scene("rev_real", None).await;
    for n in [0, 400, 1000] {
        let db = s.db("max = 4\nmin = 4\n").await;
        let sql = format!("DO $$ BEGIN FOR i IN 1..{n} LOOP EXECUTE format('CREATE TEMP TABLE t%s (a int primary key, b text)', i); END LOOP; COMMIT; PERFORM {}; END $$", Gate::WAIT);
        let calls = futures_util::future::join_all((0..4).map(|_| session::rows(&db, &sql)));
        Gate::new(s.client().await).together(4, calls).await;
        db.__raise_generation();
        let t = Instant::now();
        let r = futures_util::future::join_all((0..8).map(|_| async { let r = session::rows(&db, "SELECT 1").await.is_ok(); (r, t.elapsed().as_millis()) })).await;
        println!("REAL {n} temp tables each, default wait_timeout: eight SELECT 1 at once (ok, ms): {r:?}");
        drop(db); let _ = simple_rows(&s.client().await, "SELECT 1").await;
    }
}
