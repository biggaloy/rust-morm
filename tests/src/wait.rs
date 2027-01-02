//! Waiting for what a test needs to have happened, instead of for a time it
//! should have taken: a slow machine then only makes the test slower.

use std::pin::pin;
use std::time::{Duration, Instant};

use tokio_postgres::Client;

use crate::{connect, server_log, simple_rows};

/// How long a wait goes on before the test fails instead of hanging. It
/// proves nothing about how long anything should take.
pub const HANG: Duration = Duration::from_secs(60);

/// Waits until `done`, asked again and again; fails after [`HANG`], naming
/// `what` it waited for.
pub async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    let start = Instant::now();
    while !done().await {
        assert!(start.elapsed() < HANG, "after {HANG:?}, still not: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// What `done` gives; fails after [`HANG`], naming `what` it waited for.
pub async fn within<F: Future>(what: &str, done: F) -> F::Output {
    match tokio::time::timeout(HANG, done).await {
        Ok(out) => out,
        Err(_) => panic!("after {HANG:?}, still not: {what}"),
    }
}

/// Whether the count `sql` returns on `client` is `n` or more.
async fn at_least(client: &Client, n: usize, sql: &str) -> bool {
    let count: usize = simple_rows(client, sql).await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap();
    count >= n
}

/// Waits until a session is inside `pg_sleep` in the statement `sql`.
pub async fn sleeping(client: &Client, sql: &str) {
    let count = format!(
        "SELECT count(*) FROM pg_stat_activity WHERE state = 'active' AND wait_event = 'PgSleep' \
         AND query = '{}'",
        sql.replace('\'', "''")
    );
    until(&format!("{sql:?} sleeping"), async || {
        at_least(client, 1, &count).await
    })
    .await;
}

/// Moves tokio's clock past `time` at once, for the timers of a test's own
/// runtime: those due go off. What's timed by the system clock isn't moved,
/// and nothing may be waiting for the server meanwhile.
pub async fn pass(time: Duration) {
    tokio::time::pause();
    tokio::time::advance(time).await;
    // The tasks the timers woke.
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    tokio::time::resume();
}

/// Waits until a session on `client`'s database waits for a lock another one
/// holds.
pub async fn blocked(client: &Client) {
    until("a session waiting for a lock", async || {
        at_least(
            client,
            1,
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() \
             AND wait_event_type = 'Lock'",
        )
        .await
    })
    .await;
}

/// Drops `call` once `ready`, as a timeout at just that moment does. The call
/// must not end by itself first.
pub async fn dropped_once<F: Future>(call: F, ready: impl Future<Output = ()>) {
    tokio::select! {
        _ = call => panic!("the call ended before it could be dropped"),
        () = ready => {}
    }
}

/// Ends backend `pid` and waits until its process is gone, so its socket is
/// closed and the driver has been told.
pub async fn end_backend(admin: &Client, pid: i32) {
    let rows = simple_rows(
        admin,
        &format!("SELECT pg_terminate_backend({pid}, {})", HANG.as_millis()),
    )
    .await;
    assert_eq!(rows[0].get(0), Some("t"), "backend {pid} never ended");
    // The task that reads that socket, woken no later than this one was.
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

/// Sets `name` to `value` for the whole target server and waits until a new
/// connection has it: the postmaster, which each one is forked from, has then
/// read its configuration again.
pub async fn set_on_server(name: &str, value: &str) {
    let admin = connect().await;
    simple_rows(&admin, &format!("ALTER SYSTEM SET {name} = {value}")).await;
    simple_rows(&admin, "SELECT pg_reload_conf()").await;
    until(&format!("{name} = {value} in new sessions"), async || {
        let new = connect().await;
        simple_rows(&new, &format!("SHOW {name}")).await[0].get(0) == Some(value)
    })
    .await;
}

/// What `read` gives of a server's log, once it holds everything logged so
/// far: `docker logs` shows a line a moment after Postgres wrote it, so this
/// logs a line of its own through `client`, a session on that server, and
/// reads the log until that line is there.
pub async fn log_up_to_now(client: &Client, read: impl Fn() -> String) -> String {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mark = format!(
        "morm log mark {}-{} ends",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    simple_rows(client, &format!("DO $$ BEGIN RAISE LOG '{mark}'; END $$")).await;
    let mut log = String::new();
    until("the server's log up to now", async || {
        log = read();
        log.contains(&mark)
    })
    .await;
    log
}

/// The target server's log so far, whole.
pub async fn log_so_far(client: &Client) -> String {
    log_up_to_now(client, server_log).await
}

/// Keeps statements running together for certain: each takes [`Gate::WAIT`]
/// and stops there until as many as the test needs are there, where a
/// `pg_sleep` in each only makes it likely. It's an advisory lock, which the
/// gate's own session holds while it's closed, so the gate must be on the
/// statements' database. It starts open.
pub struct Gate {
    client: Client,
    key: u32,
}

impl Gate {
    /// A set-returning call to put in a statement's `FROM`, or a call to put
    /// in its `SELECT`. The statement gives its share of the lock back as it
    /// ends, so it must run outside a transaction block.
    pub const WAIT: &str = "pg_advisory_xact_lock_shared(7014000)";

    /// A gate on `client`'s database.
    pub fn new(client: Client) -> Gate {
        Gate::numbered(client, 0)
    }

    /// The `n`th of several gates, each opened by itself; a statement stops
    /// at it with [`Gate::wait_at`]. The first, 0, is [`Gate::new`]'s.
    pub fn numbered(client: Client, n: u32) -> Gate {
        Gate {
            client,
            key: 7_014_000 + n,
        }
    }

    /// [`Gate::WAIT`] for the `n`th gate.
    pub fn wait_at(n: u32) -> String {
        format!("pg_advisory_xact_lock_shared({})", 7_014_000 + n)
    }

    /// Closes it, once every statement let through has ended.
    pub async fn close(&self) {
        let lock = format!("SELECT pg_advisory_lock({})", self.key);
        within("the gate closed", simple_rows(&self.client, &lock)).await;
    }

    /// Lets through those at the gate and those that come later.
    pub async fn open(&self) {
        simple_rows(
            &self.client,
            &format!("SELECT pg_advisory_unlock({})", self.key),
        )
        .await;
    }

    /// Waits until `n` statements are stopped at the gate.
    pub async fn reached(&self, n: usize) {
        let waiting = format!(
            "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND objid = {} \
             AND NOT granted AND database = (SELECT oid FROM pg_database \
             WHERE datname = current_database())",
            self.key
        );
        until(&format!("{n} statements at once"), async || {
            at_least(&self.client, n, &waiting).await
        })
        .await;
    }

    /// Runs `calls`, `n` statements that stop at this gate, and opens it once
    /// all `n` are there, each on a connection of its own.
    pub async fn together<F: Future>(&self, n: usize, calls: F) -> F::Output {
        self.close().await;
        let mut calls = pin!(calls);
        let early = tokio::select! {
            // They ended before the gate: what the test asserts next says
            // why.
            out = &mut calls => Some(out),
            () = self.reached(n) => None,
        };
        self.open().await;
        match early {
            Some(out) => out,
            None => within("the calls let through the gate", calls).await,
        }
    }
}

/// A server process that ends only once the test says, where making it slow
/// to end only makes that likely: as a session ends, its server process drops
/// the session's temporary tables, which waits for a lock another session has
/// on one of them. Until then it's in `pg_stat_activity`, and its socket is
/// open.
pub struct Exit {
    client: Client,
    /// The process.
    pub pid: i32,
}

impl Exit {
    /// Makes the function `hold_exit()`, returning 1, in `client`'s database:
    /// a session calls it to make the table its exit will wait on.
    pub async fn setup(client: &Client) {
        simple_rows(
            client,
            "CREATE OR REPLACE FUNCTION hold_exit() RETURNS int LANGUAGE plpgsql AS $$ BEGIN \
             EXECUTE format('CREATE TEMP TABLE morm_exit_%s ()', pg_backend_pid()); \
             RETURN 1; END $$",
        )
        .await;
    }

    /// A statement that makes that table and then stops at `gate`, a
    /// [`Gate::WAIT`], in one call: its session is then still in use as its
    /// exit is held.
    pub fn stopping_at(gate: &str) -> String {
        format!("DO $$ BEGIN PERFORM hold_exit(); COMMIT; PERFORM {gate}; END $$")
    }

    /// Holds the exit of `pid`, whose session has called `hold_exit()`, with
    /// `client`, a session of its own on the same database.
    pub async fn held(client: Client, pid: i32) -> Exit {
        let rows = simple_rows(
            &client,
            &format!(
                "SELECT relnamespace::regnamespace FROM pg_class WHERE relname = 'morm_exit_{pid}'"
            ),
        )
        .await;
        let schema = rows[0].get(0).expect("hold_exit() was called");
        simple_rows(
            &client,
            &format!("BEGIN; LOCK TABLE {schema}.morm_exit_{pid} IN ACCESS SHARE MODE"),
        )
        .await;
        Exit { client, pid }
    }

    /// Whether the process is on its way out, stopped at the lock.
    pub async fn has_begun(&self) -> bool {
        let sql = format!(
            "SELECT count(*) FROM pg_stat_activity WHERE pid = {} AND state = 'idle' \
             AND wait_event_type = 'Lock'",
            self.pid
        );
        // Inside the transaction that holds the lock, each look would
        // otherwise show what the first one did.
        simple_rows(&self.client, "SELECT pg_stat_clear_snapshot()").await;
        at_least(&self.client, 1, &sql).await
    }

    /// Waits until the process is on its way out, stopped at the lock.
    pub async fn begun(&self) {
        until(&format!("{} on its way out", self.pid), async || {
            self.has_begun().await
        })
        .await;
    }

    /// Lets the process end, and waits until it's gone.
    pub async fn let_go(self) {
        simple_rows(&self.client, "COMMIT").await;
        let gone = format!(
            "SELECT 1 - count(*) FROM pg_stat_activity WHERE pid = {}",
            self.pid
        );
        until(&format!("{} gone", self.pid), async || {
            at_least(&self.client, 1, &gone).await
        })
        .await;
    }
}
