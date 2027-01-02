//! The pooler job: run through each supported PgBouncer, 1.20.1, 1.22 and
//! 1.26.1, in transaction mode, in front of each of Postgres 15 to 18, as
//! `MORM_TEST_DSN` names it (R-1238). `MORM_TEST_PGBOUNCER_ADMIN_DSN` names
//! its admin console.
//!
//! Statements run on connections checked out of morm's pool for one
//! statement, as step 11's tests do, until step 14 builds `Conn::run`.

use std::collections::BTreeSet;

use morm::{Db, Error};
use morm_tests::{Transport, connect, connect_to, simple_rows, target};
use tokio::sync::Mutex;

static SERIAL: Mutex<()> = Mutex::const_new(());

// covers: R-0792
#[tokio::test]
async fn queries_pass_through_pgbouncer_in_transaction_mode() {
    assert_eq!(target().transport, Transport::PgBouncer);
    let client = connect().await;
    simple_rows(&client, "select 1").await;

    let admin = connect_to(&admin_dsn()).await;
    let config = simple_rows(&admin, "SHOW CONFIG").await;
    let value = |key: &str| {
        config
            .iter()
            .find(|row| row.get("key") == Some(key))
            .and_then(|row| row.get("value"))
            .map(str::to_owned)
    };
    assert_eq!(value("pool_mode").as_deref(), Some("transaction"));
    // Several server sessions per pool, reached in turn, as production does
    // (EA).
    assert_eq!(value("server_round_robin").as_deref(), Some("1"));
    let size: u32 = value("default_pool_size").unwrap().parse().unwrap();
    assert!(size >= 3, "default_pool_size {size}");
    assert_eq!(value("min_pool_size"), value("default_pool_size"));
    let clients = simple_rows(&admin, "SHOW CLIENTS").await;
    assert!(
        clients
            .iter()
            .any(|c| c.get("database") == Some("postgres")),
        "the test's connection isn't going through this PgBouncer"
    );
}

fn admin_dsn() -> String {
    std::env::var("MORM_TEST_PGBOUNCER_ADMIN_DSN")
        .expect("MORM_TEST_PGBOUNCER_ADMIN_DSN must name the admin console")
}

/// PgBouncer's host and port, from `MORM_TEST_DSN`.
fn pgbouncer() -> (String, String) {
    let dsn = &target().dsn;
    let field = |key: &str| {
        dsn.split_whitespace()
            .find_map(|kv| kv.strip_prefix(key))
            .unwrap_or_else(|| panic!("MORM_TEST_DSN names no {key}"))
            .to_owned()
    };
    (field("host="), field("port="))
}

/// A `morm.toml` reaching database `name` through this PgBouncer, which
/// logs in as its forced user, with `pooler = "transaction"`.
fn config(name: &str, pool: &str) -> String {
    let (host, port) = pgbouncer();
    format!(
        "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"{name}\"\nname = \
         \"{name}\"\nsslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\n{pool}"
    )
}

fn write_config(text: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("morm-pooler-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    // SAFETY: every test here that touches the environment holds SERIAL.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    path
}

// covers: T-0300, R-0670, R-0669, R-1221
#[tokio::test]
async fn every_session_shows_the_binarys_name_and_reports_utc_with_the_role_in_berlin() {
    let _serial = SERIAL.lock().await;
    // The role's own zone is Europe/Berlin and its standard_conforming_strings
    // off: morm's TimeZone and standard_conforming_strings win, through
    // PgBouncer, on every server session the pool's clients reach, after
    // another client's SET on it too (review 2's S14-18).
    let direct = connect_to(&direct_dsn()).await;
    let role_settings = simple_rows(
        &direct,
        "SELECT string_agg(c, ',' ORDER BY c COLLATE \"C\") FROM pg_db_role_setting s JOIN \
         pg_roles r ON r.oid = s.setrole, unnest(s.setconfig) c WHERE r.rolname = 'morm_berlin'",
    )
    .await;
    assert_eq!(
        role_settings[0].get(0),
        Some("TimeZone=Europe/Berlin,standard_conforming_strings=off")
    );
    // 1.20.1 keeps no prepared statements, so the caches are off there.
    let caches = match std::env::var("MORM_TEST_PGBOUNCER_CACHES").as_deref() {
        Ok("off") => "statement_cache = 0\nshape_cache = 0\n",
        _ => "",
    };
    write_config(&config(
        "morm_berlin",
        &format!("min = 3\nmax = 3\n{caches}"),
    ));
    let db = Db::connect().await.unwrap();
    // Plain clients of the role, sending no options, get its setting, and
    // each SETs it off again on a server session the pool's clients share.
    let (host, port) = pgbouncer();
    let plain = format!("host={host} port={port} user=morm_berlin dbname=morm_berlin");
    let mut others = Vec::new();
    for _ in 0..3 {
        let other = connect_to(&plain).await;
        let rows = simple_rows(
            &other,
            "SET standard_conforming_strings = off; SELECT \
             current_setting('standard_conforming_strings'), pg_sleep(0.05)",
        )
        .await;
        assert_eq!(rows[0].get(0), Some("off"));
        others.push(other);
    }
    let name = db.__opened().connection.application_name.clone();
    let exe = std::env::current_exe().unwrap();
    assert_eq!(
        name,
        exe.file_name().unwrap().to_str().unwrap(),
        "the binary's name"
    );
    let mut backends = BTreeSet::new();
    for _ in 0..10 {
        // Three at once, through Conn::run, so PgBouncer gives each client
        // its own server session.
        let rows = futures_util::future::join_all((0..3).map(|_| {
            morm_tests::session::rows(
                &db,
                "SELECT current_setting('TimeZone'), a.application_name::text, a.pid::text, \
                 current_setting('standard_conforming_strings') FROM pg_stat_activity a, \
                 pg_sleep(0.05) WHERE a.pid = pg_backend_pid()",
            )
        }))
        .await;
        for rows in rows {
            let row = &rows.unwrap()[0];
            assert_eq!(row.get::<_, &str>(0), "UTC");
            assert_eq!(row.get::<_, &str>(1), name.as_str());
            assert_eq!(row.get::<_, &str>(3), "on");
            backends.insert(row.get::<_, String>(2));
        }
    }
    assert!(
        backends.len() > 1,
        "the clients reached one server session only: {backends:?}"
    );
    drop(others);
}

/// The job's Postgres, straight.
fn direct_dsn() -> String {
    std::env::var("MORM_TEST_DIRECT_DSN").expect("MORM_TEST_DIRECT_DSN must name Postgres itself")
}

// covers: R-0673
#[tokio::test]
async fn db_hold_returns_pooler_mode_through_pgbouncer() {
    let _serial = SERIAL.lock().await;
    write_config(&config("postgres", "max = 3\n"));
    let db = Db::connect().await.unwrap();
    let Err(Error::PoolerMode { feature }) = db.hold().await else {
        panic!("a session can't be kept behind PgBouncer in transaction mode");
    };
    assert_eq!(feature, "db.hold()");
}

// covers: R-0675
#[tokio::test]
async fn through_pgbouncer_max_must_be_set_and_isnt_lowered_to_max_connections() {
    let _serial = SERIAL.lock().await;
    write_config(&config("postgres", ""));
    let Err(Error::Config { message }) = Db::connect().await else {
        panic!("an \"auto\" max is refused");
    };
    assert!(message.contains("max can't be \"auto\""), "{message}");
    write_config(&config("postgres", "max = 5000\n"));
    let db = Db::connect().await.unwrap();
    assert_eq!(db.__limits().1, 5000);
}

// covers: R-0981, R-0650, R-0675
#[tokio::test]
async fn behind_pgbouncer_max_bounds_the_client_connections_not_the_server_processes() {
    let _serial = SERIAL.lock().await;
    // Every connection is retired after its one query, so each query opens
    // one: PgBouncer never has more than max of them, and once it has closed
    // a client's connection it keeps the server process for the next.
    let app = "morm_pooler_bound";
    // 1.20.1 keeps no prepared statements, so the caches are off there.
    let caches = match std::env::var("MORM_TEST_PGBOUNCER_CACHES").as_deref() {
        Ok("off") => "statement_cache = 0\nshape_cache = 0\n",
        _ => "",
    };
    let pool = format!("min = 1\nmax = 2\nmax_queries = 1\n{caches}");
    write_config(&config("postgres", &pool).replace(
        "pooler = \"transaction\"\n",
        &format!("pooler = \"transaction\"\napplication_name = \"{app}\"\n"),
    ));
    let db = Db::connect().await.unwrap();
    let admin = connect_to(&admin_dsn()).await;
    let mut peak = 0;
    {
        let calls = futures_util::future::join_all((0..4).map(|_| async {
            for _ in 0..25 {
                morm_tests::session::pid(&db).await;
            }
        }));
        let mut calls = std::pin::pin!(calls);
        loop {
            tokio::select! {
                biased;
                clients = simple_rows(&admin, "SHOW CLIENTS") => {
                    let ours = clients
                        .iter()
                        .filter(|c| c.get("application_name") == Some(app))
                        .count();
                    peak = peak.max(ours);
                }
                _ = &mut calls => break,
            }
        }
    }
    assert!((1..=2).contains(&peak), "{peak} client connections at once");
    drop(db);
    let servers = simple_rows(&admin, "SHOW SERVERS").await;
    assert!(
        servers
            .iter()
            .any(|s| s.get("database") == Some("postgres")),
        "its server processes outlive morm's connections"
    );
}
