//! Temporary, not committed: the old test's check, polling every 1 ms
//! instead of 100 ms, to catch the short worker visits more often.

mod common;

use common::{role, run, scratch_as};

#[tokio::test]
async fn old_check_fast_poll() {
    const ROLE: &str = "morm_s29_autovacuum";
    role(ROLE, "LOGIN CREATEDB").await;
    let scratch = scratch_as(ROLE);
    let db = scratch.create().await.unwrap();
    let name = db.name().to_owned();
    run(
        db.session().client(),
        "CREATE TABLE slow (a int) WITH (autovacuum_vacuum_threshold = 0, \
         autovacuum_vacuum_scale_factor = 0, autovacuum_vacuum_cost_delay = 100, \
         autovacuum_vacuum_cost_limit = 1); \
         INSERT INTO slow SELECT generate_series(1, 200000); DELETE FROM slow;",
    )
    .await;
    let admin = common::admin().await;
    let workers = || async {
        admin
            .query_one(
                "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname = $1 AND backend_type = 'autovacuum worker'",
                &[&name],
            )
            .await
            .unwrap()
            .get::<_, i64>(0)
    };
    while workers().await == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    let forced = db
        .admin()
        .client()
        .batch_execute(&format!("DROP DATABASE \"{name}\" WITH (FORCE)"))
        .await;
    assert!(forced.is_err(), "WITH (FORCE) got past: the worker had left");
    db.drop().await.unwrap();
    scratch.finish().await.unwrap();
}
