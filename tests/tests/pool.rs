//! Step 11 on a real server: `morm::Pool`, its sizing, budget and failure
//! rules. The end-to-end check runs `SELECT 1` through every pool type under
//! load, sees each grow and shrink, survives a Postgres restart, and sees a
//! pool over budget lowered with a warning.
//!
//! Each statement runs through the internal query entry point that
//! `Conn::run` builds on (step 14): a connection checked out for it, the
//! statement started on it and its result handed back, then released.
//!
//! These tests write `morm.toml`, set `MORM_*` variables, change server
//! settings, restart the target server and count the pools this process has
//! open on it, which share its connection budget, so each holds one lock for
//! its whole run.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use morm::{Db, Error};
use morm_core::warn::Capture;
use morm_tests::session;
use morm_tests::wait::{self, Gate, HANG};
use morm_tests::{connect, connect_to, endpoints, restart_server, second_socket, simple_rows};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// The variables that would change which pool opens, cleared before each
/// test.
const VARS: &[&str] = &[
    "MORM_CONFIG",
    "MORM_POOL",
    "DATABASE_URL",
    "MORM_POOL_MIN",
    "MORM_POOL_MAX",
    "MORM_POOL_PROCESSES",
    "MORM_SERVER_CORES",
];

/// One test's hold on the process environment, the servers and the budget.
struct Scene {
    _serial: MutexGuard<'static, ()>,
    set: Vec<String>,
    dir: PathBuf,
}

async fn scene() -> Scene {
    let serial = SERIAL.lock().await;
    let dir = std::env::temp_dir().join(format!("morm-pool-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene {
        _serial: serial,
        set: Vec::new(),
        dir,
    };
    for var in VARS {
        scene.unset(var);
    }
    scene
}

impl Scene {
    fn set(&mut self, name: &str, value: &str) {
        // SAFETY: every test in this binary holds SERIAL while it reads or
        // writes the environment, so nothing reads it meanwhile.
        unsafe { std::env::set_var(name, value) };
        self.set.push(name.to_owned());
    }

    fn unset(&mut self, name: &str) {
        // SAFETY: as in `set`.
        unsafe { std::env::remove_var(name) };
    }

    /// Writes `text` as the config file and points `MORM_CONFIG` at it.
    fn file(&mut self, text: &str) {
        let path = self.dir.join("morm.toml");
        std::fs::write(&path, text).unwrap();
        self.set("MORM_CONFIG", path.to_str().unwrap());
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        for name in std::mem::take(&mut self.set) {
            self.unset(&name);
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `[database]` reaching the target server over its socket, then `rest`.
fn database(rest: &str) -> String {
    let e = endpoints();
    format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"postgres\"\n{rest}",
        e.socket.0.display(),
        e.socket.1,
        e.user
    )
}

/// The target server's socket as a URL, for `connect_to`.
fn url() -> String {
    let e = endpoints();
    format!(
        "postgres://{}@/postgres?host={}&port={}",
        e.user,
        e.socket.0.display(),
        e.socket.1
    )
}

/// Runs one statement through `Conn::run`, on a connection checked out for
/// it and released after.
async fn run(db: &Db, sql: &str) -> morm::Result<Vec<tokio_postgres::Row>> {
    session::rows(db, sql).await
}

/// The first column of the first row.
async fn value(db: &Db, sql: &str) -> String {
    session::one(db, sql).await
}

async fn pid(db: &Db) -> i32 {
    session::pid(db).await
}

/// `SELECT 1` on its own connection, released at once.
async fn select_1(db: &Db) -> morm::Result<()> {
    let rows = run(db, "SELECT 1").await?;
    assert_eq!(session::text(&rows[0], 0), "1");
    Ok(())
}

/// The backend pids of `n` connections busy at once, sorted: `n`
/// statements run together, none ending before all are running.
async fn pids(db: &Db, n: usize) -> Vec<i32> {
    let sql = format!("SELECT pg_backend_pid() FROM {}", Gate::WAIT);
    let calls = futures_util::future::join_all((0..n).map(|_| value(db, &sql)));
    let mut pids: Vec<i32> = Gate::new(connect().await)
        .together(n, calls)
        .await
        .into_iter()
        .map(|p| p.parse().unwrap())
        .collect();
    pids.sort_unstable();
    pids
}

/// Connections kept busy until [`Busy::end`].
struct Busy {
    gate: Gate,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

/// Keeps `n` connections busy, each with a statement in a task of its own,
/// and returns once all `n` statements run.
async fn busy(db: &Arc<Db>, n: usize) -> Busy {
    let gate = Gate::new(connect().await);
    gate.close().await;
    let tasks = (0..n)
        .map(|_| {
            let db = Arc::clone(db);
            tokio::spawn(async move {
                let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
                run(&db, &sql).await.unwrap();
            })
        })
        .collect();
    gate.reached(n).await;
    Busy { gate, tasks }
}

impl Busy {
    /// Lets the statements end, and waits until each connection is back.
    async fn end(self) {
        self.gate.open().await;
        for task in self.tasks {
            task.await.unwrap();
        }
    }
}

async fn one(client: &Client, sql: &str) -> String {
    simple_rows(client, sql).await[0]
        .get(0)
        .unwrap_or("")
        .to_owned()
}

/// The target server's connection budget for one process, worked out from
/// its own settings, and the message parts that name them.
async fn budget(processes: u32) -> (u32, String) {
    let admin = connect().await;
    let max_connections: u32 = one(&admin, "show max_connections").await.parse().unwrap();
    let reserved: u32 = one(
        &admin,
        "select current_setting('superuser_reserved_connections')::int + \
         coalesce(current_setting('reserved_connections', true), '0')::int",
    )
    .await
    .parse()
    .unwrap();
    (
        (max_connections - reserved - 5) / processes,
        format!("max_connections={max_connections}, reserved={reserved}, margin=5"),
    )
}

/// Waits for `done` to hold of the pool's stats.
async fn until(db: &Db, done: impl Fn(&morm::PoolStats) -> bool) {
    until_in(HANG, db, done).await;
}

/// How long idle connections may take to close, past an idle time of about a
/// second at most. It's part of what these tests prove, not only a guard
/// against hanging: the task that closes them looks every quarter of the
/// shorter idle time, and every 30 s at the slowest, so one that looked that
/// seldom whatever the settings say must fail. A slow machine has seconds to
/// spare.
const IDLE_CLOSED: Duration = Duration::from_secs(10);

/// [`until`], for `limit` at most.
async fn until_in(limit: Duration, db: &Db, done: impl Fn(&morm::PoolStats) -> bool) {
    let start = Instant::now();
    while !done(&db.pool_stats()) {
        assert!(
            start.elapsed() < limit,
            "the pool didn't get there in {limit:?}: {:?}",
            db.pool_stats()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Runs `SELECT 1 FROM pg_sleep(0.02)` from `tasks` tasks at once, `each`
/// times each.
async fn load(db: &Arc<Db>, tasks: usize, each: usize) {
    let mut running = Vec::new();
    for _ in 0..tasks {
        let db = Arc::clone(db);
        running.push(tokio::spawn(async move {
            for _ in 0..each {
                let rows = run(&db, "SELECT 1 FROM pg_sleep(0.02)").await.unwrap();
                assert_eq!(session::text(&rows[0], 0), "1");
            }
        }));
    }
    for task in running {
        task.await.unwrap();
    }
}

// ---------------------------------------------------------------------------
// The end-to-end check.

// covers: R-0624, R-0628, R-0631, R-0638, T-0043
#[tokio::test]
async fn select_1_through_every_pool_type_grows_shrinks_survives_a_restart_and_keeps_the_budget() {
    let mut s = scene().await;
    s.file(&database(
        "\n[server]\ncores = 1\n\n[pool]\nidle_timeout = \"400ms\"\nlast_idle_timeout = \
         \"1200ms\"\nwait_timeout = \"60s\"\n\n[pools.jobs]\nmax = 6\n\n[pools.replica]\nread_only = true\nmax = 4\n",
    ));
    // Everything goes through db: the default pool, a named profile, a pool
    // opened beside another, and one set in code.
    // Each starts warm, looked at as it opens, before its idle_timeout.
    let warm = |name: &str, db: Db, limits: (u32, u32)| {
        assert_eq!(db.__limits(), limits, "{name}");
        let size = db.pool_stats().size;
        assert_eq!(size, limits.0 as usize, "{name}: the warm start");
        Arc::new(db)
    };
    let default = warm("default", Db::connect().await.unwrap(), (2, 20));
    let jobs = warm("jobs", Db::connect_as("jobs").await.unwrap(), (1, 6));
    let replica = warm("replica", default.pool("replica").await.unwrap(), (1, 4));
    let options = Db::options().min(1).max(8);
    let coded = warm("coded", options.connect_to(&url()).await.unwrap(), (1, 8));
    let pools = [
        ("default", &default, (2, 20)),
        ("jobs", &jobs, (1, 6)),
        ("replica", &replica, (1, 4)),
        ("coded", &coded, (1, 8)),
    ];
    // Under load each grows past min, never past max.
    for (name, db, (min, max)) in &pools {
        let busy = busy(db, *min as usize + 1).await;
        let stats = db.pool_stats();
        assert!(stats.size > *min as usize, "{name} grew: {stats:?}");
        busy.end().await;
        load(db, 24, 4).await;
        let stats = db.pool_stats();
        assert!(stats.size <= *max as usize, "{name}: {stats:?}");
        assert_eq!(stats.busy, 0, "{name}: {stats:?}");
        assert!(stats.wait_time > Duration::ZERO, "{name}: {stats:?}");
    }
    // Idle, each shrinks to 1, then to 0, and opens again on demand.
    for (name, db, _) in &pools {
        until_in(IDLE_CLOSED, db, |s| s.size <= 1).await;
        until_in(IDLE_CLOSED, db, |s| s.size == 0).await;
        select_1(db).await.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(db.pool_stats().size, 1, "{name}");
    }
    // A restart closes every connection; each pool opens new ones as it's
    // used again, with no new Db.
    let before = { value(&default, "SELECT pg_postmaster_start_time()::text").await };
    restart_server();
    for (name, db, _) in &pools {
        let start = Instant::now();
        let mut failures = 0;
        while let Err(e) = select_1(db).await {
            failures += 1;
            assert!(
                start.elapsed() < HANG,
                "{name} didn't recover after the restart: {e}"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        load(db, 8, 2).await;
        eprintln!("{name}: back after the restart, {failures} failed attempts");
    }
    let after = { value(&default, "SELECT pg_postmaster_start_time()::text").await };
    assert_ne!(before, after, "the server restarted");
    // A pool over budget beside these is lowered, with a warning.
    let (per_process, why) = budget(1).await;
    let used = 20 + 6 + 4 + 8;
    let capture = Capture::start();
    let big = Db::options().min(1).max(1000).connect().await.unwrap();
    assert_eq!(big.__limits(), (1, per_process - used));
    assert_eq!(
        capture.finish(),
        [format!(
            "pool max 1000 lowered to {} ({why}, {used} used by other pools in this process)",
            per_process - used
        )]
    );
    select_1(&big).await.unwrap();
}

// ---------------------------------------------------------------------------
// Sizing.

// covers: T-0043, R-0628, R-0632, R-0634, R-0635, R-0638
#[tokio::test]
async fn the_pool_starts_warm_grows_on_demand_and_shrinks_to_1_then_0_when_idle() {
    let mut s = scene().await;
    s.file(&database("\n[pool]\nmin = 3\nmax = 10\n"));
    let db = Db::connect().await.unwrap();
    let stats = db.pool_stats();
    assert_eq!((stats.size, stats.idle, stats.busy), (3, 3, 0), "{stats:?}");
    // Seven at once: it grows to 7, and keeps them.
    let db = Arc::new(db);
    let seven = busy(&db, 7).await;
    let stats = db.pool_stats();
    assert_eq!((stats.size, stats.busy, stats.idle), (7, 7, 0), "{stats:?}");
    seven.end().await;
    assert_eq!(db.pool_stats().idle, 7);
    drop(db);
    // Idle connections close down to 1 after idle_timeout. last_idle_timeout
    // is far off, so nothing else closes them, and the last one stays.
    s.file(&database(
        "\n[pool]\nmin = 3\nmax = 10\nidle_timeout = \"300ms\"\nlast_idle_timeout = \"1h\"\n",
    ));
    let db = Arc::new(Db::connect().await.unwrap());
    let seven = busy(&db, 7).await;
    let released = Instant::now();
    seven.end().await;
    until_in(IDLE_CLOSED, &db, |s| s.size == 1).await;
    let to_one = released.elapsed();
    assert!(to_one >= Duration::from_millis(300), "{to_one:?}");
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(db.pool_stats().size, 1, "the last one stays");
    drop(db);
    // The last one closes after last_idle_timeout: min isn't a floor.
    s.file(&database(
        "application_name = \"morm_pool_last\"\n\n[pool]\nmin = 1\nmax = 10\nidle_timeout = \
         \"300ms\"\nlast_idle_timeout = \"1s\"\n",
    ));
    let admin = connect().await;
    let opening = Instant::now();
    let db = Db::connect().await.unwrap();
    let warm = pid(&db).await;
    until_in(IDLE_CLOSED, &db, |s| s.size == 0).await;
    let to_zero = opening.elapsed();
    assert!(to_zero >= Duration::from_secs(1), "{to_zero:?}");
    wait::until("the last backend gone", async || {
        backends(&admin, "morm_pool_last").await.is_empty()
    })
    .await;
    // The first query after the idle period opens a new connection.
    assert_ne!(pid(&db).await, warm);
    assert_eq!(db.pool_stats().size, 1);
}

// covers: R-0632, R-0633
#[tokio::test]
async fn a_min_or_max_of_0_set_in_code_is_refused_as_the_file_refuses_it() {
    let mut s = scene().await;
    s.file(&database(""));
    for (options, call) in [
        (Db::options().min(0), "min"),
        (Db::options().max(0), "max"),
        (Db::options().min(0).max(0), "min"),
    ] {
        let Err(Error::Config { message }) = options.connect().await else {
            panic!("{call}(0) is refused");
        };
        assert!(
            message.contains(&format!("Db::options().{call}(0)")),
            "{message}"
        );
        assert!(message.contains("1 or more"), "{message}");
    }
    let Err(Error::Config { message }) = Db::options().max(0).connect_to(&url()).await else {
        panic!("max(0) is refused on connect_to too");
    };
    assert!(message.contains("Db::options().max(0)"), "{message}");
    // As the file refuses it.
    s.file(&database("\n[pool]\nmax = 0\n"));
    let Err(Error::Config { message }) = Db::connect().await else {
        panic!("max = 0 in morm.toml is refused");
    };
    assert!(message.contains("1 or more"), "{message}");
}

// covers: R-0632, R-0633, R-0641
#[tokio::test]
async fn min_defaults_to_twice_the_server_cores_and_max_to_ten_times_min() {
    let mut s = scene().await;
    s.file(&database("\n[server]\ncores = 2\n"));
    let db = Db::connect().await.unwrap();
    assert_eq!(db.__limits(), (4, 40));
    assert_eq!(db.pool_stats().size, 4, "min connections opened at startup");
    drop(db);
    // With [server] unset, this machine's cores.
    s.file(&database(""));
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let (per_process, _) = budget(1).await;
    let capture = Capture::start();
    let db = Db::connect().await.unwrap();
    let _ = capture.finish();
    assert_eq!(
        db.__limits(),
        ((2 * cores).min(per_process), (20 * cores).min(per_process))
    );
}

// covers: R-0644
#[tokio::test]
async fn a_separate_process_starts_with_one_connection_and_grows_on_demand() {
    let mut s = scene().await;
    // [pool] min would be 2 x 4 cores; a separate process opens 1.
    s.file(&database(
        "\n[server]\ncores = 4\n\n[pools.jobs]\nmax = 4\n",
    ));
    for open in ["connect_as", "MORM_POOL", "MORM_POOL_MIN"] {
        let db = match open {
            "connect_as" => Db::connect_as("jobs").await.unwrap(),
            "MORM_POOL" => {
                s.set("MORM_POOL", "jobs");
                let db = Db::connect().await.unwrap();
                s.unset("MORM_POOL");
                db
            }
            _ => {
                s.set("MORM_POOL_MIN", "1");
                let db = Db::connect().await.unwrap();
                s.unset("MORM_POOL_MIN");
                db
            }
        };
        assert_eq!(db.__limits().0, 1, "{open}");
        assert_eq!(db.pool_stats().size, 1, "{open}: one connection at startup");
        assert_eq!(pids(&db, 3).await.len(), 3);
        assert_eq!(db.pool_stats().size, 3, "{open}: grows on demand");
    }
}

// ---------------------------------------------------------------------------
// Limits, checked when a connection returns.

// covers: R-0636, R-0637, R-0639, R-0628
#[tokio::test]
async fn max_queries_and_max_lifetime_replace_a_connection_only_when_it_returns() {
    let mut s = scene().await;
    s.file(&database("\n[pool]\nmin = 1\nmax = 1\nmax_queries = 3\n"));
    let db = Db::connect().await.unwrap();
    // One query per checkout: the third return replaces it, as it returns,
    // never while a query runs.
    let first = pid(&db).await;
    for _ in 0..2 {
        assert_eq!(pid(&db).await, first);
    }
    let second = pid(&db).await;
    assert_ne!(second, first);
    for _ in 0..2 {
        assert_eq!(pid(&db).await, second);
    }
    assert_ne!(pid(&db).await, second);
    drop(db);
    // 0 is no limit.
    s.file(&database("\n[pool]\nmin = 1\nmax = 1\nmax_queries = 0\n"));
    let db = Db::connect().await.unwrap();
    let first = pid(&db).await;
    for _ in 0..20 {
        assert_eq!(pid(&db).await, first);
    }
    drop(db);
    // max_lifetime: a connection older than it finishes its work and is
    // replaced as it returns.
    s.file(&database(
        "application_name = \"morm_pool_lifetime\"\n\n[pool]\nmin = 1\nmax = 1\nmax_lifetime = \
         \"300ms\"\n",
    ));
    let db = Db::connect().await.unwrap();
    let first = backends(&connect().await, "morm_pool_lifetime").await[0];
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pid(&db).await, first, "past its lifetime, still working");
    assert_ne!(pid(&db).await, first);
    drop(db);
    // max_lifetime is off by default: an old connection stays.
    s.file(&database("\n[pool]\nmin = 1\nmax = 1\n"));
    let db = Db::connect().await.unwrap();
    let first = pid(&db).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(pid(&db).await, first);
}

// covers: R-0640, R-0639
#[tokio::test]
async fn recycle_when_replaces_a_connection_as_it_returns() {
    let mut s = scene().await;
    s.file(&database("\n[pool]\nmin = 1\nmax = 1\n"));
    let db = Db::options()
        .recycle_when(|c| c.queries >= 2 || c.age > Duration::from_hours(6))
        .connect()
        .await
        .unwrap();
    let first = pid(&db).await;
    // Its second query isn't interrupted; the rule replaces it as it returns.
    assert_eq!(pid(&db).await, first);
    assert_ne!(pid(&db).await, first);
    // By age too: a young one stays ...
    let db = Db::options()
        .recycle_when(|c| c.age >= Duration::from_hours(1))
        .connect()
        .await
        .unwrap();
    let first = pid(&db).await;
    assert_eq!(pid(&db).await, first);
    drop(db);
    // ... and an old one is replaced, checked only as it returns: its first
    // query, after the wait, still runs on it.
    s.file(&database(
        "application_name = \"morm_pool_age\"\n\n[pool]\nmin = 1\nmax = 1\n",
    ));
    let db = Db::options()
        .recycle_when(|c| c.age >= Duration::from_millis(200))
        .connect()
        .await
        .unwrap();
    let first = backends(&connect().await, "morm_pool_age").await[0];
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(pid(&db).await, first);
    assert_ne!(pid(&db).await, first);
}

// ---------------------------------------------------------------------------
// Waiting, and what pool_stats() shows.

// covers: R-0627, R-0643, R-0647
#[tokio::test]
async fn a_wait_past_wait_timeout_is_pool_busy_and_pool_stats_shows_the_wait() {
    let mut s = scene().await;
    s.file(&database(
        "\n[pool]\nmin = 1\nmax = 1\nwait_timeout = \"300ms\"\n",
    ));
    let db = Arc::new(Db::connect().await.unwrap());
    let held = busy(&db, 1).await;
    // Nothing else ends this wait or the next, so each has a limit here: one
    // that never ended fails.
    let start = Instant::now();
    let r = wait::within("a wait past wait_timeout", run(&db, "SELECT 1")).await;
    assert!(matches!(r, Err(Error::PoolBusy)), "{r:?}");
    let waited = start.elapsed();
    assert!(waited >= Duration::from_millis(300), "{waited:?}");
    let after_busy = db.pool_stats().wait_time;
    assert!(after_busy >= Duration::from_millis(300), "{after_busy:?}");
    // And no longer than that, on tokio's clock stopped: it only moves when
    // nothing can run, to the next timer, so a slow machine adds nothing.
    tokio::time::pause();
    let start = tokio::time::Instant::now();
    let r = wait::within("a wait past wait_timeout", run(&db, "SELECT 1")).await;
    assert!(matches!(r, Err(Error::PoolBusy)), "{r:?}");
    let waited = start.elapsed();
    tokio::time::resume();
    assert!(
        (Duration::from_millis(300)..Duration::from_millis(310)).contains(&waited),
        "{waited:?}"
    );
    held.end().await;
    drop(db);
    // A waiter shows in the stats, and gets the connection when it's freed.
    s.file(&database(
        "\n[pool]\nmin = 1\nmax = 1\nwait_timeout = \"60s\"\n",
    ));
    let db = Arc::new(Db::connect().await.unwrap());
    let held = busy(&db, 1).await;
    let waiter = {
        let db = Arc::clone(&db);
        tokio::spawn(async move { pid(&db).await })
    };
    let s1 = db.pool_stats();
    let wait_start = Instant::now();
    until(&db, |s| s.waiting == 1).await;
    let stats = db.pool_stats();
    assert_eq!(
        (stats.busy, stats.idle, stats.waiting, stats.size),
        (1, 0, 1, 1),
        "{stats:?}"
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    held.end().await;
    waiter.await.unwrap();
    let stats = db.pool_stats();
    assert_eq!(
        (stats.busy, stats.idle, stats.waiting, stats.size),
        (0, 1, 0, 1),
        "{stats:?}"
    );
    assert!(
        stats.wait_time >= s1.wait_time + Duration::from_millis(100),
        "{stats:?}, waited {:?}",
        wait_start.elapsed()
    );
    // The stale-session settings in force.
    assert_eq!(stats.stale_cooldown, Duration::from_secs(60));
    assert_eq!(stats.stale_pending_expiry, Some(Duration::from_secs(60)));
    assert_eq!(
        (stats.stale_cooldown_max, stats.stale_pending_max),
        (64, 64)
    );
}

// covers: R-0629
#[tokio::test]
async fn each_query_holds_only_its_own_connection() {
    let mut s = scene().await;
    s.file(&database(
        "\n[pool]\nmin = 1\nmax = 3\nwait_timeout = \"60s\"\n",
    ));
    let db = Arc::new(Db::connect().await.unwrap());
    let admin = connect().await;
    // Far longer than the whole test may take.
    let sleep = "SELECT pg_sleep(600)";
    // One slow query holds only its own connection: quick ones go on.
    let slow = {
        let db = Arc::clone(&db);
        tokio::spawn(async move {
            let pid = pid(&db).await;
            (pid, run(&db, sleep).await)
        })
    };
    wait::sleeping(&admin, sleep).await;
    for _ in 0..20 {
        select_1(&db).await.unwrap();
    }
    assert!(!slow.is_finished(), "the slow one still runs");
    // A dropped connection fails only its own request.
    let slow_pid = one(
        &admin,
        &format!("select pid from pg_stat_activity where query = '{sleep}' and state = 'active'"),
    )
    .await;
    simple_rows(&admin, &format!("select pg_terminate_backend({slow_pid})")).await;
    let (seen, result) = slow.await.unwrap();
    assert_eq!(seen.to_string(), slow_pid);
    let e = result.unwrap_err();
    assert!(
        matches!(e, Error::ConnectionLost { .. } | Error::Postgres(_)),
        "{e}"
    );
    for _ in 0..5 {
        select_1(&db).await.unwrap();
    }
    // A timeout works normally: the request it ends, here as soon as its
    // statement runs, gives up its connection, which is cancelled and
    // closed, not handed on still running.
    let timed_out = pid(&db).await;
    wait::dropped_once(run(&db, sleep), wait::sleeping(&admin, sleep)).await;
    // All three slots come back while the sleep would still run.
    assert!(!pids(&db, 3).await.contains(&timed_out));
    backend_gone(&admin, timed_out).await;
}

/// Waits until the backend `pid` has ended.
async fn backend_gone(admin: &Client, pid: i32) {
    let sql = format!("select count(*) from pg_stat_activity where pid = {pid}");
    wait::until(&format!("backend {pid} gone"), async || {
        one(admin, &sql).await == "0"
    })
    .await;
}

// covers: R-0629, R-0633, R-0650, T-0043
#[tokio::test]
async fn requests_dropped_mid_statement_are_cancelled_and_never_put_the_pool_over_max() {
    let mut s = scene().await;
    s.file(&database(
        "application_name = \"morm_pool_drops\"\n\n[pool]\nmin = 1\nmax = 2\nwait_timeout = \"60s\"\n",
    ));
    let db = Arc::new(Db::connect().await.unwrap());
    let admin = connect().await;
    let ours = "select count(*) from pg_stat_activity where application_name = 'morm_pool_drops'";
    // Two tasks at once, each dropping four requests inside pg_sleep(600),
    // as a timeout does, once the backends were counted while it runs.
    let samples = std::cell::Cell::new(0_u32);
    let (db_ref, samples_ref) = (&db, &samples);
    let dropping = futures_util::future::join_all((0..2).map(|task| async move {
        let watcher = connect().await;
        for i in 0..4 {
            let sql = format!("SELECT pg_sleep(600) AS dropped_{task}_{i}");
            wait::dropped_once(run(db_ref, &sql), async {
                wait::sleeping(&watcher, &sql).await;
                let running = samples_ref.get();
                while samples_ref.get() < running + 2 {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await;
        }
    }));
    let mut dropping = std::pin::pin!(dropping);
    // The server never has more of the pool's connections than max, nor
    // does the pool count more, while the dropped ones close.
    let mut most = 0;
    loop {
        let now: u32 = one(&admin, ours).await.parse().unwrap();
        most = most.max(now);
        samples.set(samples.get() + 1);
        assert!(db.pool_stats().size <= 2, "{:?}", db.pool_stats());
        let five_ms = Duration::from_millis(5);
        if tokio::time::timeout(five_ms, &mut dropping).await.is_ok() {
            break;
        }
    }
    assert!(most <= 2, "{most} server connections for a pool of max 2");
    // The cancelled statements end: no pg_sleep(600) is left running.
    wait::until("the cancelled statements ended", async || {
        one(
            &admin,
            "select count(*) from pg_stat_activity where application_name = 'morm_pool_drops' \
             and query like 'SELECT pg_sleep(600)%' and state = 'active'",
        )
        .await
            == "0"
    })
    .await;
    until(&db, |s| s.busy == 0).await;
    let now: u32 = one(&admin, ours).await.parse().unwrap();
    assert!(now <= 2, "{now}");
    // The pool works on.
    select_1(&db).await.unwrap();
}

/// A statement that ignores cancel requests until it can take the advisory
/// lock `key`, as a backend that can't take the cancel yet does. PL/pgSQL
/// checks for a cancel before each statement too, so the loop is nested in a
/// second one that catches a cancel taken between the inner blocks.
fn deaf_to_cancels(key: u32) -> String {
    format!(
        "DO $$ BEGIN <<outer>> LOOP BEGIN LOOP BEGIN \
           EXIT outer WHEN pg_catalog.pg_try_advisory_lock({key}); \
           PERFORM pg_catalog.pg_sleep(0.05); \
         EXCEPTION WHEN query_canceled THEN NULL; END; END LOOP; \
         EXCEPTION WHEN query_canceled THEN NULL; END; END LOOP; END $$"
    )
}

/// The pids of the server connections with `application_name` `name`,
/// sorted.
async fn backends(admin: &Client, name: &str) -> Vec<i32> {
    let sql =
        format!("select pid from pg_stat_activity where application_name = '{name}' order by pid");
    simple_rows(admin, &sql)
        .await
        .iter()
        .map(|row| row.get(0).unwrap().parse().unwrap())
        .collect()
}

// covers: R-0629, R-0650, R-0652, T-0086
#[tokio::test]
async fn a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends() {
    let mut s = scene().await;
    let app = "morm_pool_closing";
    // It keeps its share for its wait_timeout at most, longer than this test
    // takes.
    s.file(&format!(
        "{}\n[pool]\nwait_timeout = \"5m\"\n",
        database(&format!("application_name = \"{app}\"\n"))
    ));
    let (per_process, why) = budget(1).await;
    let admin = connect().await;
    // The statement dropped below can't end while this lock is held.
    let key = 7_011_008;
    simple_rows(&admin, &format!("select pg_advisory_lock({key})")).await;
    // A pool with the whole budget, two connections open.
    let old = Db::options()
        .min(2)
        .max(per_process)
        .connect()
        .await
        .unwrap();
    assert_eq!(old.__limits(), (2, per_process));
    let stuck = pid(&old).await;
    let deaf = deaf_to_cancels(key);
    wait::dropped_once(run(&old, &deaf), wait::sleeping(&admin, &deaf)).await;
    until(&old, |s| s.busy == 1 && s.idle == 1).await;
    assert_eq!(backends(&admin, app).await.len(), 2);
    // Closed, its idle connection closes at once; the one still closing
    // stays, and so does the pool's share of the budget.
    drop(old);
    wait::until("only the stuck backend left", async || {
        backends(&admin, app).await == [stuck]
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(backends(&admin, app).await, [stuck], "still closing");
    // So a pool opened next finds the budget used. It waits for the share to
    // come back, its wait_timeout at most, then keeps 1 connection over the
    // budget, loudly, and a further one is refused.
    s.file(&format!(
        "{}\n[pool]\nwait_timeout = \"500ms\"\n",
        database(&format!("application_name = \"{app}\"\n"))
    ));
    let capture = Capture::start();
    let start = Instant::now();
    let next = Db::options()
        .min(per_process)
        .max(per_process)
        .connect()
        .await
        .unwrap();
    assert_eq!(next.__limits(), (1, 1));
    assert!(start.elapsed() >= Duration::from_millis(500));
    let warnings = capture.finish();
    assert!(
        warnings.iter().any(|w| w.starts_with(&format!(
            "pool keeps 1 connection over the connection budget ({why}, {per_process} used by \
             other pools in this process, {per_process} of them a closed pool's, whose last \
             connections are still closing)"
        ))),
        "{warnings:?}"
    );
    select_1(&next).await.unwrap();
    let Err(Error::Config { message }) = Db::options().min(1).max(4).connect().await else {
        panic!("a second pool over the budget is refused");
    };
    assert!(
        message.contains("a pool with no name already keeps 1 connection over it"),
        "{message}"
    );
    // The app never holds more than the budget: the old pool's one closing
    // connection and the next pool's one. The refused pool's first
    // connection closes in the background, and its backend leaves
    // pg_stat_activity only once the server has read the Terminate, so wait
    // for it (review 2's S12-13).
    wait::until("two backends left", async || {
        backends(&admin, app).await.len() == 2
    })
    .await;
    // Once the statement can end, the connection closes and the share goes
    // back: a pool opened then gets the whole budget but the next pool's 1.
    simple_rows(&admin, &format!("select pg_advisory_unlock({key})")).await;
    backend_gone(&admin, stuck).await;
    let start = Instant::now();
    loop {
        let capture = Capture::start();
        let opened = Db::options().min(1).max(per_process).connect().await;
        let warnings = capture.finish();
        match opened {
            Ok(db) if db.__limits() == (1, per_process - 1) => {
                assert_eq!(
                    warnings,
                    [format!(
                        "pool max {per_process} lowered to {} ({why}, 1 used by other pools in \
                         this process)",
                        per_process - 1
                    )]
                );
                break;
            }
            // The cancel task may not have seen the connection end yet.
            _ => assert!(start.elapsed() < HANG, "{warnings:?}"),
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// ---------------------------------------------------------------------------
// The connection budget.

// covers: T-0044, R-0648, R-0649, R-0650, R-0652
#[tokio::test]
async fn a_pool_over_the_max_connections_budget_is_lowered_with_a_warning() {
    let mut s = scene().await;
    s.file(&database(""));
    let (per_process, why) = budget(1).await;
    // An explicit max over the budget, alone in the process.
    let capture = Capture::start();
    let db = Db::options().min(2).max(1000).connect().await.unwrap();
    assert_eq!(db.__limits(), (2, per_process));
    assert_eq!(
        capture.finish(),
        [format!("pool max 1000 lowered to {per_process} ({why})")]
    );
    select_1(&db).await.unwrap();
    drop(db);
    // processes shares the budget between processes; an explicit min over
    // it is lowered too.
    s.file(&database(
        "\n[server]\ncores = 1\n\n[pool]\nprocesses = 40\n",
    ));
    let (share, _) = budget(40).await;
    let capture = Capture::start();
    let db = Db::options().min(share + 3).connect().await.unwrap();
    assert_eq!(db.__limits(), (share, share));
    assert_eq!(
        capture.finish(),
        [
            format!(
                "pool max {} lowered to {share} ({why}, processes=40)",
                (share + 3) * 10
            ),
            format!(
                "pool min {} lowered to {share} ({why}, processes=40)",
                share + 3
            ),
        ]
    );
    assert_eq!(db.pool_stats().size, share as usize);
    drop(db);
    // Within the budget: no warning.
    let capture = Capture::start();
    let db = Db::options().min(1).max(share).connect().await.unwrap();
    assert_eq!(db.__limits(), (1, share));
    assert_eq!(capture.finish(), Vec::<String>::new());
}

// covers: T-0086, R-0650, R-0652
#[tokio::test]
async fn pools_open_in_one_process_share_the_budget() {
    let mut s = scene().await;
    // [pools.tcp] reaches the same server over TCP, the default pool by its
    // socket.
    let (tcp_host, tcp_port) = &endpoints().tcp;
    s.file(&database(&format!(
        "\n[pools.jobs]\nmax = 20\n\n[pools.tcp]\nhost = \"{tcp_host}\"\nport = {tcp_port}\n\
         sslmode = \"disable\"\nmax = 20\n"
    )));
    let (per_process, why) = budget(1).await;
    let capture = Capture::start();
    let db = Db::options()
        .min(1)
        .max(per_process - 10)
        .connect()
        .await
        .unwrap();
    assert_eq!(capture.finish(), Vec::<String>::new());
    // db.pool("tcp") beside it can't double the budget, though it reaches
    // the server another way: the budget goes by the server's identity.
    let capture = Capture::start();
    let tcp = db.pool("tcp").await.unwrap();
    assert_eq!(tcp.__limits(), (1, 10));
    assert_eq!(
        capture.finish(),
        [format!(
            "pool `tcp` max 20 lowered to 10 ({why}, {} used by other pools in this process)",
            per_process - 10
        )]
    );
    assert_eq!(value(&tcp, "select inet_server_addr() is null").await, "f");
    assert_eq!(value(&db, "select inet_server_addr() is null").await, "t");
    select_1(&tcp).await.unwrap();
    drop(tcp);
    // db.pool("jobs") the same.
    let capture = Capture::start();
    let jobs = db.pool("jobs").await.unwrap();
    assert_eq!(jobs.__limits(), (1, 10));
    assert_eq!(
        capture.finish(),
        [format!(
            "pool `jobs` max 20 lowered to 10 ({why}, {} used by other pools in this process)",
            per_process - 10
        )]
    );
    select_1(&jobs).await.unwrap();
    select_1(&db).await.unwrap();
    // A pool on another server has that server's own budget.
    let (dir, port) = second_socket();
    let other = Db::options()
        .min(1)
        .max(20)
        .connect_to(&format!(
            "postgres://{}@/postgres?host={}&port={port}",
            endpoints().user,
            dir.display()
        ))
        .await
        .unwrap();
    assert_eq!(other.__limits(), (1, 20));
    // With nothing left, one pool keeps 1 connection, over the budget, and
    // says so loudly; a further one on this server, whichever way it reaches
    // it, is refused.
    let capture = Capture::start();
    let last = db.pool("jobs").await.unwrap();
    assert_eq!(last.__limits(), (1, 1));
    let warnings = capture.finish();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[1].starts_with(&format!(
            "pool `jobs` keeps 1 connection over the connection budget ({why}, {per_process} \
             used by other pools in this process): this process's other pools on this server \
             use it all, so the server's other clients may be refused with \"too many \
             clients\""
        )),
        "{warnings:?}"
    );
    select_1(&last).await.unwrap();
    for name in ["tcp", "jobs"] {
        let Err(Error::Config { message }) = db.pool(name).await else {
            panic!("{name}: a second pool over the budget is refused");
        };
        assert!(
            message.starts_with(&format!(
                "pool `{name}` can't open: this process's other pools"
            )),
            "{message}"
        );
        assert!(
            message.contains("pool `jobs` already keeps 1 connection over it"),
            "{message}"
        );
    }
    drop(last);
    // A closed pool gives its share back.
    drop(jobs);
    let jobs = db.pool("jobs").await.unwrap();
    assert_eq!(jobs.__limits(), (1, 10));
    drop(jobs);
    drop(db);
    let capture = Capture::start();
    let jobs = Db::connect_as("jobs").await.unwrap();
    assert_eq!(jobs.__limits(), (1, 20));
    assert_eq!(capture.finish(), Vec::<String>::new());
    // db.pool names a profile that must exist.
    let Err(Error::Config { message }) = jobs.pool("nightly").await else {
        panic!("an unknown profile is refused");
    };
    assert!(message.contains("[pools.nightly]"), "{message}");
}

// covers: T-0086, R-0650
#[tokio::test]
async fn a_plain_login_role_reads_the_servers_identity_and_shares_its_budget() {
    let mut s = scene().await;
    let admin = connect().await;
    simple_rows(
        &admin,
        "do $$ begin
           if not exists (select from pg_roles where rolname = 'morm_pool_plain') then
             create role morm_pool_plain login;
           end if;
         end $$",
    )
    .await;
    // What the pool reads at login, as a role with no privileges granted:
    // CI runs this on Postgres 15 to 18.
    let e = endpoints();
    let plain = connect_to(&format!(
        "host={} port={} user=morm_pool_plain dbname=postgres",
        e.socket.0.display(),
        e.socket.1
    ))
    .await;
    let row = &simple_rows(
        &plain,
        "select (pg_catalog.pg_control_system()).system_identifier, \
         pg_catalog.pg_is_in_recovery(), \
         (select rolsuper from pg_roles where rolname = current_user)",
    )
    .await[0];
    assert!(row.get(0).unwrap().parse::<u64>().unwrap() > 0);
    assert_eq!((row.get(1), row.get(2)), (Some("f"), Some("f")));
    drop(plain);
    // A pool logged in as that role shares the budget with one logged in
    // as the tests' role: one server.
    s.file(&database(
        "\n[pools.plain]\nuser = \"morm_pool_plain\"\nmax = 20\n",
    ));
    let (per_process, why) = budget(1).await;
    let db = Db::options()
        .min(1)
        .max(per_process - 5)
        .connect()
        .await
        .unwrap();
    let capture = Capture::start();
    let plain = db.pool("plain").await.unwrap();
    assert_eq!(plain.__limits(), (1, 5));
    assert_eq!(
        capture.finish(),
        [format!(
            "pool `plain` max 20 lowered to 5 ({why}, {} used by other pools in this process)",
            per_process - 5
        )]
    );
    select_1(&plain).await.unwrap();
}

// covers: R-0650
#[tokio::test]
async fn a_role_that_cant_read_the_servers_identity_is_refused_naming_the_grant() {
    let mut s = scene().await;
    let admin = connect().await;
    simple_rows(
        &admin,
        "do $$ begin
           if not exists (select from pg_roles where rolname = 'morm_pool_plain') then
             create role morm_pool_plain login;
           end if;
         end $$",
    )
    .await;
    s.file(&database("\n[pools.plain]\nuser = \"morm_pool_plain\"\n"));
    for function in ["pg_control_system", "pg_is_in_recovery"] {
        simple_rows(
            &admin,
            &format!("revoke execute on function pg_catalog.{function}() from public"),
        )
        .await;
        let refused = Db::connect_as("plain").await;
        // Granted back before anything is checked, so a failure here leaves
        // the server as it was.
        simple_rows(
            &admin,
            &format!("grant execute on function pg_catalog.{function}() to public"),
        )
        .await;
        let Err(Error::Config { message }) = refused else {
            panic!("{function}: refused with a config error: {refused:?}");
        };
        assert!(
            message.starts_with(&format!(
                "this role can't run pg_catalog.{function}(), which morm runs at login to tell \
                 which server a pool reaches"
            )),
            "{message}"
        );
        assert!(
            message.contains(&format!(
                "GRANT EXECUTE ON FUNCTION pg_catalog.{function}() TO morm_pool_plain;"
            )),
            "{message}"
        );
        assert!(
            message.contains(&format!(
                "(the server said: permission denied for function {function} (42501))"
            )),
            "{message}"
        );
    }
    // Granted back, the role opens a pool.
    let db = Db::connect_as("plain").await.unwrap();
    select_1(&db).await.unwrap();
}

// covers: R-0650
#[tokio::test]
async fn a_role_that_cant_read_the_budget_is_refused_naming_current_setting_not_an_identity_function()
 {
    let mut s = scene().await;
    let admin = connect().await;
    simple_rows(
        &admin,
        "do $$ begin
           if not exists (select from pg_roles where rolname = 'morm_pool_plain') then
             create role morm_pool_plain login;
           end if;
         end $$",
    )
    .await;
    s.file(&database("\n[pools.plain]\nuser = \"morm_pool_plain\"\n"));
    // Each set of revoked signatures, with the ones the refusal must name.
    for (revoked, named) in [
        (&["text"][..], &["text"][..]),
        (&["text, boolean"][..], &["text, boolean"][..]),
        (
            &["text", "text, boolean"][..],
            &["text", "text, boolean"][..],
        ),
    ] {
        for signature in revoked {
            simple_rows(
                &admin,
                &format!(
                    "revoke execute on function pg_catalog.current_setting({signature}) from \
                     public"
                ),
            )
            .await;
        }
        let refused = Db::connect_as("plain").await;
        // Granted back before anything is checked, so a failure here leaves
        // the server as it was.
        for signature in revoked {
            simple_rows(
                &admin,
                &format!(
                    "grant execute on function pg_catalog.current_setting({signature}) to public"
                ),
            )
            .await;
        }
        let Err(Error::Config { message }) = refused else {
            panic!("{revoked:?}: refused with a config error: {refused:?}");
        };
        let functions = named
            .iter()
            .map(|signature| format!("pg_catalog.current_setting({signature})"))
            .collect::<Vec<_>>()
            .join(" and ");
        assert!(
            message.starts_with(&format!(
                "this role can't run {functions}, which morm runs at login to read \
                 max_connections and the reserved connection slots"
            )),
            "{message}"
        );
        let grants = named
            .iter()
            .map(|signature| {
                format!(
                    "GRANT EXECUTE ON FUNCTION pg_catalog.current_setting({signature}) TO \
                     morm_pool_plain;"
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(message.contains(&grants), "{message}");
        assert!(!message.contains("pg_control_system"), "{message}");
        assert!(!message.contains("pg_is_in_recovery"), "{message}");
        assert!(
            message.ends_with(
                "(the server said: permission denied for function current_setting (42501))"
            ),
            "{message}"
        );
    }
    // Granted back, the role opens a pool.
    let db = Db::connect_as("plain").await.unwrap();
    select_1(&db).await.unwrap();
}

// covers: R-0653
#[tokio::test]
async fn too_many_clients_is_retried_with_a_backoff_before_the_error() {
    let mut s = scene().await;
    let admin = connect().await;
    simple_rows(
        &admin,
        "do $$ begin
           if not exists (select from pg_roles where rolname = 'morm_pool_limited') then
             create role morm_pool_limited login connection limit 1;
           end if;
         end $$",
    )
    .await;
    let e = endpoints();
    s.file(&format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"morm_pool_limited\"\nname = \
         \"postgres\"\n\n[pool]\nmin = 1\nmax = 2\nwait_timeout = \"60s\"\n",
        e.socket.0.display(),
        e.socket.1
    ));
    let dsn = format!(
        "host={} port={} user=morm_pool_limited dbname=postgres",
        e.socket.0.display(),
        e.socket.1
    );
    // The role's one slot is taken: opening retries until it's free.
    let taken = connect_to(&dsn).await;
    let freed = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        drop(taken);
    });
    let start = Instant::now();
    let db = Db::connect().await.unwrap();
    assert!(
        start.elapsed() >= Duration::from_millis(400),
        "{:?}",
        start.elapsed()
    );
    freed.await.unwrap();
    select_1(&db).await.unwrap();
    // Still taken past wait_timeout: the server's error.
    s.file(&format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"morm_pool_limited\"\nname = \
         \"postgres\"\n\n[pool]\nmin = 1\nmax = 2\nwait_timeout = \"300ms\"\n",
        e.socket.0.display(),
        e.socket.1
    ));
    let start = Instant::now();
    match Db::connect().await {
        Err(Error::Connect(e)) => {
            assert_eq!(
                e.code(),
                Some(&tokio_postgres::error::SqlState::TOO_MANY_CONNECTIONS)
            );
        }
        Err(other) => panic!("expected the server's error, got {other}"),
        Ok(_) => panic!("the role's one slot was taken"),
    }
    assert!(
        start.elapsed() >= Duration::from_millis(150),
        "{:?}",
        start.elapsed()
    );
    drop(db);
}

// ---------------------------------------------------------------------------
// Failover and the health check.

/// Sets or resets `default_transaction_read_only` on the server at `dsn`
/// with ALTER SYSTEM, and waits until a new session has it: the postmaster
/// has then read its configuration again and told every session to, which
/// each does before its next statement.
async fn read_only(dsn: &str, on: bool) {
    let sql = if on {
        "alter system set default_transaction_read_only = on"
    } else {
        "alter system reset default_transaction_read_only"
    };
    let admin = connect_to(dsn).await;
    simple_rows(&admin, sql).await;
    simple_rows(&admin, "select pg_reload_conf()").await;
    let want = if on { "on" } else { "off" };
    wait::until(
        &format!("default_transaction_read_only = {want}"),
        async || {
            let new = connect_to(dsn).await;
            one(&new, "show default_transaction_read_only").await == want
        },
    )
    .await;
}

/// The second server, by its socket.
fn second_dsn() -> String {
    let (dir, port) = second_socket();
    format!(
        "host={} port={port} user={} dbname=postgres",
        dir.display(),
        endpoints().user
    )
}

// covers: T-0065, R-0642
#[tokio::test]
async fn a_connection_that_returns_25006_or_an_admin_shutdown_is_discarded() {
    let mut s = scene().await;
    s.file(&database(
        "\n[pool]\nmin = 1\nmax = 2\n\n[pools.replica]\nread_only = true\nmin = 1\nmax = 2\n",
    ));
    let admin = connect().await;
    // 25006 on a pool that isn't read_only: discarded, not reused.
    let db = Db::connect().await.unwrap();
    let first = pid(&db).await;
    run(&db, "SET default_transaction_read_only = on")
        .await
        .unwrap();
    let e = run(&db, "CREATE TEMP TABLE morm_pool_t ()")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::ReadOnly), "{e}");
    assert_eq!(db.pool_stats().size, 0, "closed, not returned");
    assert_ne!(pid(&db).await, first);
    // On a read_only pool, 25006 is a write sent to a replica: the
    // connection stays.
    let replica = db.pool("replica").await.unwrap();
    let first = pid(&replica).await;
    run(&replica, "SET default_transaction_read_only = on")
        .await
        .unwrap();
    let e = run(&replica, "CREATE TEMP TABLE morm_pool_t ()")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::ReadOnly), "{e}");
    assert_eq!(pid(&replica).await, first);
    // An admin shutdown while checked out, under a running statement: the
    // statement fails, and the connection is discarded.
    let first = pid(&db).await;
    let sleep = "SELECT pg_sleep(600)";
    let (slow, ()) = tokio::join!(run(&db, sleep), async {
        wait::sleeping(&admin, sleep).await;
        simple_rows(&admin, &format!("select pg_terminate_backend({first})")).await;
    });
    assert!(slow.is_err());
    assert_ne!(pid(&db).await, first);
}

// covers: T-0065, R-0642
#[tokio::test]
async fn after_a_primary_switch_replacements_find_the_new_primary() {
    let mut s = scene().await;
    let (dir, port) = second_socket();
    let e = endpoints();
    // The target first, then the second server, which starts as a standby
    // would: read-only.
    s.file(&format!(
        "[database]\nhost = \"{},{}\"\nport = \"{},{port}\"\nuser = \"{}\"\nname = \
         \"postgres\"\ntarget_session_attrs = \"read-write\"\n\n[pool]\nmin = 1\nmax = 2\n",
        e.socket.0.display(),
        dir.display(),
        e.socket.1,
        e.user
    ));
    let target = connect().await;
    let second = connect_to(&second_dsn()).await;
    let (target_dsn, second_dsn) = (&morm_tests::target().dsn, &second_dsn());
    read_only(target_dsn, false).await;
    read_only(second_dsn, true).await;
    let on_target = one(
        &target,
        "select extract(epoch from pg_postmaster_start_time())::text",
    )
    .await;
    let on_second = one(
        &second,
        "select extract(epoch from pg_postmaster_start_time())::text",
    )
    .await;
    assert_ne!(on_target, on_second);
    let db = Db::connect().await.unwrap();
    assert_eq!(
        value(
            &db,
            "select extract(epoch from pg_postmaster_start_time())::text"
        )
        .await,
        on_target
    );
    // The switch: the target becomes read-only and the second writable.
    read_only(second_dsn, false).await;
    read_only(target_dsn, true).await;
    let e = run(&db, "CREATE TEMP TABLE morm_pool_t ()")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::ReadOnly), "{e}");
    assert_eq!(
        value(
            &db,
            "select extract(epoch from pg_postmaster_start_time())::text"
        )
        .await,
        on_second,
        "the replacement opened on the new primary"
    );
    run(&db, "CREATE TEMP TABLE morm_pool_t ()").await.unwrap();
    read_only(target_dsn, false).await;
    read_only(second_dsn, false).await;
}

// covers: R-0626
#[tokio::test]
async fn a_closed_connection_is_replaced_at_checkout_without_an_error() {
    let mut s = scene().await;
    s.file(&database("\n[pool]\nmin = 1\nmax = 1\n"));
    let db = Db::connect().await.unwrap();
    let admin = connect().await;
    let first = pid(&db).await;
    // And the driver sees the server close it.
    wait::end_backend(&admin, first).await;
    assert_ne!(pid(&db).await, first);
}

// ---------------------------------------------------------------------------
// The statement generation.

// covers: T-0147, R-0975, R-0626
#[tokio::test]
async fn raising_the_generation_replaces_each_older_connection_once_at_checkout() {
    let mut s = scene().await;
    s.file(&database("\n[pool]\nmin = 3\nmax = 3\n"));
    let admin = connect().await;
    let db = Db::connect().await.unwrap();
    let old = pids(&db, 3).await;
    assert_eq!(db.pool_stats().replaced_stale_generation, 0);
    db.__raise_generation();
    let new = pids(&db, 3).await;
    assert!(new.iter().all(|p| !old.contains(p)), "{old:?} {new:?}");
    assert_eq!(db.pool_stats().replaced_stale_generation, 3);
    // Once each: the new ones stay.
    assert_eq!(pids(&db, 3).await, new);
    assert_eq!(db.pool_stats().replaced_stale_generation, 3);
    // A checkout with no change runs nothing on the server: over 150
    // checkouts, each running one statement through Conn::run, the server
    // logs that statement 50 times on each of the same three connections and
    // nothing else. Each session first turns on the log of every message that
    // parses, binds or runs a statement, an empty one too.
    let gate = Gate::new(connect().await);
    let on = &format!(
        "SELECT set_config('log_min_duration_statement', '0', false), 'morm_t0147 on' FROM {}",
        Gate::WAIT
    );
    let three = futures_util::future::join_all((0..3).map(|_| run(&db, on)));
    for r in gate.together(3, three).await {
        r.unwrap();
    }
    let sql = &format!("SELECT 'morm_t0147' FROM {}", Gate::WAIT);
    for _ in 0..50 {
        let three = futures_util::future::join_all((0..3).map(|_| run(&db, sql)));
        for r in gate.together(3, three).await {
            r.unwrap();
        }
    }
    let log = wait::log_so_far(&admin).await;
    for pid in &new {
        let tag = format!("[{pid}]");
        let lines: Vec<&str> = log.lines().filter(|l| l.contains(&tag)).collect();
        let on = lines.iter().rposition(|l| l.contains("'morm_t0147 on'"));
        let lines = &lines[on.expect("its log on") + 1..];
        let other: Vec<_> = lines.iter().filter(|l| !l.ends_with(sql)).collect();
        assert!(other.is_empty(), "{pid}: {other:?}");
        let runs = lines.iter().filter(|l| l.contains(" execute ")).count();
        assert_eq!(runs, 50, "{pid}: {lines:?}");
    }
    assert_eq!(db.pool_stats().replaced_stale_generation, 3);
    drop(db);
    // Behind a pooler in transaction mode it's never raised.
    s.file(&database(
        "pooler = \"transaction\"\n\n[pool]\nmin = 2\nmax = 2\n",
    ));
    let db = Db::connect().await.unwrap();
    let old = pids(&db, 2).await;
    db.__raise_generation();
    assert_eq!(pids(&db, 2).await, old);
    assert_eq!(db.pool_stats().replaced_stale_generation, 0);
}

// ---------------------------------------------------------------------------
// What morm::Pool is built on.

// covers: R-0624
#[test]
fn the_pool_is_deadpools_core_with_morms_own_manager_not_deadpool_postgres() {
    let manifest = include_str!("../../crates/morm/Cargo.toml");
    let line = manifest
        .lines()
        .find(|l| l.starts_with("deadpool ="))
        .expect("morm depends on deadpool");
    assert!(line.contains("default-features = false"), "{line}");
    assert!(line.contains("\"managed\""), "{line}");
    assert!(!manifest.lines().any(|l| l.starts_with("deadpool-postgres")));
    let lock = include_str!("../../Cargo.lock");
    assert!(lock.contains("name = \"deadpool\""));
    assert!(!lock.contains("name = \"deadpool-postgres\""));
    let pool = include_str!("../../crates/morm/src/pool.rs");
    assert!(pool.contains("impl managed::Manager for Manager"));
}
