//! Step 14 check 5's probes (untracked, deleted after). Each reads its URL
//! from PROBE_URL and prints what happened.
use std::time::Instant;

use morm::{Db, Error};
use morm_tests::session;

async fn report(url: &str) {
    let start = Instant::now();
    match Db::connect_to(url).await {
        Ok(db) => {
            let addr = session::one(&db, "SELECT coalesce(inet_server_addr()::text, 'socket')").await;
            let ro = session::one(&db, "SHOW transaction_read_only").await;
            let ssl = session::one(
                &db,
                "SELECT ssl::text FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
            )
            .await;
            println!("PROBE OPENED on {addr} read_only={ro} ssl={ssl} after {:?}", start.elapsed());
            db.close().await;
        }
        Err(e) => {
            let code = match &e {
                Error::Connect(d) => d.code().map(|c| c.code().to_owned()),
                _ => None,
            };
            let kind = match &e {
                Error::Connect(_) => "Connect",
                Error::Config { .. } => "Config",
                _ => "other",
            };
            println!(
                "PROBE FAILED ({kind}, sqlstate {code:?}) after {:?}: {e}",
                start.elapsed()
            );
        }
    }
}

#[tokio::test]
async fn probe() {
    let Ok(url) = std::env::var("PROBE_URL") else { return };
    report(&url).await;
}

#[tokio::test]
async fn probe_cancel() {
    let Ok(url) = std::env::var("PROBE_CANCEL_URL") else { return };
    let db = Db::connect_to(&url).await.unwrap();
    let addr = session::one(&db, "SELECT inet_server_addr()::text").await;
    let pid = session::one(&db, "SELECT pg_backend_pid()").await;
    let start = Instant::now();
    let r = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        session::rows(&db, "SELECT pg_sleep(30)"),
    )
    .await;
    assert!(r.is_err());
    let close = Instant::now();
    db.close().await;
    println!(
        "PROBE CANCEL on {addr} pid {pid}: dropped at {:?}, close took {:?}",
        start.elapsed(),
        close.elapsed()
    );
}
