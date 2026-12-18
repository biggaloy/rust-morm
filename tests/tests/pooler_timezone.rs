//! The pooler job's PgBouncer 1.26.1 with `TimeZone` in
//! `ignore_startup_parameters`, in front of each of Postgres 15 to 18:
//! `MORM_TEST_PGBOUNCER_DROPS_TIMEZONE` names it, as `host:port`. It drops the
//! `TimeZone=UTC` morm sends, so sessions are in the role's zone, and morm
//! refuses the pool (R-0670).

use morm::{Db, Error};

// covers: R-0670
#[tokio::test]
async fn a_pooler_that_drops_timezone_leaves_the_roles_zone_and_the_pool_refuses_to_start() {
    let value = std::env::var("MORM_TEST_PGBOUNCER_DROPS_TIMEZONE")
        .expect("MORM_TEST_PGBOUNCER_DROPS_TIMEZONE must be host:port");
    let (host, port) = value.rsplit_once(':').expect("host:port");
    let dir = std::env::temp_dir().join(format!("morm-pooler-tz-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(
        &path,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"morm_berlin\"\nname = \
             \"morm_berlin\"\nsslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmax = \
             3\n"
        ),
    )
    .unwrap();
    // SAFETY: the one test in this binary.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    let Err(Error::Config { message }) = Db::connect().await else {
        panic!("a pool whose sessions aren't in UTC refuses to start");
    };
    assert!(
        message.contains("TimeZone 'Europe/Berlin', not UTC"),
        "{message}"
    );
    assert!(
        message.contains("Let the pooler pass TimeZone"),
        "{message}"
    );
    assert!(
        message.contains("ALTER ROLE \"morm_berlin\" SET timezone = 'UTC'"),
        "{message}"
    );
}
