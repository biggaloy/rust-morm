//! The pooler job's PgBouncer 1.26.1 with `TimeZone` and
//! `standard_conforming_strings` in `ignore_startup_parameters`, in front of
//! each of Postgres 15 to 18: `MORM_TEST_PGBOUNCER_DROPS_TIMEZONE` names it,
//! as `host:port`. It drops the `TimeZone=UTC` morm sends, so sessions are in
//! the role's zone, and morm refuses the pool (R-0670); it drops the
//! `standard_conforming_strings=on` morm sends too, so sessions have the
//! role's `off`, and morm refuses the pool (R-1221).

use morm::{Db, Error};
use tokio::sync::Mutex;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// Points `MORM_CONFIG` at a config reaching database `name` through the
/// instance, as its forced user.
fn write_config(name: &str) {
    let value = std::env::var("MORM_TEST_PGBOUNCER_DROPS_TIMEZONE")
        .expect("MORM_TEST_PGBOUNCER_DROPS_TIMEZONE must be host:port");
    let (host, port) = value.rsplit_once(':').expect("host:port");
    let dir = std::env::temp_dir().join(format!("morm-pooler-tz-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(
        &path,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"{name}\"\nname = \
             \"{name}\"\nsslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmax = \
             3\n"
        ),
    )
    .unwrap();
    // SAFETY: every test here holds SERIAL while it touches the environment.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
}

// covers: R-0670
#[tokio::test]
async fn a_pooler_that_drops_timezone_leaves_the_roles_zone_and_the_pool_refuses_to_start() {
    let _serial = SERIAL.lock().await;
    write_config("morm_berlin");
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

// covers: R-1221, T-0300
#[tokio::test]
async fn a_pooler_that_drops_standard_conforming_strings_leaves_the_roles_off_and_the_pool_refuses_to_start()
 {
    // Review 2's S14-18: through the one supported PgBouncer that can drop
    // the setting, a role at off refuses the pool, naming the setting and
    // both fixes, before any of the app's statements.
    let _serial = SERIAL.lock().await;
    write_config("morm_nonstandard");
    let Err(Error::Config { message }) = Db::connect().await else {
        panic!("a pool whose sessions have standard_conforming_strings off refuses to start");
    };
    assert!(
        message.contains("standard_conforming_strings 'off', not on"),
        "{message}"
    );
    assert!(
        message.contains("Let the pooler pass standard_conforming_strings"),
        "{message}"
    );
    assert!(
        message.contains("ALTER ROLE \"morm_nonstandard\" SET standard_conforming_strings = on"),
        "{message}"
    );
}
