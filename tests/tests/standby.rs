//! The standby job: a primary, `MORM_TEST_DSN`, and a streaming hot standby
//! made from it with `pg_basebackup -R`, `MORM_TEST_STANDBY` as `host:port`,
//! with `hot_standby = on`, `hot_standby_feedback = off` and
//! `max_standby_streaming_delay = 3s`, on each of Postgres 15 to 18 (R-1244).

use std::time::{Duration, Instant};

use morm::{Conn, Db, Error, Query, RowSink};
use morm_tests::{connect, connect_to, simple_rows};
use tokio_postgres::Row;

struct Rows(Vec<Row>);

impl RowSink for Rows {
    type Output = Vec<Row>;
    fn row(&mut self, row: Row) -> morm::Result<()> {
        self.0.push(row);
        Ok(())
    }
    fn finish(self, _: u64) -> morm::Result<Vec<Row>> {
        Ok(self.0)
    }
}

async fn exec(conn: &impl Conn, sql: &str) -> morm::Result<Vec<Row>> {
    conn.run(
        Query {
            text: sql,
            params: &(),
            cache: morm::Cache::None,
            uncounted: false,
        },
        Rows(Vec::new()),
    )
    .await
}

/// `host` and `port` of the standby.
fn standby() -> (String, String) {
    let value = std::env::var("MORM_TEST_STANDBY")
        .expect("MORM_TEST_STANDBY must be the standby's host:port");
    let (host, port) = value.rsplit_once(':').expect("host:port");
    (host.to_owned(), port.to_owned())
}

/// Waits up to 30 s for `sql`, a boolean, to be true on the standby.
async fn replayed(sql: &str) {
    let (host, port) = standby();
    let client = connect_to(&format!(
        "host={host} port={port} user=postgres dbname=postgres"
    ))
    .await;
    let start = Instant::now();
    while simple_rows(&client, sql).await[0].get(0) != Some("t") {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the standby never replayed it: {sql}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

// covers: T-0305, R-0697, R-1244
#[tokio::test]
async fn a_held_connection_ended_by_a_recovery_conflict_is_connection_lost_naming_it() {
    let primary = connect().await;
    simple_rows(
        &primary,
        "DROP TABLE IF EXISTS morm_conflict_read, morm_conflict_prepared; \
         CREATE TABLE morm_conflict_read (id int); INSERT INTO morm_conflict_read VALUES (1); \
         CREATE TABLE morm_conflict_prepared (id int); \
         INSERT INTO morm_conflict_prepared VALUES (1), (2)",
    )
    .await;
    replayed("SELECT to_regclass('morm_conflict_prepared') IS NOT NULL").await;
    let (host, port) = standby();
    let dir = std::env::temp_dir().join(format!("morm-standby-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("morm.toml");
    std::fs::write(
        &config,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \
             \"postgres\"\nsslmode = \"disable\"\n\n[pool]\nmin = 1\nmax = 8\n"
        ),
    )
    .unwrap();
    // SAFETY: the one test in this binary.
    unsafe { std::env::set_var("MORM_CONFIG", &config) };
    let db = Db::connect().await.unwrap();
    assert_eq!(
        exec(&db.hold().await.unwrap(), "SELECT pg_is_in_recovery()")
            .await
            .unwrap()[0]
            .get::<_, bool>(0),
        true,
        "the pool is on the standby"
    );

    // Idle in a REPEATABLE READ transaction that read the table.
    let reading = db.hold().await.unwrap();
    exec(&reading, "BEGIN ISOLATION LEVEL REPEATABLE READ")
        .await
        .unwrap();
    exec(&reading, "SELECT count(*) FROM morm_conflict_read")
        .await
        .unwrap();
    // Idle outside a transaction, holding a prepared statement on a table.
    let prepared = db.hold().await.unwrap();
    exec(
        &prepared,
        "PREPARE morm_count AS SELECT count(*) FROM morm_conflict_prepared",
    )
    .await
    .unwrap();
    assert_eq!(
        exec(&prepared, "EXECUTE morm_count").await.unwrap()[0].get::<_, i64>(0),
        2
    );
    let size = db.pool_stats().size;

    // The primary changes both tables; replaying the first ALTER TABLE waits
    // max_standby_streaming_delay for the reading session, then ends it.
    simple_rows(
        &primary,
        "ALTER TABLE morm_conflict_read ADD COLUMN note text; \
         ALTER TABLE morm_conflict_prepared ADD COLUMN note text",
    )
    .await;
    let start = Instant::now();
    replayed(
        "SELECT count(*) = 2 FROM pg_attribute WHERE attname = 'note' AND attrelid IN \
         ('morm_conflict_read'::regclass, 'morm_conflict_prepared'::regclass)",
    )
    .await;
    assert!(
        start.elapsed() >= Duration::from_secs(2),
        "replay waited for the reading session: {:?}",
        start.elapsed()
    );
    let Err(Error::ConnectionLost { recovery_conflict }) = exec(&reading, "SELECT 1").await else {
        panic!("the next use of a hold a recovery conflict ended is ConnectionLost");
    };
    assert!(
        recovery_conflict,
        "ConnectionLost names the recovery conflict"
    );
    // Its slot is freed.
    assert_eq!(db.pool_stats().size, size - 1);
    // The prepared statement's session wasn't ended, and its next run works.
    assert_eq!(
        exec(&prepared, "EXECUTE morm_count").await.unwrap()[0].get::<_, i64>(0),
        2
    );
    reading.release().await;
    prepared.release().await;
    simple_rows(
        &primary,
        "DROP TABLE morm_conflict_read, morm_conflict_prepared",
    )
    .await;
}
