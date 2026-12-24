//! T-0327 on a real Postgres: `morm-migrate` always carries TLS (R-1286).
//! Built on its own and used through its library entry point, with its
//! default features and again with `--no-default-features` (ci.yml runs
//! both), it creates a scratch database, replays a one-migration chain into
//! it and reads it back through the catalog reader over TCP with `sslmode`
//! set nowhere, and every session it opens uses TLS; against a server
//! without TLS the same calls fail with the connection error naming the host
//! and the README notice on `sslmode`, never a refusal for want of a `tls`
//! feature; `sslmode=disable` and a Unix socket run without TLS.
//!
//! The test turns the server's `ssl` on and off, so it's one test, alone in
//! its binary, and leaves `ssl` off.

mod common;

use std::time::Duration;

use common::{role, run, socket_url, tcp_url};
use morm_core::config::Connection;
use morm_migrate::Error;
use morm_migrate::connect::Connector;
use morm_migrate::scratch::{ChainMigration, ChainStep, Scratch, StepKind};
use tokio_postgres::Client;

/// The role the TLS runs log in as.
const ROLE: &str = "morm_s29_tls";

async fn one(client: &Client, sql: &str) -> String {
    client.query_one(sql, &[]).await.unwrap().get(0)
}

/// Writes `pem` into the server's data directory as `name`, through COPY TO
/// PROGRAM, so the server's own user owns it, readable by that user alone,
/// as Postgres requires of a key file. The server may be in a container.
async fn write_server_file(admin: &Client, name: &str, pem: &str) {
    let dir = one(admin, "show data_directory").await;
    let rows: Vec<String> = pem
        .lines()
        .map(|l| format!("'{}'", l.replace('\'', "''")))
        .collect();
    run(
        admin,
        &format!(
            "copy (select unnest(array[{}])) to program 'umask 077 && cat > \"{dir}/{name}\"'",
            rows.join(",")
        ),
    )
    .await;
}

/// Sets `name` with ALTER SYSTEM and waits until a new session sees it.
async fn system(name: &str, value: &str) {
    run(
        &common::admin().await,
        &format!("alter system set {name} = '{value}'"),
    )
    .await;
    run(&common::admin().await, "select pg_reload_conf()").await;
    for _ in 0..200 {
        let now = one(
            &common::admin().await,
            &format!("select current_setting('{name}')"),
        )
        .await;
        if now.eq_ignore_ascii_case(value) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{name} didn't change after a reload");
}

/// Turns the server's TLS on, with a throwaway certificate, or off.
async fn server_ssl(on: bool) {
    if on {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let admin = common::admin().await;
        write_server_file(&admin, "morm_s29_server.crt", &cert.pem()).await;
        write_server_file(&admin, "morm_s29_server.key", &key.serialize_pem()).await;
        system("ssl_cert_file", "morm_s29_server.crt").await;
        system("ssl_key_file", "morm_s29_server.key").await;
        system("ssl", "on").await;
    } else {
        system("ssl", "off").await;
    }
}

/// Whether the session `client` is on uses TLS, by `pg_stat_ssl`, read
/// from another session.
async fn ssl(client: &Client) -> bool {
    let pid: i32 = client
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    common::admin()
        .await
        .query_one("SELECT ssl FROM pg_stat_ssl WHERE pid = $1", &[&pid])
        .await
        .unwrap()
        .get(0)
}

fn chain() -> Vec<ChainMigration> {
    vec![ChainMigration {
        id: "0001_first".to_owned(),
        steps: vec![ChainStep::new(
            StepKind::Tx,
            "CREATE TABLE first (id bigint PRIMARY KEY, name text NOT NULL)",
        )],
    }]
}

fn scratch(url: &str) -> Scratch {
    Scratch::new(Connection::from_url(url, "MORM_SCRATCH_URL").unwrap()).unwrap()
}

/// Creates a scratch database, replays the chain into it, reads it back,
/// and reads the server's own database through a live connection, checking
/// while they're open that every session they opened uses TLS or doesn't,
/// as `tls` says.
async fn runs(url: &str, tls: bool) {
    let mut db = scratch(url).create().await.unwrap();
    db.replay(&chain()).await.unwrap();
    let schema = db.read().await.unwrap();
    assert_eq!(schema.tables.len(), 1);
    assert_eq!(db.session().tls(), tls);
    assert_eq!(db.admin().tls(), tls);
    // The live database's catalog reader, through the engine's connector.
    let mut live = Connector::new(Connection::from_url(url, "a live URL").unwrap())
        .unwrap()
        .open()
        .await
        .unwrap();
    morm_migrate::catalog::read(live.client_mut())
        .await
        .unwrap();
    // Every session it opened: on the scratch server's own database, on the
    // scratch database, and the live one.
    assert_eq!(ssl(db.admin().client()).await, tls);
    assert_eq!(ssl(db.session().client()).await, tls);
    assert_eq!(ssl(live.client()).await, tls);
    live.close().await;
    db.drop().await.unwrap();
}

// covers: T-0327, R-1286
#[tokio::test]
async fn morm_migrate_always_carries_tls() {
    role(ROLE, "LOGIN CREATEDB").await;
    let default_url = tcp_url(ROLE, "");

    // ssl = on: TCP with sslmode set nowhere uses TLS for every session.
    server_ssl(true).await;
    runs(&default_url, true).await;
    // A Unix socket never negotiates TLS, with sslmode unset.
    runs(&socket_url(ROLE), false).await;

    // ssl = off: the same calls fail with the connection error naming the
    // host and the README notice, never the tls feature's refusal.
    server_ssl(false).await;
    let e = scratch(&default_url).create().await.unwrap_err();
    assert!(matches!(e, Error::Connect(_)), "{e:?}");
    let message = e.to_string();
    let host = default_url
        .split('@')
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    assert!(message.contains(host), "{message}");
    assert!(message.contains("README notice on sslmode"), "{message}");
    assert!(message.contains("doesn't offer TLS"), "{message}");
    assert!(!message.contains("feature"), "{message}");
    let live = Connector::new(Connection::from_url(&default_url, "a live URL").unwrap())
        .unwrap()
        .open()
        .await
        .unwrap_err();
    assert!(live.to_string().contains("README notice on sslmode"));
    // sslmode = "disable" reaches it, without TLS.
    runs(&tcp_url(ROLE, "?sslmode=disable"), false).await;
}
