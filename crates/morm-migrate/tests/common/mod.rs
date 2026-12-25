//! What morm-migrate's integration tests share: the scratch server, which is
//! the test server morm's own integration tests target (`morm_tests`), and
//! a fresh database on it for each test, so the catalog reader reads only
//! what that test made.

#![allow(dead_code, reason = "each test binary uses part of it")]

use morm_core::config::Connection;
use morm_migrate::scratch::{Scratch, ScratchDb};
use tokio_postgres::Client;

/// The test server's socket directory, as a URL's host, percent-encoded.
fn socket_host() -> String {
    let e = morm_tests::endpoints();
    e.socket.0.display().to_string().replace('/', "%2F")
}

/// A URL reaching the test server over its Unix socket as `user`, so
/// `sslmode` doesn't matter (R-1277).
pub fn socket_url(user: &str) -> String {
    let e = morm_tests::endpoints();
    format!(
        "postgres://{user}@{}:{}/postgres",
        socket_host(),
        e.socket.1
    )
}

/// A URL reaching the test server over TCP as `user`, with `query`.
pub fn tcp_url(user: &str, query: &str) -> String {
    let e = morm_tests::endpoints();
    format!("postgres://{user}@{}:{}/postgres{query}", e.tcp.0, e.tcp.1)
}

/// The user the tests log in as.
pub fn user() -> &'static str {
    &morm_tests::endpoints().user
}

/// The scratch server, reached as `user` over the socket.
pub fn scratch_as(user: &str) -> Scratch {
    Scratch::new(Connection::from_url(&socket_url(user), "MORM_SCRATCH_URL").unwrap()).unwrap()
}

/// The scratch server, reached as the tests' user.
pub fn scratch() -> Scratch {
    scratch_as(user())
}

/// A fresh database, with `sql` run in it.
pub async fn database(sql: &str) -> ScratchDb {
    let db = scratch().create().await.unwrap();
    run(db.session().client(), sql).await;
    db
}

/// Runs `sql`, naming it when Postgres refuses it.
pub async fn run(client: &Client, sql: &str) {
    if let Err(e) = client.batch_execute(sql).await {
        let detail = e.as_db_error().map(|d| d.message().to_owned());
        panic!("Postgres refused {sql}: {e} {detail:?}");
    }
}

/// A connection to the test server's own database, as its superuser.
pub async fn admin() -> Client {
    morm_tests::connect().await
}

/// Creates `role` with `options` if it doesn't exist, also when another
/// test creates it at the same time; roles are the
/// cluster's, shared by every database.
pub async fn role(name: &str, options: &str) {
    let admin = admin().await;
    run(
        &admin,
        &format!(
            "DO $$ BEGIN IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '{name}') THEN \
             CREATE ROLE {name} {options}; END IF; \
             EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END $$"
        ),
    )
    .await;
}

/// The server's major version.
pub async fn major(client: &Client) -> i32 {
    let v: String = client
        .query_one("SELECT current_setting('server_version_num')", &[])
        .await
        .unwrap()
        .get(0);
    v.parse::<i32>().unwrap() / 10_000
}

/// Stands in for `migrate`'s ledger and `rollback`'s giving its values
/// back (steps 33 and 34): inside the transaction `step` ran in, before it
/// commits, reads each value an op of it left for its inverse
/// ([`morm_migrate::ops::Op::stored_value`]) and keeps it for the rest of
/// the session, so a later down on `client` finds it.
pub async fn keep_stored(client: &Client, step: &morm_migrate::plan::Step) {
    for op in &step.ops {
        let Some(stored) = op.stored_value() else {
            continue;
        };
        if let Some(value) = stored.read(client).await.unwrap() {
            client
                .query_one(
                    "SELECT set_config($1, $2, false)",
                    &[&stored.setting(), &value],
                )
                .await
                .unwrap();
        }
    }
}
