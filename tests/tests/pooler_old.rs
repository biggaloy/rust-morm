//! The pooler job's PgBouncer 1.19.1, older than morm supports, in front of
//! each of Postgres 15 to 18 (T-0300): `MORM_TEST_PGBOUNCER_REFUSES` names the
//! instance with `ignore_startup_parameters` empty, as `host:port`, and
//! `MORM_TEST_PGBOUNCER_IGNORES` the one with `options` in it, which leaves
//! the role's settings: its zone, and its `standard_conforming_strings`.

use std::path::PathBuf;

use morm::{Db, Error};
use tokio::sync::Mutex;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// `host` and `port` of the instance `var` names.
fn instance(var: &str) -> (String, String) {
    let value = std::env::var(var).unwrap_or_else(|_| panic!("{var} must be host:port"));
    let (host, port) = value.rsplit_once(':').expect("host:port");
    (host.to_owned(), port.to_owned())
}

/// `[database]` or a `[pools.<name>]` profile reaching `name` through an
/// instance, as its forced user.
fn profile(section: &str, (host, port): &(String, String), name: &str, pooler: &str) -> String {
    format!(
        "[{section}]\nhost = \"{host}\"\nport = {port}\nuser = \"{name}\"\nname = \
         \"{name}\"\nsslmode = \"disable\"\npooler = \"{pooler}\"\n"
    )
}

/// The pool settings every profile shares: behind a pooler, `max` is set.
const POOL: &str = "[pool]\nmin = 1\nmax = 3\n";

fn write_config(text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("morm-pooler-old-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    // SAFETY: every test here holds SERIAL while it touches the environment.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    path
}

/// Fails unless `refused` is `Error::Config` quoting PgBouncer and naming
/// both fixes, and, with `pooler = "none"`, saying first to set
/// `pooler = "transaction"`.
fn assert_refused(refused: morm::Result<Db>, pooler: &str, call: &str) {
    let Err(Error::Config { message }) = refused else {
        panic!("{call} with pooler = {pooler:?}: PgBouncer 1.19.1's refusal is Error::Config");
    };
    assert!(
        message.contains("\"unsupported startup parameter: options\""),
        "{call}: {message}"
    );
    let upgrade = message
        .find("upgrade PgBouncer to 1.20 or later")
        .unwrap_or_else(|| panic!("{call}: {message}"));
    assert!(
        message.contains(
            "add options to its ignore_startup_parameters and set the role's timezone to UTC"
        ),
        "{call}: {message}"
    );
    let first = message.find("set pooler = \"transaction\"");
    if pooler == "none" {
        assert!(first.is_some_and(|at| at < upgrade), "{call}: {message}");
    } else {
        assert_eq!(first, None, "{call}: {message}");
    }
}

// covers: T-0300, R-0670
#[tokio::test]
async fn pgbouncer_1_19_refuses_options_and_morm_says_how_to_fix_it() {
    let _serial = SERIAL.lock().await;
    let refuses = instance("MORM_TEST_PGBOUNCER_REFUSES");
    let ignores = instance("MORM_TEST_PGBOUNCER_IGNORES");
    for pooler in ["transaction", "none"] {
        // Db::connect, Db::connect_as and Db::connect_to, at login, before
        // any of the app's statements.
        write_config(&format!(
            "{}\n{POOL}\n{}",
            profile("database", &refuses, "postgres", pooler),
            profile("pools.old", &refuses, "postgres", pooler)
        ));
        assert_refused(Db::connect().await, pooler, "Db::connect");
        assert_refused(Db::connect_as("old").await, pooler, "Db::connect_as");
        let (host, port) = &refuses;
        let url = format!("postgres://postgres@{host}:{port}/postgres?sslmode=disable");
        assert_refused(Db::connect_to(&url).await, pooler, "Db::connect_to");
        // A pool db.pool(name) adds, beside one that opened.
        write_config(&format!(
            "{}\n{POOL}\n{}",
            profile("database", &ignores, "morm_utc", "transaction"),
            profile("pools.old", &refuses, "postgres", pooler)
        ));
        let db = Db::connect().await.unwrap();
        assert_refused(db.pool("old").await, pooler, "db.pool");
    }
}

// covers: T-0300, R-0670
#[tokio::test]
async fn with_options_ignored_the_role_at_utc_starts_the_pool_in_utc() {
    let _serial = SERIAL.lock().await;
    let ignores = instance("MORM_TEST_PGBOUNCER_IGNORES");
    write_config(&format!(
        "{}\n[pool]\nmin = 3\nmax = 3\n",
        profile("database", &ignores, "morm_utc", "transaction")
    ));
    let db = Db::connect().await.unwrap();
    for _ in 0..10 {
        assert_eq!(
            morm_tests::session::one(&db, "SELECT current_setting('TimeZone')").await,
            "UTC"
        );
    }
}

// covers: R-1221
#[tokio::test]
async fn with_options_ignored_the_roles_standard_conforming_strings_off_refuses_the_pool() {
    // Review 1's S14-2 (a): where the startup option can't reach the server,
    // the check at start refuses a session that has it off, naming the
    // setting and both fixes, before any of the app's statements.
    let _serial = SERIAL.lock().await;
    let ignores = instance("MORM_TEST_PGBOUNCER_IGNORES");
    write_config(&format!(
        "{}\n{POOL}",
        profile("database", &ignores, "morm_nonstandard", "transaction")
    ));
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
    // A role with it on, through the same instance, starts.
    write_config(&format!(
        "{}\n{POOL}",
        profile("database", &ignores, "morm_utc", "transaction")
    ));
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "SHOW standard_conforming_strings").await,
        "on"
    );
}
