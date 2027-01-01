//! Step 14's stale sessions on a hot standby, in the standby job (T-0311):
//! a `read_only` pool on the standby, its `servers` left at `"auto"`, so a
//! pool that reaches several servers, reading `<n>` at open and at a
//! failure.
//!
//! The job's primary is `MORM_TEST_DSN`, the standby `MORM_TEST_STANDBY` as
//! `host:port`, its log the output of the shell command
//! `MORM_TEST_STANDBY_LOG`, with `log_statement = all`, and both have
//! `max_prepared_transactions` set. Each case makes a database of its own on
//! the primary, and the cases run one at a time, since some pause replay.

use std::path::PathBuf;
use std::time::Duration;

use morm::{Cache, Db, Error};
use morm_tests::session::{self, last_ms, stop_clock, text};
use morm_tests::wait::{self, Gate};
use morm_tests::{connect_to, simple_rows};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// R-0981's one statement for every read of `<n>`, as morm sends it.
const READ_N: &str = "SELECT d.description, d.xmin::text, \
     pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text, \
     pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text \
     FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = \
     (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') \
     AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0";

/// Each case's objects: `st`, a table of it, stored text holding
/// `_morm_retired_x`, a `DECLARE v st` function and one converting the
/// stored text.
const SETUP: &str = "CREATE TYPE st AS ENUM ('a', 'b', 'c'); \
     CREATE TABLE t (id int PRIMARY KEY, s st); INSERT INTO t VALUES (1, 'a'); \
     CREATE TABLE bad (v text); INSERT INTO bad VALUES ('_morm_retired_x'); \
     CREATE TABLE mark (x int); \
     CREATE FUNCTION f_declare(p text) RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN v := p; RETURN v::text; END $$; \
     CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$";

const DECLARE: &str = "SELECT f_declare('a')";
const BAD: &str = "SELECT f_bad()";

/// `<n>` set by hand, as a lowering is, or by a migration's `tx` step.
fn comment(n: u64) -> String {
    format!(
        "CREATE SCHEMA IF NOT EXISTS _morm; \
         COMMENT ON SCHEMA _morm IS 'morm statement generation {n}'"
    )
}

/// A migration's `tx` step, in one transaction: SA's swap of `st`, keeping
/// the old type as `_morm_retired_<r>_st` with its labels renamed, then the
/// reset and `<n>` raised to `n`.
fn migration(n: u64, r: &str) -> String {
    let old = format!("_morm_retired_{r}_st");
    let mut sql = format!(
        "BEGIN; ALTER TYPE st RENAME TO {old}; \
         CREATE TYPE st AS ENUM ('c', 'b', 'a', 'd'); \
         ALTER TABLE t ALTER s TYPE st USING s::text::st; "
    );
    for label in ["a", "b", "c"] {
        sql.push_str(&format!(
            "ALTER TYPE {old} RENAME VALUE '{label}' TO '_morm_retired_{r}_{label}'; "
        ));
    }
    sql.push_str(&format!(
        "CREATE SCHEMA IF NOT EXISTS _morm; \
         CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
         DROP OPERATOR _morm.### (int4, int4); \
         COMMENT ON SCHEMA _morm IS 'morm statement generation {n}'; COMMIT"
    ));
    sql
}

/// `host` and `port` of the standby.
fn standby() -> (String, String) {
    let value = std::env::var("MORM_TEST_STANDBY")
        .expect("MORM_TEST_STANDBY must be the standby's host:port");
    let (host, port) = value.rsplit_once(':').expect("host:port");
    (host.to_owned(), port.to_owned())
}

/// The standby's log so far.
fn standby_log() -> String {
    let command = std::env::var("MORM_TEST_STANDBY_LOG")
        .expect("MORM_TEST_STANDBY_LOG must print the standby's log");
    let out = std::process::Command::new("sh")
        .args(["-c", &command])
        .output()
        .unwrap();
    assert!(out.status.success(), "{command} failed");
    let mut log = String::from_utf8_lossy(&out.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&out.stderr));
    log
}

/// The standby's statements logged up to now that read `pg_description`: how
/// many are R-0981's one statement, and the others.
async fn reads_logged() -> (usize, Vec<String>) {
    let client = connect_to(&standby_dsn("postgres")).await;
    let log = wait::log_up_to_now(&client, standby_log).await;
    let mut reads = 0;
    let mut others = Vec::new();
    for line in log.lines().filter(|l| l.contains("pg_description")) {
        match line.split_once("statement: ") {
            Some((_, s)) if s == READ_N => reads += 1,
            _ => others.push(line.to_owned()),
        }
    }
    (reads, others)
}

/// A libpq keyword string for `db` on the primary.
fn primary_dsn(db: &str) -> String {
    let dsn = morm_tests::target().dsn.clone();
    assert!(dsn.contains("dbname=postgres"), "{dsn}");
    dsn.replace("dbname=postgres", &format!("dbname={db}"))
}

fn standby_dsn(db: &str) -> String {
    let (host, port) = standby();
    format!("host={host} port={port} user=postgres dbname={db}")
}

async fn one(client: &Client, sql: &str) -> String {
    simple_rows(client, sql).await[0]
        .get(0)
        .unwrap_or_default()
        .to_owned()
}

/// Waits until `standby` has replayed up to `lsn`.
async fn replayed(standby: &Client, lsn: &str) {
    let sql = format!("SELECT pg_last_wal_replay_lsn() >= '{lsn}'::pg_lsn");
    wait::until(&format!("replayed up to {lsn}"), async || {
        one(standby, &sql).await == "t"
    })
    .await;
}

/// The standby's replay of everything the primary wrote so far, waited for.
async fn caught_up() {
    let primary = connect_to(&primary_dsn("postgres")).await;
    let lsn = one(&primary, "SELECT pg_current_wal_lsn()::text").await;
    let standby = connect_to(&standby_dsn("postgres")).await;
    replayed(&standby, &lsn).await;
}

/// Pauses the standby's replay, waiting until it is paused.
async fn pause() {
    let standby = connect_to(&standby_dsn("postgres")).await;
    simple_rows(&standby, "SELECT pg_wal_replay_pause()").await;
    wait::until("replay paused", async || {
        one(&standby, "SELECT pg_get_wal_replay_pause_state()").await == "paused"
    })
    .await;
}

async fn resume() {
    let standby = connect_to(&standby_dsn("postgres")).await;
    simple_rows(&standby, "SELECT pg_wal_replay_resume()").await;
}

/// One case's database, made on the primary and replayed.
struct Case {
    _serial: MutexGuard<'static, ()>,
    dir: PathBuf,
    name: String,
}

/// Makes the database `morm_sb_<name>` with [`SETUP`] and `extra`, and
/// waits for the standby to replay it. Replay is resumed first, in case an
/// earlier case stopped while it was paused.
async fn case(name: &str, extra: &str) -> Case {
    let serial = SERIAL.lock().await;
    resume().await;
    let dir = std::env::temp_dir().join(format!("morm-sb-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("morm_sb_{name}");
    let admin = connect_to(&primary_dsn("postgres")).await;
    // A prepared transaction a case that failed or was stopped left keeps
    // its database, and keeps every later connection old, in any database:
    // the lowest running xid stays at its own.
    let left = "SELECT gid, database FROM pg_prepared_xacts WHERE database LIKE 'morm\\_sb\\_%'";
    for row in simple_rows(&admin, left).await {
        let there = connect_to(&primary_dsn(row.get(1).unwrap())).await;
        let gid = row.get(0).unwrap();
        simple_rows(&there, &format!("ROLLBACK PREPARED '{gid}'")).await;
    }
    simple_rows(
        &admin,
        &format!("DROP DATABASE IF EXISTS {db} WITH (FORCE)"),
    )
    .await;
    simple_rows(&admin, &format!("CREATE DATABASE {db}")).await;
    let c = Case {
        _serial: serial,
        dir,
        name: db,
    };
    simple_rows(&c.primary().await, &format!("{SETUP}; {extra}")).await;
    caught_up().await;
    c
}

impl Case {
    async fn primary(&self) -> Client {
        connect_to(&primary_dsn(&self.name)).await
    }

    async fn standby(&self) -> Client {
        connect_to(&standby_dsn(&self.name)).await
    }

    /// Runs `sql` on the primary.
    async fn sql(&self, sql: &str) {
        simple_rows(&self.primary().await, sql).await;
    }

    /// A pool on this database: on the standby, `read_only`, its `servers`
    /// at `"auto"`, with `pool` added to `[pool]`; or with `on_primary`, a
    /// pool on the primary.
    async fn pool_on(&self, on_primary: bool, pool: &str) -> Db {
        let (host, port) = if on_primary {
            let c: tokio_postgres::Config = primary_dsn(&self.name).parse().unwrap();
            let host = match &c.get_hosts()[0] {
                tokio_postgres::config::Host::Tcp(h) => h.clone(),
                #[cfg(unix)]
                tokio_postgres::config::Host::Unix(p) => p.display().to_string(),
            };
            (
                host,
                c.get_ports().first().copied().unwrap_or(5432).to_string(),
            )
        } else {
            standby()
        };
        // A standby pool is a profile of its own, since read_only is a
        // setting of [pools.<name>].
        let (profile, name) = if on_primary {
            (format!("[pool]\n{pool}"), None)
        } else {
            (
                format!("[pool]\nmin = 1\n\n[pools.replica]\nread_only = true\n{pool}"),
                Some("replica"),
            )
        };
        let path = self.dir.join("morm.toml");
        std::fs::write(
            &path,
            format!(
                "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \
                 \"{}\"\nsslmode = \"disable\"\n\n{profile}",
                self.name
            ),
        )
        .unwrap();
        // SAFETY: every case holds SERIAL while it sets the environment.
        unsafe { std::env::set_var("MORM_CONFIG", &path) };
        match name {
            Some(name) => Db::connect_as(name).await.unwrap(),
            None => Db::connect().await.unwrap(),
        }
    }

    async fn pool(&self, pool: &str) -> Db {
        self.pool_on(false, pool).await
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        // SAFETY: as in `pool_on`.
        unsafe { std::env::remove_var("MORM_CONFIG") };
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A cached call's first column.
async fn call(db: &Db, sql: &str) -> morm::Result<String> {
    let rows = session::query(db, sql, &(), Cache::Statement).await?;
    Ok(rows.first().map(|r| text(r, 0)).unwrap_or_default())
}

/// The error is a `22P02` whose message holds `_morm_retired_`.
fn retired_22p02(e: &Error) -> bool {
    matches!(e, Error::Postgres(pg) if pg.as_db_error().is_some_and(|d| d.code().code() == "22P02"
        && d.message().contains("_morm_retired_")))
}

/// `n` calls at once on a pool on the standby, so one of `max` `n` or more
/// has at least `n` connections.
async fn at_once(c: &Case, db: &Db, n: usize) {
    let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
    let calls = futures_util::future::join_all((0..n).map(|_| session::rows(db, &sql)));
    for r in Gate::new(c.standby().await).together(n, calls).await {
        r.unwrap();
    }
}

// covers: R-0981, R-1289, T-0311
#[tokio::test]
async fn with_replay_paused_a_connection_reads_the_old_n_at_open_and_is_replaced_once_replay_brings_the_new_one()
 {
    let c = case("paused", &comment(1)).await;
    pause().await;
    c.sql(&migration(2, "00000000000000a1")).await;
    let (reads, _) = reads_logged().await;
    let db = c.pool("min = 1\nmax = 2\n").await;
    // The connection the pool opened read the old <n> at open, by the log
    // and by its word.
    let opens = db.__opens();
    assert_eq!(opens.len(), 1, "{opens:?}");
    let (first, under) = opens[0];
    assert_eq!(under.map(|u| u.0), Some(1), "{opens:?}");
    assert_eq!(reads_logged().await.0, reads + 1, "one read at open");
    // Its call of the DECLARE function answers: replay hasn't reached the
    // swap.
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    let _ = db.__runs();
    // Once replay resumes, a connection opened then reads the new <n>.
    resume().await;
    caught_up().await;
    at_once(&c, &db, 2).await;
    let opens = db.__opens();
    assert_eq!(opens.len(), 1, "{opens:?}");
    assert_eq!(opens[0].1.map(|u| u.0), Some(2), "{opens:?}");
    // The first connection's next call of the function fails with the
    // 22P02 holding _morm_retired_; its read finds the new <n>, so an epoch
    // starts under it, in which that connection is old: it's replaced and
    // the call succeeds. Both connections are given the call at once.
    let gated = &format!("SELECT f_declare('a') FROM {}", Gate::WAIT);
    let both = futures_util::future::join(call(&db, gated), call(&db, gated));
    let (a, b) = Gate::new(c.standby().await).together(2, both).await;
    assert_eq!((a.unwrap(), b.unwrap()), ("a".to_owned(), "a".to_owned()));
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 1, "{stats:?}");
    assert_eq!(stats.stale_epochs, 1, "{stats:?}");
    assert!(db.__runs().contains(&first), "the first connection ran it");
    let opens = db.__opens();
    assert_eq!(opens.len(), 1, "the replacement: {opens:?}");
    assert_eq!(opens[0].1.map(|u| u.0), Some(2), "{opens:?}");
    assert!(stats.size <= 2, "{stats:?}");
}

// covers: R-0981, T-0311
#[tokio::test]
async fn with_replay_paused_a_replacement_opened_under_the_old_n_after_the_epoch_started_answers() {
    let c = case("paused_epoch", &comment(1)).await;
    let db = c.pool("min = 1\nmax = 1\nstale_cooldown = \"60s\"\n").await;
    let _ = db.__opens();
    pause().await;
    c.sql(&migration(2, "00000000000000b1")).await;
    // Stored text holding _morm_retired_x fails on the connection opened
    // before the migration; its read finds the old <n>, an epoch starts
    // under it, and the connection is replaced. The replacement's run fails
    // the same way, which the caller gets.
    let e = call(&db, BAD).await.unwrap_err();
    assert!(retired_22p02(&e), "{e:?}");
    let stats = db.pool_stats();
    assert_eq!(
        (stats.stale_replacements, stats.stale_epochs),
        (1, 1),
        "{stats:?}"
    );
    // The replacement, opened under the old <n> after the epoch's start,
    // calls the DECLARE function, which answers.
    let opens = db.__opens();
    assert_eq!(opens.len(), 1, "{opens:?}");
    assert_eq!(opens[0].1.map(|u| u.0), Some(1), "{opens:?}");
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    assert_eq!(db.pool_stats().stale_replacements, 1);
    resume().await;
    caught_up().await;
}

// covers: R-0981, R-1289, T-0311
#[tokio::test]
async fn with_servers_one_the_pool_reads_n_only_at_its_start_and_every_read_is_the_one_statement() {
    let c = case("servers", &comment(1)).await;
    // With servers = "one": the start read on the pool's first connection,
    // and no read at open after it.
    let (before, _) = reads_logged().await;
    let db = c.pool("min = 1\nmax = 3\nservers = \"one\"\n").await;
    at_once(&c, &db, 2).await;
    at_once(&c, &db, 3).await;
    assert_eq!(db.pool_stats().size, 3);
    assert_eq!(
        reads_logged().await.0,
        before + 1,
        "servers = \"one\": the start read only"
    );
    assert!(
        db.__opens().iter().all(|(_, u)| u.is_none()),
        "no read at open"
    );
    drop(db);
    // At "auto", each of three opens reads <n>.
    let (before, _) = reads_logged().await;
    let db = c.pool("min = 1\nmax = 3\n").await;
    at_once(&c, &db, 3).await;
    assert_eq!(db.pool_stats().size, 3);
    assert_eq!(reads_logged().await.0, before + 3, "a read at each open");
    drop(db);

    // A hundred reads at a failure, on the standby and on the primary,
    // leave the primary's next xid where it was; on the standby each is
    // the one statement, by the log.
    // Autovacuum, which takes xids of its own, is off meanwhile.
    wait::set_on_server("autovacuum", "off").await;
    let primary = c.primary().await;
    let workers = "SELECT count(*) FROM pg_stat_activity WHERE backend_type = 'autovacuum worker'";
    wait::until("no autovacuum worker", async || {
        one(&primary, workers).await == "0"
    })
    .await;
    let next = "SELECT pg_snapshot_xmax(pg_current_snapshot())::text";
    let xid = one(&primary, next).await;
    let (before, _) = reads_logged().await;
    let db = c.pool("min = 1\nmax = 1\n").await;
    for _ in 0..100 {
        let e = call(&db, BAD).await.unwrap_err();
        assert!(retired_22p02(&e), "{e:?}");
    }
    let opened = 1 + db.pool_stats().stale_replacements as usize;
    assert_eq!(reads_logged().await.0, before + opened + 100);
    drop(db);
    let on_primary = c
        .pool_on(true, "min = 1\nmax = 1\nservers = \"several\"\n")
        .await;
    for _ in 0..100 {
        let e = call(&on_primary, BAD).await.unwrap_err();
        assert!(retired_22p02(&e), "{e:?}");
    }
    drop(on_primary);
    assert_eq!(one(&primary, next).await, xid, "no xid assigned");
    simple_rows(&primary, "ALTER SYSTEM RESET autovacuum").await;
    simple_rows(&primary, "SELECT pg_reload_conf()").await;
    let (_, others) = reads_logged().await;
    assert!(others.is_empty(), "only R-0981's statement: {others:?}");
}

// covers: R-0981, T-0311
#[tokio::test]
async fn a_lowering_and_a_migration_back_leave_n_but_change_xmin_so_the_connection_is_replaced() {
    let c = case("xmin", &comment(2)).await;
    let db = c.pool("min = 1\nmax = 1\nstale_cooldown = \"60s\"\n").await;
    // An epoch in force under <n> 2, so a connection opened since is old
    // only by what its server's read shows. The stopped clock keeps it in
    // force however long the replay takes.
    let clock = stop_clock(&db);
    call(&db, BAD).await.unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 1);
    let _ = db.__opens();
    let opens_before = db.pool_stats().stale_epochs;
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    let _ = db.__runs();
    pause().await;
    c.sql(&comment(1)).await;
    c.sql(&migration(2, "00000000000000c1")).await;
    resume().await;
    caught_up().await;
    // Its next call, in that epoch's last millisecond, fails with the 22P02;
    // its read finds the <n> it opened under with another xmin: it's
    // replaced and the call succeeds.
    last_ms(&clock, Duration::from_secs(60));
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 2, "{stats:?}");
    assert_eq!(
        stats.stale_epochs, opens_before,
        "the same epoch: {stats:?}"
    );
    let standby = c.standby().await;
    assert_eq!(
        one(
            &standby,
            "SELECT obj_description('_morm'::regnamespace, 'pg_namespace')"
        )
        .await,
        "morm statement generation 2"
    );
}

/// Waits until the standby sees no transaction running that took its xid
/// before the migration's, the one its comment row was written by: until
/// then every connection opened there is old, whichever transaction it is,
/// in any database. That's a case's own once it has ended, but the server's
/// own work (an autovacuum worker) and other tests take xids too, so a
/// failure names what the primary still runs.
async fn none_running_from_before_the_migration(c: &Case) {
    let (primary, standby) = (c.primary().await, c.standby().await);
    // From the primary: the standby's log counts reads of pg_description.
    let migration = one(
        &primary,
        "SELECT xmin::text FROM pg_description \
         WHERE objoid = '_morm'::regnamespace AND classoid = 'pg_namespace'::regclass",
    )
    .await;
    let sql =
        &format!("SELECT pg_snapshot_xmin(pg_current_snapshot())::text::numeric > {migration}");
    let start = std::time::Instant::now();
    while one(&standby, sql).await != "t" {
        if start.elapsed() > wait::HANG {
            let running = "SELECT coalesce(string_agg(r, '; '), 'nothing') FROM (\
                 SELECT concat_ws(' ', backend_xid, backend_type, datname, state, query) \
                 FROM pg_stat_activity WHERE backend_xid IS NOT NULL \
                 UNION ALL SELECT concat_ws(' ', transaction, 'prepared', database, gid) \
                 FROM pg_prepared_xacts) AS x(r)";
            panic!(
                "a transaction from before the migration still runs by the standby's snapshot {}; \
                 on the primary: {}",
                one(&standby, "SELECT pg_current_snapshot()::text").await,
                one(&primary, running).await
            );
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The case of a transaction on the primary that took an xid before a
/// migration and stays open, or prepared: `end` ends it.
async fn open_xid_case(c: &Case, prepared: bool) {
    if prepared {
        c.sql(&format!(
            "ALTER DATABASE {} SET idle_in_transaction_session_timeout = '1s'",
            c.name
        ))
        .await;
    }
    let holder = c.primary().await;
    let begin = "BEGIN; INSERT INTO mark VALUES (1)";
    let holder = if prepared {
        // All in one string: between two, a stall of a second would end the
        // session by that timeout.
        simple_rows(
            &holder,
            &format!("{begin}; PREPARE TRANSACTION 'morm_sb_open'"),
        )
        .await;
        None
    } else {
        simple_rows(&holder, begin).await;
        Some(holder)
    };
    c.sql(&migration(2, "00000000000000d1")).await;
    caught_up().await;
    if prepared {
        // Its session is gone, and idle_in_transaction_session_timeout
        // doesn't end a prepared transaction.
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
    let db = c.pool("min = 1\nmax = 1\nstale_cooldown = \"60s\"\n").await;
    // One epoch throughout, on the stopped clock, so only the reads make a
    // connection old.
    let clock = stop_clock(&db);
    // Opened after the standby replayed the migration, with that
    // transaction still running: replaced at its first failure, and so is
    // its replacement.
    let e = call(&db, BAD).await.unwrap_err();
    assert!(retired_22p02(&e), "{e:?}");
    assert_eq!(db.pool_stats().stale_replacements, 1);
    let e = call(&db, BAD).await.unwrap_err();
    assert!(retired_22p02(&e), "{e:?}");
    assert_eq!(db.pool_stats().stale_replacements, 2, "its replacement too");
    // Ended, and its end replayed.
    match &holder {
        Some(holder) => drop(simple_rows(holder, "COMMIT").await),
        None => c.sql("COMMIT PREPARED 'morm_sb_open'").await,
    }
    caught_up().await;
    none_running_from_before_the_migration(c).await;
    // The connection now open was opened before that end: replaced at its
    // failure, by a connection opened after it, which makes its failure's
    // read and keeps its connection.
    call(&db, BAD).await.unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 3);
    let _ = db.__runs();
    let (reads, _) = reads_logged().await;
    last_ms(&clock, Duration::from_secs(60));
    for _ in 0..3 {
        let e = call(&db, BAD).await.unwrap_err();
        assert!(retired_22p02(&e), "{e:?}");
    }
    assert_eq!(db.pool_stats().stale_replacements, 3, "kept");
    let runs = db.__runs();
    assert!(runs.windows(2).all(|w| w[0] == w[1]), "{runs:?}");
    assert_eq!(reads_logged().await.0, reads + 3, "each failure's read");
}

// covers: R-0981, T-0311
#[tokio::test]
async fn a_transaction_open_across_a_migration_makes_a_connection_opened_after_it_old_until_it_ends()
 {
    let c = case("open_xid", &comment(1)).await;
    open_xid_case(&c, false).await;
}

// covers: R-0981, T-0311
#[tokio::test]
async fn a_prepared_transaction_across_a_migration_makes_a_connection_opened_after_it_old_until_committed()
 {
    let c = case("prepared_xid", &comment(1)).await;
    open_xid_case(&c, true).await;
}

/// In a database with no `_morm` comment: `undo` removes the comment row a
/// migration wrote, by `DROP SCHEMA` or `COMMENT ... IS NULL`.
async fn no_comment_case(name: &str, undo: &str) {
    let c = case(name, "SELECT 1").await;
    let db = c.pool("min = 1\nmax = 1\nstale_cooldown = \"60s\"\n").await;
    let _ = db.__opens();
    // A failure on stored text: an epoch starts and the connection is
    // replaced. The stopped clock keeps that epoch in force, so the
    // replacement is old only by what its server's read shows.
    let clock = stop_clock(&db);
    let e = call(&db, BAD).await.unwrap_err();
    assert!(retired_22p02(&e), "{e:?}");
    assert_eq!(db.pool_stats().stale_replacements, 1);
    // The replacement, opened with no comment row after the epoch's start,
    // calls the DECLARE function, which answers.
    let opens = db.__opens();
    assert_eq!(opens.len(), 1, "{opens:?}");
    assert_eq!(opens[0].1.map(|u| (u.0, u.1)), Some((0, None)), "{opens:?}");
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    // A migration, then the comment row removed by hand, replayed: its next
    // call fails with the 22P02, its read finds no row, as at its open, and
    // a next xid above its C: it's replaced and the call succeeds, in the
    // epoch's last millisecond.
    c.sql(&migration(2, "00000000000000e1")).await;
    c.sql(undo).await;
    caught_up().await;
    last_ms(&clock, Duration::from_secs(60));
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 2, "{undo}");
    assert_eq!(stats.stale_epochs, 1, "{undo}: the same epoch: {stats:?}");
}

// covers: R-0981, T-0311
#[tokio::test]
async fn with_no_comment_row_a_migration_and_drop_schema_morm_still_replace_the_connection() {
    no_comment_case("drop_schema", "DROP SCHEMA _morm CASCADE").await;
}

// covers: R-0981, T-0311
#[tokio::test]
async fn with_no_comment_row_a_migration_and_comment_is_null_still_replace_the_connection() {
    no_comment_case("comment_null", "COMMENT ON SCHEMA _morm IS NULL").await;
}

// covers: R-0981, T-0311
#[tokio::test]
async fn after_xid_wraparound_a_lowering_and_a_migration_back_with_the_same_32_bits_still_replace_the_connection()
 {
    // `.github/scripts/wrapped_cluster.sh`'s primary and standby, whose xid
    // counter pg_resetwal moved round: the primary's next xid is E - 1,
    // E = 2^32 + X, X the comment's xmin.
    let wrapped = std::env::var("MORM_TEST_WRAPPED").expect(
        "MORM_TEST_WRAPPED must be the wrapped primary's and standby's host:port, comma-separated",
    );
    let (p, s) = wrapped.split_once(',').expect("primary,standby");
    let dsn = |hp: &str| {
        let (host, port) = hp.rsplit_once(':').expect("host:port");
        format!("host={host} port={port} user=postgres dbname=wrap")
    };
    let _serial = SERIAL.lock().await;
    let primary = connect_to(&dsn(p)).await;
    let x: u64 = one(
        &primary,
        "SELECT xmin::text FROM pg_description WHERE objoid = '_morm'::regnamespace \
         AND classoid = 'pg_namespace'::regclass",
    )
    .await
    .parse()
    .unwrap();
    let e = (1_u64 << 32) + x;
    let next = "SELECT pg_snapshot_xmax(pg_current_snapshot())::text";
    assert_eq!(
        one(&primary, next).await,
        (e - 1).to_string(),
        "the primary's next xid must be E - 1 (wrapped_cluster.sh), and nothing may have taken an xid since"
    );
    let dir = std::env::temp_dir().join(format!("morm-sb-wrapped-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (host, port) = s.rsplit_once(':').expect("host:port");
    let path = dir.join("morm.toml");
    std::fs::write(
        &path,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \
             \"wrap\"\nsslmode = \"disable\"\n\n[pool]\nmin = 1\n\n[pools.replica]\nread_only = \
             true\nmin = 1\nmax = 1\nstale_cooldown = \"60s\"\n"
        ),
    )
    .unwrap();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    let db = Db::connect_as("replica").await.unwrap();
    unsafe { std::env::remove_var("MORM_CONFIG") };
    let _ = std::fs::remove_dir_all(&dir);
    // An epoch in force under <n> 2, by a failure on stored text, so the
    // replacement opened since is old only by what its server's read shows.
    // The stopped clock keeps it in force however long the replay takes.
    let clock = stop_clock(&db);
    let err = call(&db, BAD).await.unwrap_err();
    assert!(retired_22p02(&err), "{err:?}");
    assert_eq!(db.pool_stats().stale_replacements, 1);
    // The replacement opened under <n> 2, the comment's 32-bit xmin X, and
    // C = E, the first full xid at or after its lowest running xid, E - 1,
    // whose low 32 bits are X.
    let opens = db.__opens();
    let under = opens.last().and_then(|o| o.1);
    assert_eq!(under, Some((2, Some(x as u32), e)), "{opens:?}");
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    // A lowering by hand takes E - 1, and a migration back takes E, so its
    // comment row has the 32 bits the connection opened under.
    simple_rows(&primary, &comment(1)).await;
    simple_rows(&primary, &migration(2, "00000000000000f1")).await;
    assert_eq!(
        one(
            &primary,
            "SELECT xmin::text FROM pg_description WHERE objoid = '_morm'::regnamespace \
             AND classoid = 'pg_namespace'::regclass"
        )
        .await,
        x.to_string(),
        "the migration back wrote the same 32-bit xmin"
    );
    let standby = connect_to(&dsn(s)).await;
    let lsn = one(&primary, "SELECT pg_current_wal_lsn()::text").await;
    replayed(&standby, &lsn).await;
    // Its read finds the <n> and xmin it opened under and a next xid above
    // its C: it's replaced and the call succeeds, in the epoch's last
    // millisecond.
    last_ms(&clock, Duration::from_secs(60));
    assert_eq!(call(&db, DECLARE).await.unwrap(), "a");
    let stats = db.pool_stats();
    assert_eq!(stats.stale_replacements, 2, "{stats:?}");
    assert_eq!(stats.stale_epochs, 1, "the same epoch: {stats:?}");
}
