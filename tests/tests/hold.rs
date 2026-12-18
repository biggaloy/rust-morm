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

use morm::__private::Pooled;
use morm::{Conn, Db, Error, Held, Query, RowSink};
use morm_core::warn::Capture;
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
async fn pooled_pid(c: &mut Pooled<'_>) -> i32 {
    let result = c.start().query_one("SELECT pg_backend_pid()", &[]).await;
    c.finished(result).unwrap().get(0)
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
    // Holds count against max: with one held and one checked out, the pool
    // is full.
    let busy = db.__client().await.unwrap();
    assert!(matches!(db.__client().await, Err(Error::PoolBusy)));
    assert_eq!(db.pool_stats().size, 2);
    held.release().await;
    // The slot is free at once: the pool has one connection less, and a
    // checkout gets a new one without waiting.
    assert_eq!(db.pool_stats().size, 1);
    let start = Instant::now();
    let mut next = db.__client().await.unwrap();
    assert!(start.elapsed() < Duration::from_millis(250));
    drop(busy);
    assert_ne!(pooled_pid(&mut next).await, held_pid);
    drop(next);
    gone(&admin, held_pid, 1210, Duration::from_secs(5)).await;
    // Never reused: no connection the pool hands out is that session, and
    // none carries its state.
    let mut all = Vec::new();
    for _ in 0..2 {
        all.push(db.__client().await.unwrap());
    }
    for c in &mut all {
        assert_ne!(pooled_pid(c).await, held_pid);
        let result = c.start().query_one("SHOW work_mem", &[]).await;
        assert_ne!(c.finished(result).unwrap().get::<_, String>(0), "7MB");
        let result = c
            .start()
            .query_one("SELECT count(*) FROM pg_listening_channels()", &[])
            .await;
        assert_eq!(c.finished(result).unwrap().get::<_, i64>(0), 0);
        let result = c
            .start()
            .query_one("SELECT to_regclass('pg_temp.held_scratch')::text", &[])
            .await;
        assert_eq!(
            c.finished(result).unwrap().get::<_, Option<String>>(0),
            None
        );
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
    let mut c = db.__client().await.unwrap();
    pooled_pid(&mut c).await;
    drop(c);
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
    assert!(matches!(db.__client().await, Err(Error::PoolBusy)));
    drop(held);
    db.__client().await.unwrap();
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
    // A hold released during the wait: close returns once it's back.
    let held = db.hold().await.unwrap();
    let (released, close) = tokio::join!(
        async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            held.release().await;
            Instant::now()
        },
        async {
            db.close().await;
            Instant::now()
        }
    );
    assert!(close >= released);
    assert!(matches!(db.hold().await, Err(Error::PoolClosed)));
    assert!(matches!(db.__client().await, Err(Error::PoolClosed)));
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
