//! R-0603 on a real Postgres 14: `Db::connect()` refuses it with
//! `Error::ServerTooOld` and leaves no connection open. Needs the `old-server`
//! feature and `MORM_TEST_OLD_SERVER`, the server as `host:port` over TCP,
//! which ci.yml's `old-server` job gives it, so plain `cargo test` leaves it
//! out.

use std::time::{Duration, Instant};

use morm::{Db, Error};
use morm_tests::{connect_to, simple_rows};

// covers: R-0603
#[tokio::test]
async fn db_connect_to_a_postgres_14_server_is_server_too_old_and_opens_nothing() {
    let server = std::env::var("MORM_TEST_OLD_SERVER")
        .expect("MORM_TEST_OLD_SERVER: a Postgres 14 server as host:port");
    let (host, port) = server
        .rsplit_once(':')
        .expect("MORM_TEST_OLD_SERVER is host:port");
    let admin = connect_to(&format!(
        "host={host} port={port} user=postgres dbname=postgres"
    ))
    .await;
    let version: u32 = simple_rows(&admin, "show server_version_num").await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(version / 10_000, 14, "the server is Postgres 14");
    let dir = std::env::temp_dir().join(format!("morm-old-server-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(
        &path,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \
             \"postgres\"\nsslmode = \"disable\"\napplication_name = \"morm_old_server\"\n"
        ),
    )
    .unwrap();
    // SAFETY: this binary's one test, so nothing reads the environment
    // meanwhile.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    let result = Db::connect().await;
    let _ = std::fs::remove_dir_all(&dir);
    match result {
        Err(Error::ServerTooOld { version_num }) => {
            assert!(
                (140_000..150_000).contains(&version_num),
                "{version_num}"
            );
            assert_eq!(version_num, version);
        }
        Err(other) => panic!("expected ServerTooOld, got {other}"),
        Ok(_) => panic!("a Postgres 14 server was accepted"),
    }
    // Refused at login, before anything ran: none of its connections stays.
    let start = Instant::now();
    loop {
        let open = simple_rows(
            &admin,
            "select count(*) from pg_stat_activity where application_name = 'morm_old_server'",
        )
        .await[0]
            .get(0)
            .unwrap()
            .to_owned();
        if open == "0" {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{open} connections still open"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
