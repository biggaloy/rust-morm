//! Step 12 on a real server: `db.hold()`, its release on every exit path,
//! `on_connect` and `listen` after a lost connection, `max_holds`, the
//! pool side of `db.close()`, and what `pooler = "transaction"` refuses.
//!
//! The end-to-end check: a held connection is released on every exit path
//! and is never reused (`a_held_connection_is_released_on_every_exit_path`,
//! `a_released_connection_is_closed_never_reused_and_its_slot_is_free_at_once`).
//!
//! Statements run on a held connection through `Conn::run`, the internal
//! query entry point every public one builds on; on the pool, through a
//! connection checked out for one statement, as step 11's tests do.
//!
//! These tests write `morm.toml`, set `MORM_*` variables, restart the target
//! server and count connections on it, so each holds one lock for its whole
//! run.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use morm::{Conn, Db, Error, Held, Query, RowSink};
use morm_core::warn::Capture;
use morm_tests::session;
use morm_tests::{connect, endpoints, restart_server, simple_rows};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::{Client, Row};

static SERIAL: Mutex<()> = Mutex::const_new(());

const VARS: &[&str] = &[
    "MORM_CONFIG",
    "MORM_POOL",
    "DATABASE_URL",
    "MORM_POOL_MIN",
    "MORM_POOL_MAX",
    "MORM_POOL_PROCESSES",
    "MORM_SERVER_CORES",
];

/// One test's hold on the process environment and the server.
struct Scene {
    _serial: MutexGuard<'static, ()>,
    dir: PathBuf,
    config: Option<PathBuf>,
}

async fn scene() -> Scene {
    let serial = SERIAL.lock().await;
    let dir = std::env::temp_dir().join(format!("morm-hold-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for var in VARS {
        // SAFETY: every test in this binary holds SERIAL while it reads or
        // writes the environment.
        unsafe { std::env::remove_var(var) };
    }
    Scene {
        _serial: serial,
        dir,
        config: None,
    }
}

impl Scene {
    /// Writes `text` as the config file and points `MORM_CONFIG` at it.
    fn file(&mut self, text: &str) {
        let path = self.dir.join("morm.toml");
        std::fs::write(&path, text).unwrap();
        // SAFETY: as in `scene`.
        unsafe { std::env::set_var("MORM_CONFIG", &path) };
        self.config = Some(path);
    }

    /// Opens a pool on `[database]` over the target's socket, then `rest`.
    async fn db(&mut self, rest: &str) -> Db {
        self.file(&database(&socket(), rest));
        Db::connect().await.unwrap()
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        // SAFETY: as in `scene`.
        unsafe { std::env::remove_var("MORM_CONFIG") };
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `host` and `port` of the target server over its socket.
fn socket() -> (String, u16) {
    let e = endpoints();
    (e.socket.0.display().to_string(), e.socket.1)
}

/// `host` and `port` of the target server over TCP.
fn tcp() -> (String, u16) {
    let e = endpoints();
    e.tcp.clone()
}

fn database((host, port): &(String, u16), rest: &str) -> String {
    format!(
        "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"{}\"\nname = \
         \"postgres\"\nsslmode = \"disable\"\n\n[pool]\nmin = 1\n{rest}",
        endpoints().user
    )
}

/// Collects the rows a statement returns.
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

/// Runs `sql`, with no parameters, on `conn` through the internal entry
/// point.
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

/// The first column of the first row, as text.
async fn text(conn: &impl Conn, sql: &str) -> String {
    exec(conn, &format!("SELECT ({sql})::text")).await.unwrap()[0].get(0)
}

async fn pid(conn: &impl Conn) -> i32 {
    exec(conn, "SELECT pg_backend_pid()").await.unwrap()[0].get(0)
}

/// A pooled connection's backend pid.
async fn pooled_pid(db: &Db) -> i32 {
    session::pid(db).await
}

async fn one(client: &Client, sql: &str) -> String {
    simple_rows(client, sql).await[0]
        .get(0)
        .unwrap_or("")
        .to_owned()
}

/// Whether backend `pid` is still on the server.
async fn alive(admin: &Client, pid: i32) -> bool {
    one(
        admin,
        &format!("SELECT count(*) FROM pg_stat_activity WHERE pid = {pid}"),
    )
    .await
        == "1"
}

/// Waits up to `limit` for backend `pid` to be gone from the server and
/// advisory lock `key` to be free.
async fn gone(admin: &Client, pid: i32, key: i64, limit: Duration) {
    let start = Instant::now();
    loop {
        let held = one(
            admin,
            &format!(
                "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND objid = {key} \
                 AND granted"
            ),
        )
        .await;
        if !alive(admin, pid).await && held == "0" {
            return;
        }
        assert!(
            start.elapsed() < limit,
            "backend {pid} or its lock {key} still there after {limit:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Takes a hold that holds advisory lock `key`: its backend pid.
async fn holding_lock(held: &Held, key: i64) -> i32 {
    exec(held, &format!("SELECT pg_advisory_lock({key})"))
        .await
        .unwrap();
    pid(held).await
}

// ---------------------------------------------------------------------------
// The end-to-end check.

/// An error a function returns with `?` while it holds a connection.
async fn early_return(db: &Db, key: i64, pid: &mut i32) -> morm::Result<()> {
    let held = db.hold().await?;
    *pid = holding_lock(&held, key).await;
    exec(&held, "SELECT 1/0").await?;
    unreachable!("the statement fails, and ? returns");
}

// covers: T-0045, R-0691, R-0692, R-0693, R-0694, R-0689
#[tokio::test]
async fn a_held_connection_is_released_on_every_exit_path() {
    let mut s = scene().await;
    let db = s.db("max = 8\n").await;
    let admin = connect().await;
    let release_now = Duration::from_secs(5);

    // db.release(held)
    let held = db.hold().await.unwrap();
    let pid = holding_lock(&held, 1201).await;
    assert_eq!(db.pool_stats().holds.len(), 1);
    db.release(held).await;
    assert!(db.pool_stats().holds.is_empty());
    gone(&admin, pid, 1201, release_now).await;

    // held.release()
    let held = db.hold().await.unwrap();
    let pid = holding_lock(&held, 1202).await;
    held.release().await;
    gone(&admin, pid, 1202, release_now).await;

    // Forgotten: dropped at the end of its scope.
    let pid = {
        let held = db.hold().await.unwrap();
        holding_lock(&held, 1203).await
    };
    assert!(db.pool_stats().holds.is_empty());
    gone(&admin, pid, 1203, release_now).await;

    // An early return through `?`.
    let mut pid = 0;
    let Err(Error::Postgres(e)) = early_return(&db, 1204, &mut pid).await else {
        panic!("the division by zero comes back");
    };
    assert_eq!(e.code().unwrap().code(), "22012");
    assert!(db.pool_stats().holds.is_empty());
    gone(&admin, pid, 1204, release_now).await;

    // A panic in a task, with panic = "unwind".
    let db = std::sync::Arc::new(db);
    let (tx, rx) = tokio::sync::oneshot::channel();
    let task = tokio::spawn({
        let db = std::sync::Arc::clone(&db);
        async move {
            let held = db.hold().await.unwrap();
            tx.send(holding_lock(&held, 1205).await).unwrap();
            panic!("a handler panics while it holds a connection");
        }
    });
    let pid = rx.await.unwrap();
    assert!(task.await.unwrap_err().is_panic());
    assert!(db.pool_stats().holds.is_empty());
    gone(&admin, pid, 1205, release_now).await;

    // A task cancelled while a statement runs on its hold: a cancel request
    // stops the statement, and the connection closes.
    let (tx, rx) = tokio::sync::oneshot::channel();
    let task = tokio::spawn({
        let db = std::sync::Arc::clone(&db);
        async move {
            let held = db.hold().await.unwrap();
            tx.send(holding_lock(&held, 1206).await).unwrap();
            exec(&held, "SELECT pg_sleep(60)").await.unwrap();
        }
    });
    let pid = rx.await.unwrap();
    // Until the statement is running.
    let start = Instant::now();
    while one(
        &admin,
        &format!("SELECT count(*) FROM pg_stat_activity WHERE pid = {pid} AND state = 'active'"),
    )
    .await
        != "1"
    {
        assert!(start.elapsed() < release_now, "the sleep never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    gone(&admin, pid, 1206, release_now).await;
    assert!(db.pool_stats().holds.is_empty());
}

// covers: R-0698, R-0690
#[tokio::test]
async fn a_released_connection_is_closed_never_reused_and_its_slot_is_free_at_once() {
    let mut s = scene().await;
    let db = s
        .db("max = 2\nmax_holds = 2\nwait_timeout = \"300ms\"\n")
        .await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    let held_pid = pid(&held).await;
    // Session state: a SET value, a temp table, LISTEN and an advisory lock.
    exec(&held, "SET work_mem = '7MB'").await.unwrap();
    exec(&held, "CREATE TEMP TABLE held_scratch (n int)")
        .await
        .unwrap();
    held.listen("held_orders").await.unwrap();
    exec(&held, "SELECT pg_advisory_lock(1210)").await.unwrap();
    // Holds count against max: with one held and one busy with a statement,
    // the pool is full.
    let sleeping = session::rows(&db, "SELECT pg_sleep(1.5)");
    let checks = async {
        let start = Instant::now();
        while db.pool_stats().size < 2 {
            assert!(start.elapsed() < Duration::from_secs(5));
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(matches!(
            session::rows(&db, "SELECT 1").await,
            Err(Error::PoolBusy)
        ));
        assert_eq!(db.pool_stats().size, 2);
        held.release().await;
        // The slot is free at once: the pool has one connection less, and a
        // checkout gets a new one without waiting.
        assert_eq!(db.pool_stats().size, 1);
        let start = Instant::now();
        let next = pooled_pid(&db).await;
        assert!(start.elapsed() < Duration::from_millis(250));
        assert_ne!(next, held_pid);
    };
    let (slept, ()) = tokio::join!(sleeping, checks);
    slept.unwrap();
    gone(&admin, held_pid, 1210, Duration::from_secs(5)).await;
    // Never reused: no connection the pool hands out is that session, and
    // none carries its state: two statements at once, on both connections.
    let rows = futures_util::future::join_all((0..2).map(|_| {
        session::rows(
            &db,
            "SELECT pg_backend_pid(), current_setting('work_mem'), \
             (SELECT count(*) FROM pg_listening_channels()), \
             to_regclass('pg_temp.held_scratch')::text FROM pg_sleep(0.2)",
        )
    }))
    .await;
    for rows in rows {
        let row = &rows.unwrap()[0];
        assert_ne!(row.get::<_, i32>(0), held_pid);
        assert_ne!(row.get::<_, String>(1), "7MB");
        assert_eq!(row.get::<_, i64>(2), 0);
        assert_eq!(row.get::<_, Option<String>>(3), None);
    }
}

// covers: R-0690
#[tokio::test]
async fn no_limit_or_idle_rule_touches_a_held_connection() {
    let mut s = scene().await;
    let db = s
        .db(
            "max = 4\nmax_queries = 2\nmax_lifetime = \"300ms\"\nidle_timeout = \
             \"100ms\"\nlast_idle_timeout = \"200ms\"\n",
        )
        .await;
    let held = db.hold().await.unwrap();
    let first = pid(&held).await;
    // Many more queries than max_queries, past max_lifetime, idle past both
    // idle timeouts.
    for _ in 0..10 {
        assert_eq!(pid(&held).await, first);
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(pid(&held).await, first);
    assert_eq!(db.pool_stats().holds.len(), 1);
    held.release().await;
}

// covers: T-0055, R-0450, R-0690
#[tokio::test]
async fn max_holds_caps_holds_at_a_quarter_of_max_by_default() {
    let mut s = scene().await;
    // A quarter of max: 8 / 4 = 2.
    let db = s.db("max = 8\n").await;
    let a = db.hold().await.unwrap();
    let b = db.hold_options().hold().await.unwrap();
    let start = Instant::now();
    assert!(matches!(db.hold().await, Err(Error::PoolBusy)));
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "refused at once, not after a wait"
    );
    // Queries still get connections.
    pooled_pid(&db).await;
    a.release().await;
    let c = db.hold().await.unwrap();
    drop((b, c));
    drop(db);
    // At least 1, below 4.
    let db = s.db("max = 3\n").await;
    let a = db.hold().await.unwrap();
    assert!(matches!(db.hold().await, Err(Error::PoolBusy)));
    drop((a, db));
    // Set explicitly, and counted against max: with every slot held, a query
    // waits wait_timeout, then PoolBusy.
    let db = s
        .db("max = 3\nmax_holds = 3\nwait_timeout = \"200ms\"\n")
        .await;
    let held: Vec<Held> = vec![
        db.hold().await.unwrap(),
        db.hold().await.unwrap(),
        db.hold().await.unwrap(),
    ];
    assert!(matches!(db.hold().await, Err(Error::PoolBusy)));
    assert!(matches!(
        session::rows(&db, "SELECT 1").await,
        Err(Error::PoolBusy)
    ));
    drop(held);
    session::rows(&db, "SELECT 1").await.unwrap();
}

// covers: T-0046, R-0697
#[tokio::test]
async fn a_lost_held_connection_returns_connection_lost_and_frees_its_slot() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    let first = pid(&held).await;
    let size = db.pool_stats().size;
    one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
    while alive(&admin, first).await {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let Err(Error::ConnectionLost { recovery_conflict }) = exec(&held, "SELECT 1").await else {
        panic!("the next use of a terminated hold is ConnectionLost");
    };
    assert!(!recovery_conflict, "an admin's termination, not a conflict");
    // The slot is freed; the hold still counts.
    assert_eq!(db.pool_stats().size, size - 1);
    assert_eq!(db.pool_stats().holds.len(), 1);
    // The use after opens a new session.
    assert_ne!(pid(&held).await, first);
    held.release().await;

    // A Postgres restart ends every session.
    let held = db.hold().await.unwrap();
    pid(&held).await;
    restart_server();
    let Err(Error::ConnectionLost {
        recovery_conflict: false,
    }) = exec(&held, "SELECT 1").await
    else {
        panic!("a hold across a restart is ConnectionLost");
    };
    // Once the server is back, the next use opens a new session. Until then,
    // as a service container's Postgres still starts, it fails to connect.
    let start = Instant::now();
    while let Err(e) = exec(&held, "SELECT 1").await {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "no new session after the restart: {e}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    held.release().await;
}

// covers: R-0699, R-0689
#[tokio::test]
async fn on_connect_and_listen_are_applied_again_after_a_lost_connection() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&runs);
    let held = db
        .hold_options()
        .on_connect(move |held| {
            let counted = std::sync::Arc::clone(&counted);
            Box::pin(async move {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                exec(held, "SET work_mem = '9MB'").await?;
                Ok(())
            })
        })
        .hold()
        .await
        .unwrap();
    assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(text(&held, "current_setting('work_mem')").await, "9MB");
    held.listen("orders").await.unwrap();
    held.listen("Order \"Events\"").await.unwrap();
    let channels = "(SELECT string_agg(c, ',' ORDER BY c) FROM pg_listening_channels() c)";
    assert_eq!(text(&held, channels).await, "Order \"Events\",orders");
    let first = pid(&held).await;
    one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
    while alive(&admin, first).await {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(matches!(
        exec(&held, "SELECT 1").await,
        Err(Error::ConnectionLost { .. })
    ));
    // A new session, with on_connect's state and the channels back.
    assert_ne!(pid(&held).await, first);
    assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(text(&held, "current_setting('work_mem')").await, "9MB");
    assert_eq!(text(&held, channels).await, "Order \"Events\",orders");
    held.release().await;

    // An on_connect error is returned from .hold(), and its connection is
    // closed.
    let before = db.pool_stats().size;
    let refused = db
        .hold_options()
        .on_connect(|held| Box::pin(async move { exec(held, "SELECT 1/0").await.map(drop) }))
        .hold()
        .await;
    assert!(matches!(refused, Err(Error::Postgres(_))));
    assert!(db.pool_stats().holds.is_empty());
    assert!(db.pool_stats().size <= before);
}

// covers: R-0700
#[tokio::test]
async fn pool_stats_lists_each_hold_with_its_age_and_where_it_was_made_and_old_ones_warn() {
    let mut s = scene().await;
    let db = s.db("max = 8\nhold_warn_after = \"150ms\"\n").await;
    let capture = Capture::start();
    let (first, line) = (db.hold().await.unwrap(), line!());
    tokio::time::sleep(Duration::from_millis(30)).await;
    let (second, second_line) = (db.hold_options().hold().await.unwrap(), line!());
    let holds = db.pool_stats().holds;
    assert_eq!(holds.len(), 2);
    // Oldest first, each with the file and line that took it.
    assert!(holds[0].age > holds[1].age);
    assert!(holds[1].age < Duration::from_millis(150));
    assert_eq!(
        (holds[0].created_at.file(), holds[0].created_at.line()),
        (file!(), line)
    );
    assert_eq!(holds[1].created_at.line(), second_line);
    second.release().await;
    // Past hold_warn_after: one warning, naming where it was taken. It only
    // warns: the hold still works.
    tokio::time::sleep(Duration::from_millis(400)).await;
    pid(&first).await;
    let warnings = capture.finish();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains(&format!("taken at {}:{line}:", file!())),
        "{warnings:?}"
    );
    assert!(warnings[0].contains("hold_warn_after"), "{warnings:?}");
    first.release().await;
    assert!(db.pool_stats().holds.is_empty());
}

// covers: R-0696
#[tokio::test]
async fn a_hold_over_tcp_has_the_server_keep_tcp_keepalives_of_about_a_minute() {
    let mut s = scene().await;
    s.file(&database(&tcp(), "max = 4\n"));
    let db = Db::connect().await.unwrap();
    let held = db.hold().await.unwrap();
    assert_eq!(
        text(&held, "current_setting('tcp_keepalives_idle')").await,
        "20"
    );
    assert_eq!(
        text(&held, "current_setting('tcp_keepalives_interval')").await,
        "10"
    );
    assert_eq!(
        text(&held, "current_setting('tcp_keepalives_count')").await,
        "4"
    );
    // Keepalives stop while a send waits for an acknowledgement, as a
    // notification to a dead client does; the user timeout bounds that.
    assert_eq!(
        text(&held, "current_setting('tcp_user_timeout')").await,
        "60000"
    );
    held.release().await;
}

/// What the crash tests run in a child process: a hold that takes advisory
/// lock `MORM_TEST_HOLD_CHILD`'s key, prints its backend pid, then waits to
/// be killed, or aborts as `panic = "abort"` does. Without the variable,
/// nothing.
#[tokio::test]
async fn child_process_for_the_crash_tests() {
    let Ok(how) = std::env::var("MORM_TEST_HOLD_CHILD") else {
        return;
    };
    let db = Db::connect().await.unwrap();
    let held = db.hold().await.unwrap();
    let key: i64 = std::env::var("MORM_TEST_HOLD_KEY")
        .unwrap()
        .parse()
        .unwrap();
    let pid = holding_lock(&held, key).await;
    println!("PID {pid}");
    use std::io::Write as _;
    std::io::stdout().flush().unwrap();
    if how == "abort" {
        std::process::abort();
    }
    tokio::time::sleep(Duration::from_secs(600)).await;
}

// covers: R-0695
#[tokio::test]
async fn a_crashed_process_s_hold_is_ended_by_the_server_and_its_locks_released() {
    let mut s = scene().await;
    s.file(&database(&socket(), "max = 4\n"));
    let admin = connect().await;
    for (how, key) in [("kill", 1220_i64), ("abort", 1221)] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "child_process_for_the_crash_tests",
                "--nocapture",
            ])
            .env("MORM_TEST_HOLD_CHILD", how)
            .env("MORM_TEST_HOLD_KEY", key.to_string())
            .env("MORM_CONFIG", s.config.as_ref().unwrap())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let pid: i32 = tokio::task::spawn_blocking(move || {
            use std::io::BufRead as _;
            std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
                .find_map(|line| line.strip_prefix("PID ").map(|p| p.parse().unwrap()))
                .expect("the child prints its hold's pid")
        })
        .await
        .unwrap();
        assert!(alive(&admin, pid).await);
        if how == "kill" {
            // kill -9: SIGKILL, nothing runs in the process.
            child.kill().unwrap();
        }
        let status = child.wait().unwrap();
        assert!(!status.success(), "{how}: {status}");
        gone(&admin, pid, key, Duration::from_secs(10)).await;
    }
}

// covers: R-0673, R-0669
#[tokio::test]
async fn behind_a_pooler_db_hold_returns_pooler_mode() {
    let mut s = scene().await;
    // pooler = "transaction" says PgBouncer is there; morm takes its word.
    let db = s.db("max = 4\n").await;
    drop(db);
    s.file(&format!(
        "{}max = 4\n",
        database(&socket(), "").replace("[pool]", "pooler = \"transaction\"\n\n[pool]")
    ));
    let db = Db::connect().await.unwrap();
    for refused in [db.hold().await, db.hold_options().hold().await] {
        let Err(Error::PoolerMode { feature }) = refused else {
            panic!("a hold behind a pooler is PoolerMode");
        };
        assert_eq!(feature, "db.hold()");
    }
    assert!(db.pool_stats().holds.is_empty());
}

// covers: R-0675, R-0669
#[tokio::test]
async fn behind_a_pooler_the_startup_adjustment_is_skipped_and_max_must_be_set() {
    let mut s = scene().await;
    let behind = |rest: &str| {
        database(&socket(), rest).replace("[pool]", "pooler = \"transaction\"\n\n[pool]")
    };
    s.file(&behind(""));
    let Err(Error::Config { message }) = Db::connect().await else {
        panic!("max = \"auto\" behind a pooler is refused");
    };
    assert!(message.contains("max can't be \"auto\""), "{message}");
    // A max far past what max_connections allows isn't lowered to it, and
    // no warning says so: PgBouncer's pool size is the limit.
    s.file(&behind("max = 100000\n"));
    let capture = Capture::start();
    let db = Db::connect().await.unwrap();
    assert_eq!(db.__limits(), (1, 100_000));
    assert_eq!(capture.finish(), Vec::<String>::new());
    // Set in code, the same.
    s.file(&behind(""));
    let db = Db::options().max(50_000).connect().await.unwrap();
    assert_eq!(db.__limits().1, 50_000);
}

// covers: R-0702
#[tokio::test]
async fn several_processes_share_one_budget_through_processes() {
    let mut s = scene().await;
    let admin = connect().await;
    let max_connections: u32 = one(&admin, "SHOW max_connections").await.parse().unwrap();
    let reserved: u32 = one(
        &admin,
        "SELECT current_setting('superuser_reserved_connections')::int + \
         coalesce(current_setting('reserved_connections', true), '0')::int",
    )
    .await
    .parse()
    .unwrap();
    let db = s.db("max = 100000\nprocesses = 1\n").await;
    let one_process = db.__limits().1;
    drop(db);
    let db = s.db("max = 100000\nprocesses = 3\n").await;
    let three = db.__limits().1;
    assert_eq!(one_process, max_connections - reserved - 5);
    assert_eq!(three, (max_connections - reserved - 5) / 3);
}

// The pool side of db.close().
// covers: R-1304
#[tokio::test]
async fn close_stops_checkouts_waits_for_holds_then_closes_every_connection() {
    let mut s = scene().await;
    let db = s.db("max = 4\nshutdown_timeout = \"300ms\"\n").await;
    let admin = connect().await;
    // A hold released during the wait: close returns once it's back. The
    // release frees the slot at once, then waits for the server to close
    // the connection, so the time taken is when the release starts (fix
    // round 3, S14-22).
    let held = db.hold().await.unwrap();
    let (released, close) = tokio::join!(
        async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let at = Instant::now();
            held.release().await;
            at
        },
        async {
            db.close().await;
            Instant::now()
        }
    );
    assert!(close >= released);
    assert!(matches!(db.hold().await, Err(Error::PoolClosed)));
    assert!(matches!(
        session::rows(&db, "SELECT 1").await,
        Err(Error::PoolClosed)
    ));
    drop(db);

    // A hold still open when shutdown_timeout runs out is closed.
    let db = s.db("max = 4\nshutdown_timeout = \"300ms\"\n").await;
    let held = db.hold().await.unwrap();
    let pid = holding_lock(&held, 1230).await;
    let start = Instant::now();
    db.close().await;
    assert!(start.elapsed() >= Duration::from_millis(300));
    gone(&admin, pid, 1230, Duration::from_secs(5)).await;
    assert!(matches!(
        exec(&held, "SELECT 1").await,
        Err(Error::ConnectionLost { .. })
    ));
    // Its next use can't take another: the pool is closed, which isn't
    // PoolBusy, so nothing retries it.
    assert!(matches!(
        exec(&held, "SELECT 1").await,
        Err(Error::PoolClosed)
    ));
    db.close().await;
}

// ---------------------------------------------------------------------------
// A hold's setup against a dropped future or a failed statement (review 1's
// S12-1 and S12-2).

/// A hold whose `on_connect` sets `work_mem` to 9MB.
async fn hold_with_work_mem(db: &Db) -> Held {
    db.hold_options()
        .on_connect(|held| {
            Box::pin(async move { exec(held, "SET work_mem = '9MB'").await.map(drop) })
        })
        .hold()
        .await
        .unwrap()
}

/// Ends `held`'s session from the server and waits until its next use
/// returns `ConnectionLost`.
async fn lose(admin: &Client, held: &Held) {
    let pid = pid(held).await;
    one(admin, &format!("SELECT pg_terminate_backend({pid})")).await;
    while alive(admin, pid).await {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(matches!(
        exec(held, "SELECT 1").await,
        Err(Error::ConnectionLost { .. })
    ));
}

/// Checks out `n` connections from the pool at once, so every one it has is
/// among them, and asserts none carries a hold's session state: on_connect's
/// `work_mem`, a `LISTEN`, the server keepalive or user timeout a hold over
/// TCP sets, or a failed transaction.
async fn pool_is_clean(db: &Db, n: usize, context: &str) {
    // n statements at once, each holding its connection a while, so every
    // connection the pool has runs one.
    let all = futures_util::future::join_all((0..n).map(|_| {
        session::rows(
            db,
            "SELECT current_setting('work_mem'), \
             (SELECT count(*) FROM pg_listening_channels())::int, \
             current_setting('tcp_keepalives_idle'), \
             current_setting('tcp_user_timeout') FROM pg_sleep(0.2)",
        )
    }))
    .await;
    for rows in all {
        let rows = rows.unwrap_or_else(|e| panic!("{context}: {e}"));
        let row = &rows[0];
        assert_ne!(
            row.get::<_, String>(0),
            "9MB",
            "{context}: on_connect's SET"
        );
        assert_eq!(row.get::<_, i32>(1), 0, "{context}: a hold's LISTEN");
        assert_ne!(
            row.get::<_, String>(2),
            "20",
            "{context}: a hold's keepalive"
        );
        assert_ne!(
            row.get::<_, String>(3),
            "60000",
            "{context}: a hold's user timeout"
        );
    }
}

const CHANNELS: usize = 20;

/// How many channels the hold's session listens on, and its `work_mem`.
async fn session_state(held: &Held) -> (String, String) {
    (
        text(held, "(SELECT count(*) FROM pg_listening_channels())").await,
        text(held, "current_setting('work_mem')").await,
    )
}

// covers: R-0699, R-0698
#[tokio::test]
async fn a_reconnect_cut_off_part_way_never_leaves_a_half_set_up_session() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = hold_with_work_mem(&db).await;
    for i in 0..CHANNELS {
        held.listen(&format!("ch{i}")).await.unwrap();
    }
    // How long a whole reconnect takes here: on_connect and 20 LISTENs.
    lose(&admin, &held).await;
    let start = Instant::now();
    pid(&held).await;
    let whole = start.elapsed();
    let full = (CHANNELS.to_string(), "9MB".to_owned());
    // Cut a reconnecting use off at delays from 0 to past the whole
    // reconnect, so some land in each of its awaits: the pool's checkout,
    // on_connect's SET and each LISTEN.
    for step in 0..=48_u32 {
        let delay = whole * step / 40;
        lose(&admin, &held).await;
        let cut = tokio::time::timeout(delay, exec(&held, "SELECT 1")).await;
        if let Ok(result) = cut {
            result.unwrap();
        }
        // Whatever the cut left, the next use runs on a session set up
        // whole, opening one first if it must; never on a part.
        assert_eq!(session_state(&held).await, full, "cut after {delay:?}");
        assert_eq!(db.pool_stats().holds.len(), 1);
        pool_is_clean(&db, 3, &format!("cut after {delay:?}")).await;
    }
    // Two uses reconnecting at once, one cut off: the other waits for the
    // reconnect and runs on a whole session.
    for step in 0..=12_u32 {
        let delay = whole * step / 10;
        lose(&admin, &held).await;
        let (_, other) = tokio::join!(
            tokio::time::timeout(delay, exec(&held, "SELECT 1")),
            session_state(&held)
        );
        assert_eq!(other, full, "beside a use cut after {delay:?}");
    }
    held.release().await;
    pool_is_clean(&db, 4, "after release").await;
}

// covers: R-0699, R-0698
#[tokio::test]
async fn a_listen_that_fails_during_a_reconnect_leaves_the_hold_lost_and_the_next_use_retries() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    // on_connect, when told to, leaves the session in a failed transaction,
    // so the LISTENs after it fail with 25P02 and the session stays open.
    let poison = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let poisoned = std::sync::Arc::clone(&poison);
    let held = db
        .hold_options()
        .on_connect(move |held| {
            let poisoned = poisoned.load(std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move {
                exec(held, "SET work_mem = '9MB'").await?;
                if poisoned {
                    exec(held, "BEGIN").await?;
                    let _ = exec(held, "SELECT 1/0").await;
                }
                Ok(())
            })
        })
        .hold()
        .await
        .unwrap();
    held.listen("orders").await.unwrap();
    held.listen("refunds").await.unwrap();
    lose(&admin, &held).await;
    poison.store(true, std::sync::atomic::Ordering::SeqCst);
    let size = db.pool_stats().size;
    // Its 25P02, typed (step 14's R-0434).
    let Err(Error::TransactionAborted) = exec(&held, "SELECT 1").await else {
        panic!("the reconnect's failed LISTEN comes back");
    };
    // The hold is left with no connection, still counted, and the one that
    // failed is closed, not pooled.
    assert_eq!(db.pool_stats().holds.len(), 1);
    assert!(db.pool_stats().size <= size);
    pool_is_clean(&db, 3, "after the failed LISTEN").await;
    // The next use tries again, and runs on a session set up whole.
    let Err(Error::TransactionAborted) = exec(&held, "SELECT 1").await else {
        panic!("still failing while on_connect leaves it failed");
    };
    poison.store(false, std::sync::atomic::Ordering::SeqCst);
    let channels = "(SELECT string_agg(c, ',' ORDER BY c) FROM pg_listening_channels() c)";
    assert_eq!(text(&held, channels).await, "orders,refunds");
    assert_eq!(text(&held, "current_setting('work_mem')").await, "9MB");
    assert_eq!(
        text(&held, "pg_current_xact_id_if_assigned() IS NULL").await,
        "true"
    );
    held.release().await;
}

// covers: R-0698, R-0690
#[tokio::test]
async fn a_connection_taken_for_a_hold_never_goes_back_to_the_pool() {
    let mut s = scene().await;
    // Over TCP, so the hold's setup starts with the server keepalive and
    // user timeout SET, the state a cut-off db.hold() once leaked.
    s.file(&database(&tcp(), "max = 2\nmax_holds = 2\n"));
    let db = Db::connect().await.unwrap();
    let start = Instant::now();
    db.hold().await.unwrap().release().await;
    let whole = start.elapsed();
    for step in 0..=48_u32 {
        let delay = whole * step / 40;
        if let Ok(held) = tokio::time::timeout(delay, db.hold()).await {
            held.unwrap().release().await;
        }
        assert!(db.pool_stats().holds.is_empty());
        pool_is_clean(&db, 2, &format!("db.hold() cut after {delay:?}")).await;
    }
    // With on_connect, cut off while it runs or after.
    let start = Instant::now();
    hold_with_work_mem(&db).await.release().await;
    let whole = start.elapsed();
    for step in 0..=48_u32 {
        let delay = whole * step / 40;
        let cut = tokio::time::timeout(delay, hold_with_work_mem(&db)).await;
        if let Ok(held) = cut {
            held.release().await;
        }
        assert!(db.pool_stats().holds.is_empty());
        pool_is_clean(
            &db,
            2,
            &format!(".hold() with on_connect cut after {delay:?}"),
        )
        .await;
    }
    drop(db);

    // A reconnect cut off, over a socket too.
    let db = s.db("max = 2\nmax_holds = 1\n").await;
    let admin = connect().await;
    let held = hold_with_work_mem(&db).await;
    lose(&admin, &held).await;
    let start = Instant::now();
    pid(&held).await;
    let whole = start.elapsed();
    for step in 0..=48_u32 {
        let delay = whole * step / 40;
        lose(&admin, &held).await;
        let _ = tokio::time::timeout(delay, exec(&held, "SELECT 1")).await;
        pool_is_clean(&db, 1, &format!("reconnect cut after {delay:?}")).await;
        assert_eq!(text(&held, "current_setting('work_mem')").await, "9MB");
    }
    held.release().await;
}

// ---------------------------------------------------------------------------
// Reading notifications (owner decision, review 1's question 1 (a)).

/// The next notification, within 5 s.
async fn next(held: &Held) -> morm::Result<morm::Notification> {
    tokio::time::timeout(Duration::from_secs(5), held.notification())
        .await
        .expect("a notification or an error within 5 s")
}

// covers: R-1303, R-0699, R-0689
#[tokio::test]
async fn a_hold_reads_the_notifications_on_its_channels_and_learns_when_it_lost_some() {
    let mut s = scene().await;
    let db = s.db("max = 4\nshutdown_timeout = \"300ms\"\n").await;
    let admin = connect().await;
    let sender: i32 = one(&admin, "SELECT pg_backend_pid()")
        .await
        .parse()
        .unwrap();
    let held = db.hold().await.unwrap();
    held.listen("orders").await.unwrap();
    held.listen("Order \"Events\"").await.unwrap();
    // In the order sent, each with its channel, payload and sender.
    simple_rows(
        &admin,
        "NOTIFY orders, 'first'; NOTIFY \"Order \"\"Events\"\"\"; NOTIFY other, 'x'; \
         NOTIFY orders, 'second'",
    )
    .await;
    let n = next(&held).await.unwrap();
    assert_eq!(
        n,
        morm::Notification {
            channel: "orders".into(),
            payload: "first".into(),
            process_id: sender,
        }
    );
    let n = next(&held).await.unwrap();
    assert_eq!(
        (n.channel.as_str(), n.payload.as_str()),
        ("Order \"Events\"", "")
    );
    // Not "other", which it doesn't listen on.
    assert_eq!(next(&held).await.unwrap().payload, "second");
    // Queries run on the hold while a notification is awaited.
    let (waiting, ran) = tokio::join!(next(&held), async {
        let ran = pid(&held).await;
        simple_rows(&admin, "NOTIFY orders, 'third'").await;
        ran
    });
    assert_eq!(waiting.unwrap().payload, "third");
    assert!(ran > 0);

    // Lost while it waits: ConnectionLost once; the call after opens a new
    // session, listening on both channels, and reads from it.
    let first = pid(&held).await;
    let (lost, ()) = tokio::join!(next(&held), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
    });
    assert!(matches!(
        lost,
        Err(Error::ConnectionLost {
            recovery_conflict: false
        })
    ));
    let (got, ()) = tokio::join!(next(&held), async {
        // Until the new session listens, a notification is lost; keep
        // sending until one arrives.
        for _ in 0..100 {
            simple_rows(&admin, "NOTIFY \"Order \"\"Events\"\"\", 'again'").await;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert_eq!(got.unwrap().payload, "again");
    // The listener's ConnectionLost isn't the other uses': the next one is
    // told too (review 3's S12-14).
    assert!(matches!(
        exec(&held, "SELECT 1").await,
        Err(Error::ConnectionLost { .. })
    ));
    assert_ne!(pid(&held).await, first);
    // Drain the rest of the burst.
    while tokio::time::timeout(Duration::from_millis(100), held.notification())
        .await
        .is_ok()
    {}

    // Lost and reconnected by another use first: the listener still gets
    // ConnectionLost once, then what the new session receives.
    lose(&admin, &held).await;
    pid(&held).await;
    simple_rows(&admin, "NOTIFY orders, 'after'").await;
    assert!(matches!(
        next(&held).await,
        Err(Error::ConnectionLost { .. })
    ));
    assert_eq!(next(&held).await.unwrap().payload, "after");

    // R-0688: one listener for the whole app, fanned out to its sockets.
    let held = std::sync::Arc::new(held);
    let (fan, _) = tokio::sync::broadcast::channel::<String>(16);
    let sockets: Vec<_> = (0..3).map(|_| fan.subscribe()).collect();
    let listener = tokio::spawn({
        let (held, fan) = (std::sync::Arc::clone(&held), fan.clone());
        async move {
            loop {
                match held.notification().await {
                    Ok(n) => drop(fan.send(n.payload)),
                    // Missed some: a real app resynchronises its sockets.
                    Err(Error::ConnectionLost { .. }) => {}
                    Err(_) => return,
                }
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    simple_rows(&admin, "NOTIFY orders, 'a'; NOTIFY orders, 'b'").await;
    for mut socket in sockets {
        assert_eq!(socket.recv().await.unwrap(), "a");
        assert_eq!(socket.recv().await.unwrap(), "b");
    }

    // db.close() ends a hold still open: a waiting listener gets
    // ConnectionLost, and its next call PoolClosed, which ends its loop.
    db.close().await;
    tokio::time::timeout(Duration::from_secs(5), listener)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(next(&held).await, Err(Error::PoolClosed)));
}

// ---------------------------------------------------------------------------
// A loss is reported even to a use cut off while it finds it, and a listener
// that reconnects, reloads, then reads misses nothing (review 2's S12-9 and
// S12-10).

/// Uses `held` until a statement runs on a session other than backend
/// `first`'s, past any `ConnectionLost`: it holds the hold's lock while it
/// finds the loss and while it reconnects.
async fn reconnect(held: &Held, first: i32) {
    loop {
        match exec(held, "SELECT pg_backend_pid()").await {
            Ok(rows) if rows[0].get::<_, i32>(0) != first => return,
            Ok(_) | Err(Error::ConnectionLost { .. }) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

// covers: R-1303, R-0697
#[tokio::test]
async fn a_notification_read_cut_off_while_it_finds_a_loss_still_reports_it_once() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    held.listen("ch").await.unwrap();
    let mut cuts = 0;
    // The read is cut off at delays from just before the loss to well
    // after it, so some land in each of its awaits: the queue, the hold's
    // lock while another use reconnects, and the wait for the socket task.
    for step in 0..=200_u32 {
        let delay = Duration::from_millis(50) + Duration::from_micros(50) * step;
        let first = pid(&held).await;
        let (read, ()) = tokio::join!(tokio::time::timeout(delay, held.notification()), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
            reconnect(&held, first).await;
        });
        let reported = match read {
            Ok(Err(Error::ConnectionLost { .. })) => true,
            Ok(other) => panic!("read after {delay:?}: {other:?}"),
            Err(_) => {
                cuts += 1;
                false
            }
        };
        assert_ne!(pid(&held).await, first);
        simple_rows(&admin, "NOTIFY ch, 'after'").await;
        // Cut off, the loss is still the next read's, and only then what
        // the new session receives; returned, it isn't returned again.
        if !reported {
            assert!(
                matches!(next(&held).await, Err(Error::ConnectionLost { .. })),
                "cut after {delay:?}"
            );
        }
        assert_eq!(next(&held).await.unwrap().payload, "after", "{delay:?}");
    }
    assert!(cuts > 0);
    held.release().await;
}

// covers: R-0697, R-0699
#[tokio::test]
async fn a_query_cut_off_while_it_finds_a_loss_never_lets_the_next_use_reconnect_silently() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    let locks = "(SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = \
                 pg_backend_pid())";
    let mut cuts = 0;
    for step in 0..=200_u32 {
        let delay = Duration::from_micros(25) * step;
        let first = holding_lock(&held, 7_012_009).await;
        // The session ends while a statement runs, so the cut lands
        // anywhere from the statement to the wait for its socket task.
        let end = format!("SELECT pg_terminate_backend({first})");
        let (cut, _) = tokio::join!(
            tokio::time::timeout(delay, exec(&held, "SELECT pg_sleep(0.05)")),
            one(&admin, &end)
        );
        while alive(&admin, first).await {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let reported = match cut {
            Ok(Err(Error::ConnectionLost { .. })) => true,
            Ok(Ok(_)) => false,
            Ok(Err(e)) => panic!("{e}"),
            Err(_) => {
                cuts += 1;
                false
            }
        };
        // The session and its lock are gone: the next use says so, once,
        // before one runs on a new session.
        if !reported {
            let next = exec(&held, "SELECT 1").await;
            assert!(
                matches!(next, Err(Error::ConnectionLost { .. })),
                "cut after {delay:?}: {next:?}"
            );
        }
        assert_eq!(text(&held, locks).await, "0", "{delay:?}");
        assert_ne!(pid(&held).await, first);
    }
    assert!(cuts > 0);
    held.release().await;
}

// covers: R-1303, R-0699
#[tokio::test]
async fn a_listener_that_reconnects_then_reloads_then_reads_misses_nothing() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    held.listen("orders").await.unwrap();
    let first = pid(&held).await;
    let (lost, ()) = tokio::join!(next(&held), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
    });
    assert!(matches!(lost, Err(Error::ConnectionLost { .. })));
    // The README's order. First reconnect with listen(): it subscribes
    // every channel again, and on a hold used only to listen it succeeds at
    // once, with no ConnectionLost of its own (check 4's S12-16).
    held.listen("orders").await.unwrap();
    // Sent before the reload: kept.
    simple_rows(&admin, "NOTIFY orders, 'during the reload'").await;
    // Then reload what the listener serves, here through the pool.
    pooled_pid(&db).await;
    // Then read: nothing sent after the reconnect is missed.
    assert_eq!(next(&held).await.unwrap().payload, "during the reload");
    // listen() left the statements' report: the hold's first statement is
    // told of the loss, once, then runs on the new session.
    assert!(matches!(
        exec(&held, "SELECT 1").await,
        Err(Error::ConnectionLost { .. })
    ));
    assert_ne!(pid(&held).await, first);
    held.release().await;
}

// ---------------------------------------------------------------------------
// The listener and the hold's other uses are each told of a loss once
// (review 3's S12-14, owner choice (a)).

/// How many advisory locks the session holds.
const ADVISORY: &str = "(SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = \
                        pg_backend_pid())";

// covers: R-1303, R-0697
#[tokio::test]
async fn a_worker_s_next_use_after_the_listener_heard_of_a_loss_returns_connection_lost() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = std::sync::Arc::new(db.hold().await.unwrap());
    held.listen("ch").await.unwrap();
    for round in 0..20 {
        // A worker task takes an advisory lock on the hold, then waits.
        let (locked_tx, locked_rx) = tokio::sync::oneshot::channel();
        let (go_tx, go_rx) = tokio::sync::oneshot::channel::<()>();
        let worker = tokio::spawn({
            let held = std::sync::Arc::clone(&held);
            async move {
                let first = holding_lock(&held, 7_012_014).await;
                locked_tx.send(first).unwrap();
                go_rx.await.unwrap();
                // Its next use: the lock went with the session, so it's
                // told, never run silently on a new backend.
                exec(&*held, "SELECT pg_advisory_unlock(7012014)").await
            }
        });
        let first = locked_rx.await.unwrap();
        // The listener is waiting, so it hears first.
        let (lost, ()) = tokio::join!(next(&held), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
        });
        assert!(
            matches!(lost, Err(Error::ConnectionLost { .. })),
            "round {round}: {lost:?}"
        );
        go_tx.send(()).unwrap();
        let unlock = worker.await.unwrap();
        assert!(
            matches!(unlock, Err(Error::ConnectionLost { .. })),
            "round {round}: {unlock:?}"
        );
        // Once: then a new session, with no lock, and the listener reads.
        assert_ne!(pid(&*held).await, first);
        assert_eq!(text(&*held, ADVISORY).await, "0");
        simple_rows(&admin, "NOTIFY ch, 'after'").await;
        assert_eq!(next(&held).await.unwrap().payload, "after", "round {round}");
    }
    std::sync::Arc::into_inner(held).unwrap().release().await;
}

// covers: R-1303, R-0697, R-0699
#[tokio::test]
async fn a_listener_reconnecting_with_listen_never_takes_a_worker_s_connection_lost() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = std::sync::Arc::new(db.hold().await.unwrap());
    held.listen("ch").await.unwrap();
    for round in 0..10 {
        // A worker task takes an advisory lock on the hold, then waits.
        let (locked_tx, locked_rx) = tokio::sync::oneshot::channel();
        let (go_tx, go_rx) = tokio::sync::oneshot::channel::<()>();
        let worker = tokio::spawn({
            let held = std::sync::Arc::clone(&held);
            async move {
                let first = holding_lock(&held, 7_012_016).await;
                locked_tx.send(first).unwrap();
                go_rx.await.unwrap();
                exec(&*held, "SELECT pg_advisory_unlock(7012016)").await
            }
        });
        let first = locked_rx.await.unwrap();
        // The listener hears first.
        let (lost, ()) = tokio::join!(next(&held), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            one(&admin, &format!("SELECT pg_terminate_backend({first})")).await;
        });
        assert!(
            matches!(lost, Err(Error::ConnectionLost { .. })),
            "round {round}: {lost:?}"
        );
        // The README's order: reconnect with listen(), which succeeds at
        // once, then reload, then read.
        held.listen("ch").await.unwrap();
        simple_rows(&admin, "NOTIFY ch, 'after the reconnect'").await;
        assert_eq!(
            next(&held).await.unwrap().payload,
            "after the reconnect",
            "round {round}"
        );
        // The worker's next use is still told its lock went with the
        // session, never run silently on the new backend (check 4's S12-16).
        go_tx.send(()).unwrap();
        let unlock = worker.await.unwrap();
        assert!(
            matches!(unlock, Err(Error::ConnectionLost { .. })),
            "round {round}: {unlock:?}"
        );
        assert_ne!(pid(&*held).await, first);
        assert_eq!(text(&*held, ADVISORY).await, "0");
    }
    std::sync::Arc::into_inner(held).unwrap().release().await;
}

// covers: R-1303, R-0697
#[tokio::test]
async fn a_listener_told_of_an_older_loss_never_clears_a_newer_loss_for_other_uses() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let admin = connect().await;
    let held = db.hold().await.unwrap();
    held.listen("ch").await.unwrap();
    let mut cuts = 0;
    for step in 0..=200_u32 {
        let delay = Duration::from_micros(25) * step;
        // Loss W, returned by a query: the listener's mark for it waits.
        lose(&admin, &held).await;
        // A new session X takes a lock and ends while a statement runs, the
        // statement cut off anywhere from running to finding the loss.
        let x = holding_lock(&held, 7_012_015).await;
        let end = format!("SELECT pg_terminate_backend({x})");
        let (cut, _) = tokio::join!(
            tokio::time::timeout(delay, exec(&held, "SELECT pg_sleep(0.05)")),
            one(&admin, &end)
        );
        while alive(&admin, x).await {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let reported = match cut {
            Ok(Err(Error::ConnectionLost { .. })) => true,
            Ok(Ok(_)) => false,
            Ok(Err(e)) => panic!("{e}"),
            Err(_) => {
                cuts += 1;
                false
            }
        };
        // The listener reads first and is told, of W or of both at once.
        assert!(
            matches!(next(&held).await, Err(Error::ConnectionLost { .. })),
            "{delay:?}"
        );
        // X's loss is still the other uses': told once, unless the cut-off
        // statement returned it already.
        if !reported {
            let worker = exec(&held, "SELECT 1").await;
            assert!(
                matches!(worker, Err(Error::ConnectionLost { .. })),
                "cut after {delay:?}: {worker:?}"
            );
        }
        assert_eq!(text(&held, ADVISORY).await, "0", "{delay:?}");
        assert_ne!(pid(&held).await, x);
    }
    assert!(cuts > 0);
    held.release().await;
}

// ---------------------------------------------------------------------------
// A hold whose on_connect abandons a statement (review 2's S12-12).

// covers: R-0698, R-0629
#[tokio::test]
async fn a_hold_whose_on_connect_abandons_a_statement_never_puts_the_pool_over_max() {
    let mut s = scene().await;
    let app = "morm_hold_abandoned";
    s.file(&database(&socket(), "max = 2\nmax_holds = 1\n").replace(
        "sslmode = \"disable\"\n",
        &format!("sslmode = \"disable\"\napplication_name = \"{app}\"\n"),
    ));
    let db = Db::connect().await.unwrap();
    let admin = connect().await;
    let held = db
        .hold_options()
        .on_connect(|held| {
            Box::pin(async move {
                // Cut off: the statement still runs on the server.
                let _ = tokio::time::timeout(
                    Duration::from_millis(50),
                    exec(held, "SELECT pg_sleep(3)"),
                )
                .await;
                Ok(())
            })
        })
        .hold()
        .await
        .unwrap();
    held.release().await;
    // Two checkouts at once, the app's backends counted all the while.
    let count = format!("SELECT count(*) FROM pg_stat_activity WHERE application_name = '{app}'");
    let start = Instant::now();
    let (most, ()) = tokio::join!(
        async {
            let mut most = 0_u32;
            while start.elapsed() < Duration::from_millis(1500) {
                most = most.max(one(&admin, &count).await.parse().unwrap());
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            most
        },
        async {
            // Two statements at once, each holding its connection 300 ms.
            let (a, b) = tokio::join!(
                session::rows(&db, "SELECT pg_backend_pid() FROM pg_sleep(0.3)"),
                session::rows(&db, "SELECT pg_backend_pid() FROM pg_sleep(0.3)")
            );
            a.unwrap();
            b.unwrap();
        }
    );
    assert!(most <= 2, "{most} backends on a pool of max = 2");
    // The abandoned statement was cancelled, not left to run its 3 s.
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(
        one(
            &admin,
            "SELECT count(*) FROM pg_stat_activity WHERE query = 'SELECT pg_sleep(3)'"
        )
        .await,
        "0"
    );
}

// ---------------------------------------------------------------------------
// Server notices (review 2's S12-11, the owner's (a)).

/// What morm logs at `info` and above.
struct Logged(std::sync::Mutex<Vec<String>>);

impl log::Log for Logged {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let mut logged = self.0.lock().unwrap_or_else(|e| e.into_inner());
            logged.push(record.args().to_string());
        }
    }
    fn flush(&self) {}
}

static LOGGED: Logged = Logged(std::sync::Mutex::new(Vec::new()));

#[tokio::test]
async fn server_notices_are_logged_at_info_from_pooled_and_held_connections() {
    let mut s = scene().await;
    let db = s.db("max = 4\n").await;
    let _ = log::set_logger(&LOGGED);
    log::set_max_level(log::LevelFilter::Info);
    session::rows(
        &db,
        "DO $$ BEGIN RAISE WARNING 'morm notice from the pool'; END $$",
    )
    .await
    .unwrap();
    let held = db.hold().await.unwrap();
    exec(
        &held,
        "DO $$ BEGIN RAISE NOTICE 'morm notice from a hold'; END $$",
    )
    .await
    .unwrap();
    for want in [
        "WARNING: morm notice from the pool",
        "NOTICE: morm notice from a hold",
    ] {
        let start = Instant::now();
        while !LOGGED
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|l| l == want)
        {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{want} not logged"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    held.release().await;
}
