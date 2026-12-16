//! `morm::Pool`: the generic `deadpool` crate's managed core with morm's own
//! connection manager, not `deadpool-postgres`, whose statement cache has no
//! size limit (R-0624, R-0013, proof 12).
//!
//! `deadpool` waits with timeouts, closes and resizes. morm adds the rest:
//! the health check at checkout, `PoolBusy`, the warm start, idle shrinking,
//! the limits checked when a connection returns, failover, the statement
//! generation, the counters behind `pool_stats()`, and the connection budget
//! shared by every pool this process opens on one server.
//!
//! It isn't public: everything goes through `db`, so the pool can be replaced
//! later without changing application code (R-0631).

use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use deadpool::Runtime;
use deadpool::managed::{
    self, Metrics, Object, PoolError, QueueMode, RecycleError, RecycleResult, TimeoutType,
};
use morm_core::budget::{self, BudgetInput};
use morm_core::config::{AutoCount, Config, Host, Opened, Pooler};
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, SimpleQueryMessage};

use crate::connect::Connector;
use crate::stats::PoolStats;
use crate::{Error, Result};

/// What a `recycle_when` rule sees of a connection as it returns to the pool
/// (R-0640): `Db::options().recycle_when(|c| c.queries > 50_000 || c.age >
/// Duration::from_hours(6))`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConnInfo {
    /// The queries it has run.
    pub queries: u64,
    /// How long ago it opened.
    pub age: Duration,
}

/// A `recycle_when` rule, set in code.
pub(crate) type Rule = Arc<dyn Fn(&ConnInfo) -> bool + Send + Sync>;

/// One pooled connection and what morm keeps beside it.
pub(crate) struct Slot {
    client: Client,
    /// The pool's statement generation when it opened (R-0975).
    generation: u64,
    /// The queries it has run, through [`Pooled::finished`].
    queries: u64,
    /// When it last returned to the pool, or opened, for idle shrinking.
    returned: Instant,
    /// Set by a failover error: closed when it returns, never reused.
    discard: bool,
}

/// morm's connection manager for `deadpool`.
pub(crate) struct Manager {
    connector: Connector,
    /// The statement generation (R-0975): one atomic word, read once per
    /// checkout, with no lock.
    generation: AtomicU64,
    /// How long a new connection keeps retrying "too many clients".
    wait_timeout: Duration,
    /// The total time tasks waited for a connection, in nanoseconds.
    wait_nanos: AtomicU64,
    /// Connections replaced at checkout for a stale generation.
    replaced_stale_generation: AtomicU64,
}

/// The first pause before retrying "too many clients", doubled each time up
/// to [`MAX_PAUSE`] (R-0653).
const FIRST_PAUSE: Duration = Duration::from_millis(10);
const MAX_PAUSE: Duration = Duration::from_millis(500);

impl managed::Manager for Manager {
    type Type = Slot;
    type Error = Error;

    /// Opens a connection. When the server has no slot left ("too many
    /// clients", `53300`), as when several processes share it and Postgres
    /// is the real limit, it retries with a short backoff, within the pool's
    /// `wait_timeout`, before returning the error (R-0653).
    async fn create(&self) -> Result<Slot> {
        let start = Instant::now();
        let mut pause = FIRST_PAUSE;
        loop {
            match self.connector.open().await {
                Ok(client) => {
                    return Ok(Slot {
                        client,
                        generation: self.generation.load(Ordering::Acquire),
                        queries: 0,
                        returned: Instant::now(),
                        discard: false,
                    });
                }
                Err(e) if too_many_clients(&e) && start.elapsed() + pause < self.wait_timeout => {
                    tokio::time::sleep(pause).await;
                    pause = (pause * 2).min(MAX_PAUSE);
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// The health check at checkout: `client.is_closed()`, with no query, so
    /// a checkout adds no round trip (R-0626). A connection behind the
    /// pool's statement generation is replaced too, by one atomic read
    /// (R-0975).
    async fn recycle(&self, slot: &mut Slot, _: &Metrics) -> RecycleResult<Error> {
        if slot.client.is_closed() {
            return Err(RecycleError::message("closed"));
        }
        if slot.generation < self.generation.load(Ordering::Acquire) {
            self.replaced_stale_generation
                .fetch_add(1, Ordering::Relaxed);
            return Err(RecycleError::message("behind the statement generation"));
        }
        Ok(())
    }
}

/// Whether opening failed because the server, or the role, has no
/// connection slot left.
fn too_many_clients(e: &Error) -> bool {
    matches!(e, Error::Connect(e) if e.code() == Some(&SqlState::TOO_MANY_CONNECTIONS))
}

/// Whether a statement's error means its connection must not be reused
/// (R-0642): the connection closed; an admin shutdown (`57P01`), which ends
/// the session; or, on a pool that isn't `read_only`, a read-only
/// transaction (`25006`), which after a primary switch means the server
/// became a standby. A replacement then opens through the host list, which
/// with `target_session_attrs = "read-write"` finds the new primary.
fn must_discard(e: &tokio_postgres::Error, read_only: bool) -> bool {
    e.is_closed()
        || match e.code() {
            Some(code) if *code == SqlState::ADMIN_SHUTDOWN => true,
            Some(code) if *code == SqlState::READ_ONLY_SQL_TRANSACTION => !read_only,
            _ => false,
        }
}

/// The pool behind a `Db`.
pub(crate) struct Pool {
    deadpool: managed::Pool<Manager>,
    /// Its settings, as config loading resolved them and the options set
    /// them, for `Db::__opened()`.
    opened: Opened,
    /// The config it was opened from, for `db.pool(name)`.
    config: Arc<Config>,
    /// `min` and `max` as the pool runs them: `"auto"` worked out, and
    /// lowered to the budget.
    limits: (u32, u32),
    rule: Option<Rule>,
    /// Its part of the connection budget, given back when it closes.
    share: Option<Share>,
    /// The idle-shrinking task, stopped when the pool closes.
    reaper: Option<tokio::task::AbortHandle>,
}

impl Pool {
    /// Opens a pool: checks its settings, opens its first connection, reads
    /// the server's connection budget, lowers `min` and `max` to it, and
    /// opens `min` connections (the warm start).
    pub(crate) async fn open(
        opened: Opened,
        config: Arc<Config>,
        rule: Option<Rule>,
    ) -> Result<Pool> {
        Pool::build(opened, config, rule)?.start().await
    }

    /// The pool with its settings checked and no connection open.
    pub(crate) fn build(opened: Opened, config: Arc<Config>, rule: Option<Rule>) -> Result<Pool> {
        let limits = limits(&opened)?;
        let connector = Connector::new(opened.connection.clone())?;
        let manager = Manager {
            connector,
            generation: AtomicU64::new(0),
            wait_timeout: opened.pool.wait_timeout,
            wait_nanos: AtomicU64::new(0),
            replaced_stale_generation: AtomicU64::new(0),
        };
        // The wait is never infinite: wait_timeout can't be off (R-0643).
        // Last in, first out, so a light load keeps reusing the same few
        // connections and the rest go idle and close (R-0634).
        let deadpool = managed::Pool::builder(manager)
            .max_size(1)
            .wait_timeout(Some(opened.pool.wait_timeout))
            .queue_mode(QueueMode::Lifo)
            .runtime(Runtime::Tokio1)
            .build()
            .expect("a runtime is set, the one thing building can need");
        Ok(Pool {
            deadpool,
            opened,
            config,
            limits,
            rule,
            share: None,
            reaper: None,
        })
    }

    async fn start(mut self) -> Result<Pool> {
        let first = self.deadpool.get().await.map_err(pool_error)?;
        let server = Server::read(&first.client, &self.opened.connection.hosts).await?;
        let (min, max) = self.limits;
        let (min, max, share) = fit(self.opened.name.as_deref(), &server, &self.opened, min, max);
        self.limits = (min, max);
        self.share = Some(share);
        self.deadpool.resize(max as usize);
        // The warm start: min connections, the first among them, opened at
        // once. min isn't a floor: idle ones close later (R-0638).
        let mut opening = Vec::with_capacity(min as usize);
        for _ in 1..min {
            let pool = self.deadpool.clone();
            opening.push(tokio::spawn(async move { pool.get().await }));
        }
        let mut warm = Vec::with_capacity(min as usize);
        warm.push(first);
        let mut failed = None;
        for task in opening {
            match task.await {
                Ok(Ok(object)) => warm.push(object),
                Ok(Err(e)) => failed = failed.or(Some(pool_error(e))),
                Err(e) => std::panic::resume_unwind(e.into_panic()),
            }
        }
        drop(warm);
        if let Some(e) = failed {
            return Err(e);
        }
        self.reaper = Some(self.spawn_reaper());
        Ok(self)
    }

    /// Starts the task that closes idle connections: after `idle_timeout`
    /// down to 1, and after `last_idle_timeout` the last one too, so an idle
    /// app can reach 0 (R-0634, R-0635). It runs `retain`, which takes the
    /// pool's lock and allocates, on its own timer, never on a checkout
    /// (proof 12).
    fn spawn_reaper(&self) -> tokio::task::AbortHandle {
        let idle = self.opened.pool.idle_timeout;
        let last = self.opened.pool.last_idle_timeout;
        let tick = (idle.min(last) / 4).clamp(Duration::from_millis(5), Duration::from_secs(30));
        let weak = self.deadpool.weak();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tick);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                let Some(pool) = weak.upgrade() else { return };
                reap(&pool, idle, last);
            }
        })
        .abort_handle()
    }

    /// The internal query entry point that `Conn::run` builds on (step 14):
    /// takes one connection for one statement, waiting up to `wait_timeout`
    /// for it, then `PoolBusy` (R-0629, R-0643, R-0627). The connection
    /// isn't shared: it returns to the pool when the [`Pooled`] drops.
    pub(crate) async fn checkout(&self) -> Result<Pooled<'_>> {
        let start = Instant::now();
        let got = self.deadpool.get().await;
        let waited = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.deadpool
            .manager()
            .wait_nanos
            .fetch_add(waited, Ordering::Relaxed);
        Ok(Pooled {
            object: Some(got.map_err(pool_error)?),
            pool: self,
            in_flight: false,
        })
    }

    /// Raises the statement generation, so every connection opened before
    /// is replaced at its next checkout, once each (R-0975). Behind a pooler
    /// in transaction mode it does nothing: replacing a client connection
    /// can't reach the server session that holds the stale code.
    pub(crate) fn raise_generation(&self) {
        if self.opened.connection.pooler == Pooler::Transaction {
            return;
        }
        self.deadpool
            .manager()
            .generation
            .fetch_add(1, Ordering::AcqRel);
    }

    /// The pool's counters now: plain atomics and `deadpool`'s status,
    /// always on (R-0647).
    pub(crate) fn stats(&self) -> PoolStats {
        let status = self.deadpool.status();
        let manager = self.deadpool.manager();
        let settings = &self.opened.pool;
        PoolStats {
            wait_time: Duration::from_nanos(manager.wait_nanos.load(Ordering::Relaxed)),
            busy: status.size - status.available,
            idle: status.available,
            waiting: status.waiting,
            size: status.size,
            replaced_stale_generation: manager.replaced_stale_generation.load(Ordering::Relaxed),
            stale_cooldown: settings.stale_cooldown,
            stale_cooldown_max: settings.stale_cooldown_max as usize,
            stale_pending_expiry: settings.stale_pending_expiry,
            stale_pending_max: settings.stale_pending_max as usize,
            ..PoolStats::default()
        }
    }

    /// Its settings.
    pub(crate) fn opened(&self) -> &Opened {
        &self.opened
    }

    /// The config it was opened from.
    pub(crate) fn config(&self) -> &Arc<Config> {
        &self.config
    }

    /// `min` and `max` as it runs them.
    pub(crate) fn limits(&self) -> (u32, u32) {
        self.limits
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        if let Some(reaper) = self.reaper.take() {
            reaper.abort();
        }
    }
}

/// A `deadpool` error as morm's: a wait past `wait_timeout` is `PoolBusy`
/// (R-0627); a connection that couldn't open, its own error.
fn pool_error(e: PoolError<Error>) -> Error {
    match e {
        PoolError::Backend(e) => e,
        PoolError::Timeout(TimeoutType::Wait) => Error::PoolBusy,
        // morm sets no create or recycle timeout (connect_timeout bounds an
        // open), sets a runtime and adds no hook, and closes no pool before
        // step 12.
        PoolError::Timeout(_)
        | PoolError::Closed
        | PoolError::NoRuntimeSpecified
        | PoolError::PostCreateHook(_) => unreachable!("a pool error morm never sets up: {e}"),
    }
}

/// Closes idle connections past their timeout, oldest-returned first,
/// keeping one until `last_idle_timeout`.
fn reap(pool: &managed::Pool<Manager>, idle: Duration, last: Duration) {
    let now = Instant::now();
    let mut size = pool.status().size;
    // Last in, first out: the front of the queue returned longest ago, so
    // the one kept is the most recently used.
    let removed = pool.retain(|slot, _| {
        let idle_for = now.saturating_duration_since(slot.returned);
        let close = idle_for >= last || (idle_for >= idle && size > 1);
        if close {
            size -= 1;
        }
        !close
    });
    // Dropping each client closes its connection.
    drop(removed);
}

/// `min` and `max` before the budget: `min`'s `"auto"` is 2 x `[server]
/// cores`, or this machine's when that's unset, since Postgres doesn't report
/// its cores over SQL (R-0632, R-0641); `max`'s is 10 x `min` (R-0633).
fn limits(opened: &Opened) -> Result<(u32, u32)> {
    let cores = opened.server.cores.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX))
    });
    let pool = &opened.pool;
    let mut min = match pool.min {
        AutoCount::Fixed(n) => n,
        AutoCount::Auto => cores.saturating_mul(2),
    };
    let max = match pool.max {
        AutoCount::Fixed(n) => n,
        AutoCount::Auto => min.saturating_mul(10),
    };
    if min > max {
        if let (AutoCount::Fixed(_), AutoCount::Fixed(_)) = (pool.min, pool.max) {
            return Err(Error::Config {
                message: format!(
                    "the pool's min, {min}, is above its max, {max}: set min no higher than max"
                )
                .into(),
            });
        }
        // "auto" min above a max set lower: the max is the warm start.
        min = max;
    }
    Ok((min.max(1), max.max(1)))
}

/// What the budget needs from the server, read once at startup (R-0648).
struct Server {
    max_connections: u32,
    reserved: u32,
    /// Which server it is: the hosts the pool reaches it by, so pools on one
    /// server share its budget and a pool on another, such as a replica,
    /// doesn't. Taken from the config, not asked of the server, so it stays
    /// the same across a restart.
    id: Vec<Host>,
}

impl Server {
    /// Reads `max_connections` and the reserved slots: the superuser ones,
    /// and from Postgres 16 `reserved_connections` too. Over the simple
    /// protocol, which PgBouncer in transaction mode accepts, with every
    /// function qualified.
    async fn read(client: &Client, hosts: &[Host]) -> Result<Server> {
        let messages = client
            .simple_query(
                "SELECT pg_catalog.current_setting('max_connections'), \
                 pg_catalog.current_setting('superuser_reserved_connections'), \
                 COALESCE(pg_catalog.current_setting('reserved_connections', true), '0')",
            )
            .await
            .map_err(|e| Error::Postgres(Box::new(e)))?;
        let number = |i: usize| -> u32 {
            messages
                .iter()
                .find_map(|m| match m {
                    SimpleQueryMessage::Row(row) => row.get(i),
                    _ => None,
                })
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        };
        Ok(Server {
            max_connections: number(0),
            reserved: number(1).saturating_add(number(2)),
            id: hosts.to_vec(),
        })
    }
}

/// Every pool this process has open, with its server and `max`, so pools on
/// one server share its budget (R-0650).
static SHARES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static NEXT_SHARE: AtomicU64 = AtomicU64::new(0);

struct Entry {
    server: Vec<Host>,
    id: u64,
    max: u32,
}

/// A pool's part of the budget, given back when it drops.
struct Share {
    id: u64,
}

impl Drop for Share {
    fn drop(&mut self) {
        let mut shares = SHARES.lock().unwrap_or_else(|e| e.into_inner());
        shares.retain(|e| e.id != self.id);
    }
}

/// Lowers `min` and `max` to what the budget leaves after this process's
/// other pools on the same server, with a warning for each lowered (R-0650,
/// R-0652), and records the pool's `max` against the budget.
fn fit(
    name: Option<&str>,
    server: &Server,
    opened: &Opened,
    min: u32,
    max: u32,
) -> (u32, u32, Share) {
    let budget = budget::connection_budget(&BudgetInput::new(
        server.max_connections,
        server.reserved,
        opened.pool.processes,
    ));
    let mut shares = SHARES.lock().unwrap_or_else(|e| e.into_inner());
    let used = shares
        .iter()
        .filter(|e| e.server == server.id)
        .fold(0_u32, |sum, e| sum.saturating_add(e.max));
    let left = budget.per_process.saturating_sub(used);
    // Every pool needs a connection, so one with nothing left keeps 1.
    let new_max = max.min(left).max(1);
    let new_min = min.min(new_max);
    let pool = match name {
        Some(name) => format!("pool `{name}`"),
        None => "pool".to_owned(),
    };
    let mut why = format!(
        "max_connections={}, reserved={}, margin={}",
        budget.max_connections, budget.reserved, budget.margin
    );
    if budget.processes > 1 {
        why.push_str(&format!(", processes={}", budget.processes));
    }
    if used > 0 {
        why.push_str(&format!(", {used} used by other pools in this process"));
    }
    let over = if left == 0 {
        ": the budget is used up, so this pool keeps 1 connection over it"
    } else {
        ""
    };
    if new_max < max {
        morm_core::warn::warn(format_args!(
            "{pool} max {max} lowered to {new_max} ({why}){over}"
        ));
    }
    if new_min < min {
        morm_core::warn::warn(format_args!(
            "{pool} min {min} lowered to {new_min} ({why}){over}"
        ));
    }
    let id = NEXT_SHARE.fetch_add(1, Ordering::Relaxed);
    shares.push(Entry {
        server: server.id.clone(),
        id,
        max: new_max,
    });
    (new_min, new_max, Share { id })
}

/// One connection checked out of the pool for one statement, returned when
/// it drops (R-0629). Not public API: `Conn::run` builds on it (step 14),
/// and morm's own tests reach it through `Db::__client()`.
///
/// Each statement takes the driver's client from [`Pooled::start`] and
/// hands its result to [`Pooled::finished`], which counts it and spots the
/// errors that mean the connection must go. A statement started and never
/// finished, as when a timeout drops its request, leaves the connection busy
/// on the server, so it's closed when it returns, never handed to the next
/// request (R-0629). The limits, `max_queries`, `max_lifetime` and
/// `recycle_when`, are checked only when it returns, so they never interrupt
/// work (R-0639).
///
/// It also derefs to the client, for morm's tests that only read a session's
/// settings; what runs through that isn't counted.
#[doc(hidden)]
pub struct Pooled<'p> {
    object: Option<Object<Manager>>,
    pool: &'p Pool,
    in_flight: bool,
}

impl Pooled<'_> {
    /// The client, for one statement, whose result goes to
    /// [`Pooled::finished`].
    pub fn start(&mut self) -> &Client {
        self.in_flight = true;
        &self.object.as_ref().expect("held until drop").client
    }

    /// Takes one statement's result: counts the statement and, on an error
    /// that means this connection must not be reused (R-0642), marks it to be
    /// closed when it returns. The result is handed back unchanged.
    pub fn finished<T>(
        &mut self,
        result: std::result::Result<T, tokio_postgres::Error>,
    ) -> std::result::Result<T, tokio_postgres::Error> {
        self.in_flight = false;
        let read_only = self.pool.opened.pool.read_only;
        let slot = self.slot();
        slot.queries += 1;
        if let Err(e) = &result
            && must_discard(e, read_only)
        {
            slot.discard = true;
        }
        result
    }

    fn slot(&mut self) -> &mut Slot {
        self.object.as_mut().expect("held until drop")
    }
}

impl Deref for Pooled<'_> {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.object.as_ref().expect("held until drop").client
    }
}

impl Drop for Pooled<'_> {
    /// Returns the connection, or closes it when it must go: a statement
    /// still running, a failover error, a closed connection, or a limit
    /// reached (R-0636, R-0637, R-0639, R-0640).
    fn drop(&mut self) {
        let Some(mut object) = self.object.take() else {
            return;
        };
        let pool = self.pool;
        let created = Object::metrics(&object).created;
        let slot = &mut *object;
        slot.returned = Instant::now();
        let age = slot.returned.saturating_duration_since(created);
        let settings = &pool.opened.pool;
        let retire = self.in_flight
            || slot.discard
            || slot.client.is_closed()
            || (settings.max_queries != 0 && slot.queries >= settings.max_queries)
            || settings.max_lifetime.is_some_and(|limit| age >= limit)
            || pool.rule.as_ref().is_some_and(|rule| {
                rule(&ConnInfo {
                    queries: slot.queries,
                    age,
                })
            });
        if retire {
            // Out of the pool for good; dropping the client closes it.
            drop(Object::take(object));
        }
    }
}

impl std::fmt::Debug for Pooled<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pooled").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use morm_core::config::File;

    use super::*;

    fn opened(file: &str) -> Opened {
        Config::load_from(
            Some(File {
                path: "morm.toml",
                text: file,
            }),
            &|_| None,
        )
        .unwrap()
        .open(None)
        .unwrap()
    }

    fn cores() -> u32 {
        std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
    }

    // covers: R-0632, R-0633, R-0641
    #[test]
    fn min_is_twice_the_servers_cores_or_this_machines_and_max_ten_times_min() {
        assert_eq!(limits(&opened("")).unwrap(), (2 * cores(), 20 * cores()));
        assert_eq!(
            limits(&opened("[server]\ncores = 3\n")).unwrap(),
            (6, 60),
            "[server] cores, when set, not this machine's"
        );
        assert_eq!(limits(&opened("[pool]\nmin = 4\n")).unwrap(), (4, 40));
        assert_eq!(
            limits(&opened("[pool]\nmin = 4\nmax = 7\n")).unwrap(),
            (4, 7)
        );
        // An "auto" min above a max set lower starts at the max.
        assert_eq!(
            limits(&opened("[server]\ncores = 8\n[pool]\nmax = 5\n")).unwrap(),
            (5, 5)
        );
        let Err(Error::Config { message }) = limits(&opened("[pool]\nmin = 9\nmax = 3\n")) else {
            panic!("min above max is refused");
        };
        assert!(message.contains("min, 9, is above its max, 3"), "{message}");
    }

    fn server(host: &str, max_connections: u32, reserved: u32) -> Server {
        Server {
            max_connections,
            reserved,
            id: opened(&format!("[database]\nhost = \"{host}\"\n"))
                .connection
                .hosts,
        }
    }

    // covers: R-0650, R-0652
    #[test]
    fn pools_on_one_server_share_its_budget_and_each_lowering_warns() {
        let opened = opened("");
        // A host no other test uses, so the shares are this test's alone.
        let one = server("test-fit", 100, 3);
        let capture = morm_core::warn::Capture::start();
        let (min, max, first) = fit(None, &one, &opened, 10, 160);
        assert_eq!((min, max), (10, 92));
        let (min, max, second) = fit(Some("jobs"), &one, &opened, 4, 50);
        assert_eq!((min, max), (1, 1), "nothing left: 1, over the budget");
        // Another server has its own budget.
        let (_, max, third) = fit(
            Some("replica"),
            &server("test-fit-2", 100, 3),
            &opened,
            2,
            20,
        );
        assert_eq!(max, 20);
        drop(second);
        drop(first);
        // Given back when a pool closes.
        let (min, max, fourth) = fit(Some("jobs"), &one, &opened, 30, 50);
        assert_eq!((min, max), (30, 50));
        let (min, max, fifth) = fit(None, &one, &opened, 60, 160);
        assert_eq!((min, max), (42, 42));
        assert_eq!(
            capture.finish(),
            [
                "pool max 160 lowered to 92 (max_connections=100, reserved=3, margin=5)",
                "pool `jobs` max 50 lowered to 1 (max_connections=100, reserved=3, margin=5, \
                 92 used by other pools in this process): the budget is used up, so this pool \
                 keeps 1 connection over it",
                "pool `jobs` min 4 lowered to 1 (max_connections=100, reserved=3, margin=5, \
                 92 used by other pools in this process): the budget is used up, so this pool \
                 keeps 1 connection over it",
                "pool max 160 lowered to 42 (max_connections=100, reserved=3, margin=5, 50 used \
                 by other pools in this process)",
                "pool min 60 lowered to 42 (max_connections=100, reserved=3, margin=5, 50 used \
                 by other pools in this process)",
            ]
        );
        drop((third, fourth, fifth));
        // processes divides the budget.
        let opened = super::tests::opened("[pool]\nprocesses = 2\n");
        let capture = morm_core::warn::Capture::start();
        let (_, max, _share) = fit(None, &one, &opened, 2, 160);
        assert_eq!(max, 46);
        assert_eq!(
            capture.finish(),
            ["pool max 160 lowered to 46 (max_connections=100, reserved=3, margin=5, processes=2)"]
        );
    }
}
