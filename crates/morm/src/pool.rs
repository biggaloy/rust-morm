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

use std::collections::HashMap;
use std::ops::Deref;
use std::panic::Location;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, Instant};

use deadpool::Runtime;
use deadpool::managed::{
    self, Metrics, Object, PoolError, QueueMode, RecycleError, RecycleResult, TimeoutType,
};
use morm_core::budget::{self, BudgetInput};
use morm_core::config::{AutoCount, Config, Opened, Pooler};
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, SimpleQueryMessage};

use crate::connect::{Connector, Watch};
use crate::places::{self, DEADLINE, Got, Places, SlotPlace};
use crate::stale::{self, Checkout, ConnState, Counters, Machine, OpenedUnder, Read};
use crate::stats::{HoldStat, PoolStats};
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
    /// Taken only when it retires with a statement in flight, so its
    /// connection can end while the slot still counts against `max`.
    pub(crate) client: Option<Client>,
    /// The task driving its socket, which ends after the client drops and
    /// the server has answered everything sent.
    pub(crate) task: tokio::task::JoinHandle<()>,
    /// Whether it uses TLS, as its cancel request must.
    tls: bool,
    /// Whether it reaches the server over TCP.
    pub(crate) tcp: bool,
    /// Where its socket reached the server, where its cancel requests go.
    peer: Arc<crate::connect::Peer>,
    /// The error that closed it, kept by its task (R-0697), and where a
    /// hold's notifications go (R-1303).
    pub(crate) watch: Arc<Watch>,
    /// Its entry in [`Tasks`], removed when it drops.
    _entry: TaskEntry,
    /// Its place in the pool, kept until its server process has ended.
    pub(crate) place: SlotPlace,
    /// Its two statement caches and shape table (R-0703, R-0707).
    pub(crate) caches: crate::exec::Caches,
    /// What its messages go by way of, behind a pooler (R-0716).
    pub(crate) wire: Option<Arc<crate::wire::Wire>>,
    /// The driver's lookup statements on it, behind a pooler with the caches
    /// off.
    pub(crate) types: crate::lookup::Types,
    /// What the stale-session machine keeps for it: when it opened, what
    /// it opened under, and the two generations it last saw (R-1270).
    pub(crate) stale: ConnState,
    /// R-0981's read at open, in a pool that reaches several servers, which
    /// on the pool's first connection is its start read too.
    pub(crate) open_read: Option<Read>,
    /// The queries it has run, through [`Pooled::finished`].
    queries: u64,
    /// When it last returned to the pool, or opened, for idle shrinking.
    returned: Instant,
    /// When it opened, for `max_lifetime`: not `deadpool`'s own time, which
    /// starts again when a waiting call takes it over ([`Manager::create`]).
    opened: Instant,
    /// Set by a failover error: closed when it returns, never reused.
    pub(crate) discard: bool,
}

/// How many opens `Db::__opens()` keeps.
const OPENS: usize = 64;

/// morm's connection manager for `deadpool`.
pub(crate) struct Manager {
    connector: Connector,
    /// The stale-session machine, whose generation word holds the statement
    /// and connection generations (R-0975, R-1270): read once per checkout,
    /// with no lock.
    pub(crate) machine: Arc<Machine>,
    /// `statement_cache` and `shape_cache`.
    caches: (u32, u32),
    /// How long a new connection waits for a place and keeps retrying "too
    /// many clients".
    pub(crate) wait_timeout: Duration,
    /// The places of the pool's server processes, those still ending among
    /// them: a lock taken only when a connection opens or closes, or comes
    /// back while a call waits for one.
    pub(crate) places: Places<Free>,
    /// The pool itself, for a waiting call to look at its idle connections.
    core: std::sync::OnceLock<managed::WeakPool<Manager>>,
    /// The total time tasks waited for a connection, in nanoseconds.
    wait_nanos: AtomicU64,
    /// Connections replaced at checkout for a stale generation.
    replaced_stale_generation: AtomicU64,
    /// The connection each run used, by its id, once a test asked through
    /// `Db::__runs()`: unset otherwise, so a run checks one pointer.
    pub(crate) runs: std::sync::OnceLock<Mutex<Vec<u64>>>,
    /// The last [`OPENS`] connections opened, by id, with what each read at
    /// open found, for `Db::__opens()`: one lock taken as a connection
    /// opens, never by a query.
    pub(crate) opens: Mutex<std::collections::VecDeque<(u64, Option<OpenedUnder>)>>,
    /// Row C2's pause, once a test set it through
    /// `__private::pause_second_checkout`: unset otherwise, so a C2 checks
    /// one pointer (T-0306).
    pub(crate) c2_pause: std::sync::OnceLock<Arc<C2Pause>>,
    /// The pause before a replacement's open beside the old connection, once
    /// a test set it through `__private::pause_extra_open`: unset otherwise,
    /// so a replacement checks one pointer (review 2's S14-16).
    pub(crate) extra_pause: std::sync::OnceLock<Arc<C2Pause>>,
    /// The task of every connection open now, so `db.close()` can end the
    /// ones still busy when `shutdown_timeout` runs out.
    tasks: Arc<Tasks>,
}

/// What stops the socket task of every connection a pool has open, by id: a
/// lock taken only when a connection opens or closes, never on a checkout.
#[derive(Default)]
pub(crate) struct Tasks {
    next: AtomicU64,
    open: Mutex<OpenTasks>,
}

#[derive(Default)]
struct OpenTasks {
    /// Set by [`Tasks::end_all`]: one that opens after it ends at once.
    ended: bool,
    stops: HashMap<u64, tokio::sync::oneshot::Sender<()>>,
}

impl Tasks {
    fn add(self: &Arc<Self>, stop: tokio::sync::oneshot::Sender<()>) -> TaskEntry {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut open = self.lock();
        if open.ended {
            let _ = stop.send(());
        } else {
            open.stops.insert(id, stop);
        }
        drop(open);
        TaskEntry {
            tasks: Arc::clone(self),
            id,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, OpenTasks> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends every connection still open, and each that opens from now on, by
    /// telling its socket task to: the client sees the connection closed,
    /// the server ends the session once its statement has, and the task
    /// waits for that, at most `wait_timeout`.
    fn end_all(&self) {
        let mut open = self.lock();
        open.ended = true;
        for (_, stop) in open.stops.drain() {
            let _ = stop.send(());
        }
    }
}

/// A connection's entry in [`Tasks`], removed when the connection drops.
struct TaskEntry {
    tasks: Arc<Tasks>,
    id: u64,
}

impl Drop for TaskEntry {
    fn drop(&mut self) {
        self.tasks.lock().stops.remove(&self.id);
    }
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
    ///
    /// While the pool has `max` server processes, those of connections that
    /// have left it and haven't ended yet among them, it first waits for one
    /// to end, such as that of a connection this checkout found stale, or of
    /// one that reached a limit, closed a moment ago (R-0981), or for a
    /// connection to come back, which it takes instead of a new one
    /// (R-0643). It has what's left of the checkout's `wait_timeout` for
    /// that.
    async fn create(&self) -> Result<Slot> {
        let deadline = DEADLINE
            .try_with(|d| *d)
            .unwrap_or_else(|_| places::after(self.wait_timeout));
        let got = self
            .places
            .take(deadline, || self.idle(), |free| self.take_over(free));
        let slot = match got.await? {
            Got::Place(place) => self.open_slot(Retry::Checkout(deadline), place).await?,
            Got::Back(slot) => slot,
        };
        // `db.close()` ran out its `shutdown_timeout` while it opened, and
        // has told it to close (R-1304).
        if self.places.is_closed() {
            return Err(Error::PoolClosed);
        }
        Ok(slot)
    }

    /// The health check at checkout: `client.is_closed()`, with no query, so
    /// a checkout adds no round trip (R-0626). A connection behind the
    /// pool's statement generation is replaced too, by one atomic read
    /// (R-0975).
    async fn recycle(&self, slot: &mut Slot, _: &Metrics) -> RecycleResult<Error> {
        self.usable(slot).map_err(RecycleError::message)
    }
}

/// What an open does when the server has no slot left ("too many clients",
/// `53300`).
#[derive(Clone, Copy)]
pub(crate) enum Retry {
    /// Returns the error at once, as a replacement beside an old connection
    /// does (R-0981).
    No,
    /// Tries again until then, with a short backoff (R-0653).
    Until(tokio::time::Instant),
    /// The same, for a checkout: before each try it takes an idle connection
    /// instead, if one came back meanwhile (R-0643).
    Checkout(tokio::time::Instant),
}

/// A connection that came back to the pool while a call waited for one.
pub(crate) enum Free {
    /// As its user gave it back: dropping it puts it with the idle ones.
    Returned(Object<Manager>),
    /// Taken from the idle ones.
    Idle(Slot),
}

impl From<Object<Manager>> for Free {
    fn from(object: Object<Manager>) -> Free {
        Free::Returned(object)
    }
}

impl Manager {
    /// Takes one of the pool's idle connections, if it has any.
    fn idle(&self) -> Option<Free> {
        let pool = self.core.get()?.upgrade()?;
        let mut found = false;
        let mut out = pool.retain(|_, _| std::mem::replace(&mut found, true));
        out.removed.pop().map(Free::Idle)
    }

    /// Takes one that came back out of the pool, for the call to put in its
    /// own slot, or closes it when it can't be handed out.
    fn take_over(&self, free: Free) -> Option<Slot> {
        let mut slot = match free {
            Free::Returned(object) => Object::take(object),
            Free::Idle(slot) => slot,
        };
        self.usable(&mut slot).is_ok().then_some(slot)
    }

    /// Whether a pooled connection can be handed out, or why it can't.
    fn usable(&self, slot: &mut Slot) -> std::result::Result<(), &'static str> {
        if slot.client.as_ref().is_none_or(Client::is_closed) {
            return Err("closed");
        }
        match self.machine.checkout(&mut slot.stale) {
            Checkout::Replace => {
                self.replaced_stale_generation
                    .fetch_add(1, Ordering::Relaxed);
                return Err("behind the connection generation");
            }
            Checkout::Clear => slot.caches.clear(),
            Checkout::Keep => {}
        }
        Ok(())
    }

    /// Waits until the server has closed a connection whose client was just
    /// dropped, by its socket task's end, at most the pool's
    /// `wait_timeout`: so a connection opened next in its place never
    /// finds the old server process still counted against the budget,
    /// `max_connections` or the role's `CONNECTION LIMIT` (review 3's
    /// S14-22). Once the pool has closed none opens, so it doesn't wait.
    pub(crate) async fn closed(&self, task: &mut tokio::task::JoinHandle<()>) {
        if !task.is_finished() {
            let mut ended = std::pin::pin!(tokio::time::timeout(self.wait_timeout, task));
            let mut closing = std::pin::pin!(self.places.closed());
            std::future::poll_fn(|cx| {
                if ended.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(());
                }
                closing.as_mut().poll(cx)
            })
            .await;
        }
    }

    /// Opens a connection in `place`, with `retry` for "too many clients". In
    /// a pool that reaches several servers straight to Postgres it reads
    /// `<n>` on the connection before any call runs on it, R-0981's read at
    /// open, and the open fails if that read does. One that fails or is
    /// dropped counts as a connection that closed then: its place, and the
    /// extra on it, are kept until its server process has ended, at most
    /// `wait_timeout`.
    pub(crate) async fn open_slot(&self, retry: Retry, place: SlotPlace) -> Result<Slot> {
        let (until, checkout) = match retry {
            Retry::No => (None, false),
            Retry::Until(until) => (Some(until), false),
            Retry::Checkout(until) => (Some(until), true),
        };
        let mut pause = FIRST_PAUSE;
        let link = loop {
            match self.connector.open_in(place.place()).await {
                Ok(link) => break link,
                Err(e)
                    if too_many_clients(&e)
                        && until
                            .is_some_and(|until| tokio::time::Instant::now() + pause < until) =>
                {
                    tokio::time::sleep(pause).await;
                    let mut idle = std::iter::from_fn(|| checkout.then(|| self.idle())?);
                    if let Some(slot) = idle.find_map(|free| self.take_over(free)) {
                        return Ok(slot);
                    }
                    pause = (pause * 2).min(MAX_PAUSE);
                }
                Err(e) => return Err(e),
            }
        };
        let cfg = &self.machine.cfg;
        let open_read = if cfg.several && !cfg.pooled {
            Some(read_or_error(&link.client).await?)
        } else {
            None
        };
        let under = open_read.as_ref().map(OpenedUnder::from_read);
        let now = Instant::now();
        {
            let mut opens = self.opens.lock().unwrap_or_else(|e| e.into_inner());
            if opens.len() == OPENS {
                opens.pop_front();
            }
            opens.push_back((link.watch.id, under));
        }
        Ok(Slot {
            client: Some(link.client),
            _entry: self.tasks.add(link.stop),
            task: link.task,
            tls: link.tls,
            tcp: link.tcp,
            peer: link.peer,
            watch: link.watch,
            place,
            wire: link.wire,
            caches: crate::exec::Caches::new(self.caches.0, self.caches.1),
            types: crate::lookup::Types::default(),
            stale: self.machine.conn_state(under),
            open_read,
            queries: 0,
            returned: now,
            opened: now,
            discard: false,
        })
    }
}

/// The stale-session machine's servers bit for a pool, set once as it
/// starts from its settings, its URL and fields merged (R-1289).
fn servers_bit(opened: &Opened) -> bool {
    stale::several(
        opened.pool.servers,
        opened.pool.read_only,
        opened.connection.hosts.len(),
        opened.connection.target_session_attrs,
    )
}

/// Reads `<n>` on a connection, R-0981's one statement, or its error.
async fn read_or_error(client: &Client) -> Result<Read> {
    let messages = client
        .simple_query(stale::READ_N)
        .await
        .map_err(crate::__private::pg_error)?;
    Ok(messages
        .iter()
        .find_map(|m| match m {
            SimpleQueryMessage::Row(row) => {
                Some(Read::parse(row.get(0), row.get(1), row.get(2), row.get(3)))
            }
            _ => None,
        })
        .unwrap_or(Read::parse(None, None, None, None)))
}

impl Slot {
    pub(crate) fn client(&self) -> &Client {
        self.client.as_ref().expect("open until it retires")
    }

    /// Closes the connection, which has left the pool: its server process
    /// counts from now until it has ended (R-0981).
    pub(crate) fn close(&mut self) {
        drop(self.client.take());
        self.place.ending();
    }
}

/// Whether opening failed because the server, or the role, has no
/// connection slot left.
pub(crate) fn too_many_clients(e: &Error) -> bool {
    matches!(e, Error::Connect(e) if e.code() == Some(&SqlState::TOO_MANY_CONNECTIONS))
}

/// Whether a statement's error means its connection must not be reused
/// (R-0642): the connection closed; an admin shutdown (`57P01`), or any
/// other error the server sent as `FATAL`, such as `transaction_timeout`'s
/// `25P04`, which ended the session before the socket task saw it close; or,
/// on a pool that isn't `read_only`, a read-only
/// transaction (`25006`), which after a primary switch means the server
/// became a standby. A replacement then opens through the host list, which
/// with `target_session_attrs = "read-write"` finds the new primary.
fn must_discard(e: &tokio_postgres::Error, read_only: bool) -> bool {
    use tokio_postgres::error::Severity;
    e.is_closed()
        || e.as_db_error().is_some_and(|db| {
            matches!(
                db.parsed_severity(),
                Some(Severity::Fatal | Severity::Panic)
            )
        })
        || match e.code() {
            Some(code) if *code == SqlState::ADMIN_SHUTDOWN => true,
            Some(code) if *code == SqlState::READ_ONLY_SQL_TRANSACTION => !read_only,
            _ => false,
        }
}

/// Row C2's pause, for morm's tests: each C2 call stops after it gives its
/// connection back and before it checks out again, until the test releases
/// it, so a test can choose which server session the second run can reach
/// (T-0306). The same pause stops a replacement before it opens the
/// momentary extra, so a test can drop its call there (review 2's S14-16).
/// Not public API.
pub struct C2Pause {
    reached: tokio::sync::Semaphore,
    go: tokio::sync::Semaphore,
}

impl Default for C2Pause {
    fn default() -> Self {
        C2Pause {
            reached: tokio::sync::Semaphore::new(0),
            go: tokio::sync::Semaphore::new(0),
        }
    }
}

impl C2Pause {
    pub(crate) async fn wait(&self) {
        self.reached.add_permits(1);
        if let Ok(p) = self.go.acquire().await {
            p.forget();
        }
    }

    /// Waits until a C2 call has stopped at the pause.
    pub async fn reached(&self) {
        if let Ok(p) = self.reached.acquire().await {
            p.forget();
        }
    }

    /// Lets one stopped C2 call go on.
    pub fn release(&self) {
        self.go.add_permits(1);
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
    /// `min` and `max` as the pool started with them: `"auto"` worked out,
    /// and lowered to the budget.
    limits: (u32, u32),
    rule: Option<Rule>,
    /// Its part of the connection budget, which comes back once it has
    /// closed and its server processes have ended (R-0650). Taken out as the
    /// pool closes.
    share: Mutex<Option<Share>>,
    /// The idle-shrinking task, and the one that raises `max`, if it has
    /// one, stopped when the pool closes.
    tasks: Vec<tokio::task::AbortHandle>,
    /// What the pool shares with its held connections, which don't borrow
    /// it.
    shared: Arc<Shared>,
}

/// What a pool shares with its held connections (R-0450, R-0700).
pub(crate) struct Shared {
    /// Set by `db.close()`: no checkout or hold starts after it.
    closing: AtomicBool,
    /// `max_holds` as the pool runs it: `"auto"` is a quarter of `max`, at
    /// least 1, worked out from `max` after the budget lowered it.
    max_holds: AtomicUsize,
    /// Each hold now, oldest first: one lock, taken when a hold starts or
    /// ends and by `pool_stats()`, never by a query.
    holds: Mutex<Vec<HoldEntry>>,
    next_hold: AtomicU64,
}

/// One hold, in [`Shared`].
struct HoldEntry {
    id: u64,
    since: Instant,
    created_at: &'static Location<'static>,
}

impl Shared {
    fn holds(&self) -> std::sync::MutexGuard<'_, Vec<HoldEntry>> {
        self.holds.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Counts a new hold, or refuses it with `PoolBusy` past `max_holds`
    /// (R-0450), or with `PoolClosed` once the pool is closing (R-1304). Its
    /// id, for [`Shared::end_hold`].
    pub(crate) fn start_hold(&self, created_at: &'static Location<'static>) -> Result<u64> {
        if self.closing.load(Ordering::Acquire) {
            return Err(Error::PoolClosed);
        }
        let mut holds = self.holds();
        if holds.len() >= self.max_holds.load(Ordering::Relaxed) {
            return Err(Error::PoolBusy);
        }
        let id = self.next_hold.fetch_add(1, Ordering::Relaxed);
        holds.push(HoldEntry {
            id,
            since: Instant::now(),
            created_at,
        });
        Ok(id)
    }

    /// Stops counting a hold.
    pub(crate) fn end_hold(&self, id: u64) {
        self.holds().retain(|h| h.id != id);
    }

    /// Whether a hold is still counted.
    pub(crate) fn holding(&self, id: u64) -> bool {
        self.holds().iter().any(|h| h.id == id)
    }

    /// Whether `db.close()` has started.
    pub(crate) fn closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    /// Each hold's age and where it was created, oldest first (R-0700).
    fn hold_stats(&self) -> Vec<HoldStat> {
        let now = Instant::now();
        self.holds()
            .iter()
            .map(|h| HoldStat {
                age: now.saturating_duration_since(h.since),
                created_at: h.created_at,
            })
            .collect()
    }
}

/// `max_holds` from its setting and the pool's `max`: `"auto"` is a quarter
/// of `max`, at least 1 (R-0450).
fn max_holds(setting: AutoCount, max: u32) -> usize {
    match setting {
        AutoCount::Fixed(n) => n as usize,
        AutoCount::Auto => (max / 4).max(1) as usize,
    }
}

/// Has the pool run with `max`, already counted against the budget.
fn resize(deadpool: &managed::Pool<Manager>, shared: &Shared, holds: AutoCount, max: u32) {
    shared
        .max_holds
        .store(max_holds(holds, max), Ordering::Relaxed);
    deadpool.manager().places.resize(max as usize);
    deadpool.resize(max as usize);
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
        let settings = &opened.pool;
        let pooled = opened.connection.pooler == Pooler::Transaction;
        let caches_on = settings.statement_cache > 0 || settings.shape_cache > 0;
        let connector = Connector::new(opened.connection.clone())?
            .waiting_up_to(opened.pool.wait_timeout)
            .watching(pooled);
        let machine = Arc::new(Machine::new(stale::Cfg {
            pooled,
            marker: pooled && caches_on,
            several: servers_bit(&opened),
            cooldown: settings.stale_cooldown,
            cooldown_max: settings.stale_cooldown_max as usize,
            pending_expiry: settings.stale_pending_expiry,
            pending_max: settings.stale_pending_max as usize,
        }));
        let manager = Manager {
            connector,
            machine,
            caches: (settings.statement_cache, settings.shape_cache),
            wait_timeout: opened.pool.wait_timeout,
            places: Places::new(1, opened.pool.wait_timeout),
            core: std::sync::OnceLock::new(),
            wait_nanos: AtomicU64::new(0),
            replaced_stale_generation: AtomicU64::new(0),
            runs: std::sync::OnceLock::new(),
            opens: Mutex::default(),
            c2_pause: std::sync::OnceLock::new(),
            extra_pause: std::sync::OnceLock::new(),
            tasks: Arc::default(),
        };
        let shared = Arc::new(Shared {
            closing: AtomicBool::new(false),
            max_holds: AtomicUsize::new(max_holds(opened.pool.max_holds, limits.1)),
            holds: Mutex::new(Vec::new()),
            next_hold: AtomicU64::new(0),
        });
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
        let _ = deadpool.manager().core.set(deadpool.weak());
        Ok(Pool {
            deadpool,
            opened,
            config,
            limits,
            rule,
            share: Mutex::new(None),
            tasks: Vec::new(),
            shared,
        })
    }

    async fn start(mut self) -> Result<Pool> {
        // Behind PgBouncer, max_connections is Postgres's limit, not the real
        // one, PgBouncer's pool size, which morm can't see: no budget is kept
        // (R-0675). Otherwise the first connection counts before it opens, so
        // none is ever open that the budget doesn't know of (R-0650). Both
        // its waits together are one `wait_timeout`.
        let mut waits = self.opened.pool.wait_timeout;
        if self.opened.connection.pooler != Pooler::Transaction {
            let start = tokio::time::Instant::now();
            let share = Share::starting(places::after(waits)).await;
            waits = waits.saturating_sub(start.elapsed());
            self.share = Mutex::new(Some(share));
        }
        let mut first = self.deadpool.get().await.map_err(pool_error)?;
        // The start read of <n>, on the first connection, in both modes and
        // with the caches on or off, before any call reaches the gate; one
        // that fails fails the pool's start with its error (R-1270, R-1246).
        // Step 41 folds it into its startup statement; in a pool that
        // reaches several servers it's that connection's read at open.
        {
            let machine = &self.deadpool.manager().machine;
            let ticket = machine.ticket();
            let read = match first.open_read.take() {
                Some(r) => r,
                None => read_or_error(first.client()).await?,
            };
            machine.arrive(ticket, Some(&read));
        }
        let Fitted { min, max, more } = if self.opened.connection.pooler == Pooler::Transaction {
            // No startup adjustment: max was set explicitly (R-0675).
            let (zone, strings) = read_zone(first.client()).await?;
            check_zone(&zone, &self.opened)?;
            check_strings(&strings, &self.opened)?;
            let (min, max) = self.limits;
            Fitted { min, max, more: 0 }
        } else {
            let server = Server::read(first.client()).await?;
            check_zone(&server.zone, &self.opened)?;
            check_strings(&server.strings, &self.opened)?;
            let (min, max) = self.limits;
            let id = self.with_share(|share| share.id).expect("set above");
            fit_waiting(id, &server, &self.opened, min, max, places::after(waits)).await?
        };
        self.limits = (min, max);
        resize(
            &self.deadpool,
            &self.shared,
            self.opened.pool.max_holds,
            max,
        );
        if more > 0 {
            self.tasks.push(self.spawn_grower(more));
        }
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
        self.tasks.push(self.spawn_reaper());
        Ok(self)
    }

    /// Starts the task that raises `max` by up to `more` as the logins the
    /// pool was sized beside turn out to be elsewhere, or end. It's done
    /// once the last of them has, or the pool closes.
    fn spawn_grower(&self, mut more: u32) -> tokio::task::AbortHandle {
        let id = self.with_share(|share| share.id).expect("it's open");
        let (weak, shared) = (self.deadpool.weak(), Arc::clone(&self.shared));
        let holds = self.opened.pool.max_holds;
        tokio::spawn(async move {
            loop {
                let back = EXTRAS_BACK.notified();
                let mut back = std::pin::pin!(back);
                back.as_mut().enable();
                let (max, done) = grow(&mut shares(), id, &mut more);
                if let Some(max) = max {
                    let Some(pool) = weak.upgrade() else { return };
                    resize(&pool, &shared, holds, max);
                }
                if done {
                    return;
                }
                match first_back() {
                    Some(first) => drop(tokio::time::timeout_at(first, back).await),
                    None => back.await,
                }
            }
        })
        .abort_handle()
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
        Ok(Pooled {
            object: Some(take(&self.deadpool, &self.shared).await?),
            pool: self,
            in_flight: false,
        })
    }

    /// The pool side of `db.close()`: stops new checkouts and holds, waits up
    /// to `shutdown_timeout` for every connection checked out, held ones
    /// among them, to come back or be released, then closes every
    /// connection, ending any still busy. It doesn't wait for their server
    /// processes, which keep its part of the budget until they end.
    pub(crate) async fn close(&self) {
        self.shared.closing.store(true, Ordering::Release);
        for task in &self.tasks {
            task.abort();
        }
        let deadline = Instant::now() + self.opened.pool.shutdown_timeout;
        loop {
            let status = self.deadpool.status();
            if status.size == status.available || Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(CLOSE_POLL).await;
        }
        // The idle ones close now, and every one checked out closes when it
        // comes back: a closed deadpool keeps nothing.
        self.deadpool.close();
        self.deadpool.manager().places.close(false);
        self.deadpool.manager().tasks.end_all();
        self.give_share();
    }

    /// Gives its part of the budget back once its places have closed: at
    /// once, or when its server processes have ended, each `wait_timeout`
    /// from now at the latest. Until then a pool that starts may wait for
    /// it.
    fn give_share(&self) {
        let share = self.share.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(share) = share {
            share.closing(self.deadpool.manager().places.counting());
        }
    }

    /// The pool's `deadpool` core, which a held connection keeps to take a
    /// new connection after losing one.
    pub(crate) fn core(&self) -> &managed::Pool<Manager> {
        &self.deadpool
    }

    /// What the pool shares with its held connections.
    pub(crate) fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// Its part of the connection budget, until it closes.
    fn with_share<R>(&self, f: impl FnOnce(&Share) -> R) -> Option<R> {
        let share = self.share.lock().unwrap_or_else(|e| e.into_inner());
        share.as_ref().map(f)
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
            .machine
            .raise_connection_generation();
    }

    /// The pool's counters now: plain atomics and `deadpool`'s status,
    /// always on (R-0647).
    pub(crate) fn stats(&self) -> PoolStats {
        let status = self.deadpool.status();
        let manager = self.deadpool.manager();
        let settings = &self.opened.pool;
        let c = &manager.machine.counters;
        let (pending_entries, cool_down_entries) = manager.machine.table_sizes();
        PoolStats {
            wait_time: Duration::from_nanos(manager.wait_nanos.load(Ordering::Relaxed)),
            busy: status.size - status.available,
            idle: status.available,
            waiting: status.waiting,
            size: status.size,
            holds: self.shared.hold_stats(),
            replaced_stale_generation: manager.replaced_stale_generation.load(Ordering::Relaxed),
            stale_statements: Counters::get(&c.stale_statements),
            pending_unnamed_direct: Counters::get(&c.pending_unnamed_direct),
            pending_unnamed_pooler: Counters::get(&c.pending_unnamed_pooler),
            stale_epochs: Counters::get(&c.stale_epochs),
            stale_replacements: Counters::get(&c.stale_replacements),
            pool_actions_taken: Counters::get(&c.actions_taken),
            pool_actions_deferred: Counters::get(&c.actions_deferred),
            salts_added: Counters::get(&c.salts_added),
            markers_adopted: Counters::get(&c.markers_adopted),
            pending_entries,
            cool_down_entries,
            marker: manager.machine.marker_stat(),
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
        (self.limits.0, self.deadpool.manager().places.max() as u32)
    }

    /// The connections opened since the last call, at most the last
    /// [`OPENS`], by id, oldest first, each with `<n>`, the comment row's
    /// `xmin` and `C` from its read at open, or none with no read at open.
    pub(crate) fn opens(&self) -> Vec<(u64, Option<crate::__private::Under>)> {
        let mut opens = self
            .deadpool
            .manager()
            .opens
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        opens
            .drain(..)
            .map(|(id, u)| (id, u.map(|u| (u.n, u.xmin, u.c))))
            .collect()
    }

    /// Sets row C2's pause on this pool, once; the same one after.
    pub(crate) fn c2_pause(&self) -> Arc<C2Pause> {
        Arc::clone(
            self.deadpool
                .manager()
                .c2_pause
                .get_or_init(|| Arc::new(C2Pause::default())),
        )
    }

    /// Sets the pause before a replacement's open of the extra on this pool,
    /// once; the same one after.
    pub(crate) fn extra_pause(&self) -> Arc<C2Pause> {
        Arc::clone(
            self.deadpool
                .manager()
                .extra_pause
                .get_or_init(|| Arc::new(C2Pause::default())),
        )
    }

    /// The clock this pool's stale windows run on, in a test's hands.
    pub(crate) fn stale_clock(&self) -> Arc<stale::StaleClock> {
        self.deadpool.manager().machine.test_clock()
    }

    /// Takes the momentary extra against the process's budget, as a
    /// replacement does: whether there was room.
    pub(crate) fn take_extra(&self) -> bool {
        self.with_share(Share::take_extra).unwrap_or(false)
    }

    /// Gives back an extra `take_extra` took.
    pub(crate) fn give_extra(&self) {
        self.with_share(Share::give_extra);
    }

    /// The connection each run used since the last call, by its id, oldest
    /// first; the first call starts the record and returns none.
    pub(crate) fn runs(&self) -> Vec<u64> {
        let manager = self.deadpool.manager();
        match manager.runs.get() {
            Some(runs) => std::mem::take(&mut *runs.lock().unwrap_or_else(|e| e.into_inner())),
            None => {
                let _ = manager.runs.set(Mutex::new(Vec::new()));
                Vec::new()
            }
        }
    }
}

impl Drop for Pool {
    /// Closes the pool: its idle connections close at once, and its budget
    /// share goes back once their server processes, and those of every
    /// connection it was still closing, have ended, at most `wait_timeout`
    /// from now (owner decisions, step 11's S11-8 and question 11 on #49).
    /// A hold goes on, and so does the share until its process has ended.
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        // Drops the idle connections; dropping a client closes it.
        self.deadpool.close();
        self.deadpool.manager().places.close(true);
        self.give_share();
    }
}

/// How often `db.close()` looks whether every connection has come back.
const CLOSE_POLL: Duration = Duration::from_millis(5);

/// A checkout that waits for no slot.
const AT_ONCE: managed::Timeouts = managed::Timeouts {
    wait: Some(Duration::ZERO),
    create: None,
    recycle: None,
};

/// Takes one connection out of the pool, waiting up to `wait_timeout` for
/// it, then `PoolBusy` (R-0629, R-0643, R-0627), and counts the wait. After
/// `db.close()` has started, nothing is taken, nor is one that was still
/// opening when it ran out its `shutdown_timeout`: `PoolClosed` (R-1304).
pub(crate) async fn take(
    deadpool: &managed::Pool<Manager>,
    shared: &Shared,
) -> Result<Object<Manager>> {
    if shared.closing() {
        return Err(Error::PoolClosed);
    }
    let start = Instant::now();
    // With a slot free, which is the usual case, no timer is set. A call that
    // waits for one has one deadline for that and for what follows.
    let mut got = deadpool.timeout_get(&AT_ONCE).await;
    if let Err(PoolError::Timeout(TimeoutType::Wait)) = got {
        let deadline = places::after(deadpool.manager().wait_timeout);
        got = DEADLINE.scope(deadline, deadpool.get()).await;
    }
    let waited = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
    deadpool
        .manager()
        .wait_nanos
        .fetch_add(waited, Ordering::Relaxed);
    got.map_err(pool_error)
}

/// Returns a connection to the pool: to the first call waiting for a server
/// process to end, which takes it instead of opening one, if any waits.
fn give(deadpool: &managed::Pool<Manager>, object: Object<Manager>) {
    deadpool.manager().places.give(object);
}

/// A `deadpool` error as morm's: a wait past `wait_timeout` is `PoolBusy`
/// (R-0627); a connection that couldn't open, its own error; a pool
/// `db.close()` closed has no connection to give: `PoolClosed` (R-1304).
fn pool_error(e: PoolError<Error>) -> Error {
    match e {
        PoolError::Backend(e) => e,
        PoolError::Timeout(TimeoutType::Wait) => Error::PoolBusy,
        PoolError::Closed => Error::PoolClosed,
        // morm sets no create or recycle timeout (connect_timeout bounds an
        // open), sets a runtime and adds no hook.
        PoolError::Timeout(_) | PoolError::NoRuntimeSpecified | PoolError::PostCreateHook(_) => {
            unreachable!("a pool error morm never sets up: {e}")
        }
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
    if opened.connection.pooler == Pooler::Transaction && pool.max == AutoCount::Auto {
        return Err(Error::Config {
            message: "with pooler = \"transaction\", the pool's max can't be \"auto\": \
                      Postgres's max_connections isn't the limit behind PgBouncer, its \
                      max_client_conn and pool size are, and morm can't see them. Set [pool] max \
                      (or MORM_POOL_MAX, or Db::options().max(n)) to this process's share of the \
                      PgBouncer pool size for this database and user"
                .into(),
        });
    }
    let mut min = match pool.min {
        AutoCount::Fixed(n) => n,
        AutoCount::Auto => cores.saturating_mul(2),
    };
    let max = match pool.max {
        AutoCount::Fixed(n) => n,
        AutoCount::Auto => min.saturating_mul(10),
    };
    // morm.toml and the environment refuse 0, and Db::options() too, so
    // only a hand-built Opened gets here with one.
    for (name, n) in [("min", min), ("max", max)] {
        if n == 0 {
            return Err(Error::Config {
                message: format!("the pool's {name} is 0: set it to 1 or more").into(),
            });
        }
    }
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
    Ok((min, max))
}

/// What the budget needs from the server, read once at startup (R-0648).
struct Server {
    max_connections: u32,
    reserved: u32,
    /// Which server it is, so pools on one server share its budget however
    /// they reach it: by its socket, over TCP or by another name (R-0650).
    id: ServerId,
    /// The session's `TimeZone`, read in the same statement (R-0670).
    zone: String,
    /// The session's `standard_conforming_strings`, read in the same
    /// statement (R-1221).
    strings: String,
}

/// A server as the budget tells it apart: its `system_identifier`, which
/// survives a restart and which a physical replica shares with its primary,
/// and whether it's in recovery, so a primary and its replicas keep budgets
/// of their own and replicas of one primary share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ServerId {
    system_identifier: u64,
    in_recovery: bool,
}

impl Server {
    /// Reads `max_connections`, the reserved slots (the superuser ones, and
    /// from Postgres 16 `reserved_connections` too) and the server's
    /// identity, in one statement at login. Over the simple protocol, which
    /// PgBouncer in transaction mode accepts, with every function qualified.
    ///
    /// A role that can't run a function this statement runs, as when an
    /// administrator revoked it or a hosted server removed it, opens no pool:
    /// `Error::Config` names the function the server refused, says why morm
    /// runs it and names the grant that fixes it, with the server's own
    /// message (owner decisions, step 11's S11-9 (a) and S11-11).
    async fn read(client: &Client) -> Result<Server> {
        let messages = client
            .simple_query(
                "SELECT pg_catalog.current_setting('max_connections'), \
                 pg_catalog.current_setting('superuser_reserved_connections'), \
                 COALESCE(pg_catalog.current_setting('reserved_connections', true), '0'), \
                 (pg_catalog.pg_control_system()).system_identifier, \
                 pg_catalog.pg_is_in_recovery(), \
                 pg_catalog.current_setting('TimeZone'), \
                 pg_catalog.current_setting('standard_conforming_strings')",
            )
            .await;
        let messages = match messages {
            Ok(messages) => messages,
            Err(e) => return Err(identity_error(client, e).await),
        };
        let field = |i: usize| -> Option<&str> {
            messages.iter().find_map(|m| match m {
                SimpleQueryMessage::Row(row) => row.get(i),
                _ => None,
            })
        };
        let number = |i: usize| -> u32 { field(i).and_then(|v| v.parse().ok()).unwrap_or(0) };
        Ok(Server {
            max_connections: number(0),
            reserved: number(1).saturating_add(number(2)),
            id: ServerId {
                system_identifier: field(3).and_then(|v| v.parse().ok()).unwrap_or(0),
                in_recovery: field(4) == Some("t"),
            },
            zone: field(5).unwrap_or_default().to_owned(),
            strings: field(6).unwrap_or_default().to_owned(),
        })
    }
}

/// Reads the session's `TimeZone` and `standard_conforming_strings` behind a
/// pooler, where the budget statement doesn't run (R-0675): over the simple
/// protocol, which PgBouncer in transaction mode accepts.
async fn read_zone(client: &Client) -> Result<(String, String)> {
    let messages = client
        .simple_query(
            "SELECT pg_catalog.current_setting('TimeZone'), \
             pg_catalog.current_setting('standard_conforming_strings')",
        )
        .await
        .map_err(|e| Error::Postgres(Box::new(e)))?;
    let field = |i: usize| -> String {
        messages
            .iter()
            .find_map(|m| match m {
                SimpleQueryMessage::Row(row) => row.get(i).map(str::to_owned),
                _ => None,
            })
            .unwrap_or_default()
    };
    Ok((field(0), field(1)))
}

/// Refuses a pool whose sessions report `standard_conforming_strings` other
/// than `on` (R-1221): something between morm and Postgres dropped the
/// `standard_conforming_strings=on` morm sends at startup, as PgBouncer does
/// with it in `ignore_startup_parameters`, and the role or database has it
/// off. The fragment scanner reads `'..'` as `on` reads it, so with it off a
/// backslash before a quote would hide a `$n` from the scanner, or make one
/// up.
fn check_strings(value: &str, opened: &Opened) -> Result<()> {
    if value == "on" {
        return Ok(());
    }
    let role = opened.connection.user.as_deref().unwrap_or("<role>");
    Err(Error::Config {
        message: format!(
            "this pool's sessions report standard_conforming_strings '{value}', not on: \
             something between morm and Postgres, such as PgBouncer with \
             standard_conforming_strings in its ignore_startup_parameters, dropped the \
             standard_conforming_strings=on morm sends at startup, and morm reads every '..' \
             string in SQL as on reads it, where a backslash is an ordinary character. Let the \
             pooler pass standard_conforming_strings (take it out of \
             ignore_startup_parameters), or set it on for the role: ALTER ROLE \"{}\" SET \
             standard_conforming_strings = on",
            role.replace('"', "\"\"")
        )
        .into(),
    })
}

/// The zone names a session may report and still run in UTC: those proven a
/// permanent zero offset with no daylight saving and no other history, in
/// tzdata's spelling, which Postgres reports however the zone was set (DI1,
/// DI3), and the POSIX string `UTC0` (DI4).
const UTC_NAMES: &[&str] = &[
    "UTC",
    "Etc/UTC",
    "Etc/UCT",
    "UCT",
    "Etc/Universal",
    "Universal",
    "Etc/Zulu",
    "Zulu",
    "Etc/GMT",
    "Etc/GMT0",
    "GMT0",
    "Etc/GMT+0",
    "GMT+0",
    "Etc/GMT-0",
    "GMT-0",
    "Etc/Greenwich",
    "Greenwich",
    "GMT",
    "UTC0",
];

/// Refuses a pool whose sessions report a zone other than UTC (R-0670): a
/// pooler dropped the `TimeZone=UTC` morm sends at startup, as PgBouncer
/// 1.26.1 or later does with `TimeZone` in `ignore_startup_parameters`, and
/// the session is in the role's zone, while morm reads and writes times as
/// UTC.
fn check_zone(zone: &str, opened: &Opened) -> Result<()> {
    if UTC_NAMES.contains(&zone) {
        return Ok(());
    }
    let role = opened.connection.user.as_deref().unwrap_or("<role>");
    Err(Error::Config {
        message: format!(
            "this pool's sessions report TimeZone '{zone}', not UTC: something between morm and \
             Postgres, such as PgBouncer with TimeZone in its ignore_startup_parameters, dropped \
             the TimeZone=UTC morm sends at startup, and morm reads and writes times as UTC. Let \
             the pooler pass TimeZone (take it out of ignore_startup_parameters), or set the \
             role's timezone to UTC: ALTER ROLE \"{}\" SET timezone = 'UTC'",
            role.replace('"', "\"\"")
        )
        .into(),
    })
}

/// The error for the startup statement: one a function it runs caused
/// (`42501` no privilege, `42883` no such function) is `Error::Config`,
/// naming the function the server refused, why morm runs it, the role, the
/// grant and the server's own message; when the server's message names none
/// of the statement's functions, the server's message alone, with no grant
/// (owner decision, step 11's S11-11). Any other error is the server's.
async fn identity_error(client: &Client, e: tokio_postgres::Error) -> Error {
    let Some(db) = e.as_db_error() else {
        return Error::Postgres(Box::new(e));
    };
    let code = db.code();
    if *code != SqlState::INSUFFICIENT_PRIVILEGE && *code != SqlState::UNDEFINED_FUNCTION {
        return Error::Postgres(Box::new(e));
    }
    let probe = if refused_function(db.message()).is_some() {
        // The role as the server has it, quoted as the grant needs it, and
        // whether it can run each of the statement's two current_setting
        // signatures (null when one isn't there at all).
        client
            .simple_query(
                "SELECT pg_catalog.quote_ident(pg_catalog.current_user()), \
                 pg_catalog.has_function_privilege(\
                 pg_catalog.to_regprocedure('pg_catalog.current_setting(text)'), 'EXECUTE'), \
                 pg_catalog.has_function_privilege(\
                 pg_catalog.to_regprocedure('pg_catalog.current_setting(text, boolean)'), \
                 'EXECUTE')",
            )
            .await
            .ok()
    } else {
        None
    };
    let field = |i: usize| -> Option<String> {
        probe.as_ref()?.iter().find_map(|m| match m {
            SimpleQueryMessage::Row(row) => row.get(i).map(str::to_owned),
            _ => None,
        })
    };
    Error::Config {
        message: refusal(db.message(), code.code(), [field(0), field(1), field(2)]).into(),
    }
}

/// Which of the startup statement's functions the server's message names.
/// An identifier isn't translated, so this holds under any `lc_messages`.
fn refused_function(server: &str) -> Option<&'static str> {
    ["pg_is_in_recovery", "pg_control_system", "current_setting"]
        .into_iter()
        .find(|f| server.contains(f))
}

/// The startup statement's refusal, from the server's message and code and
/// what was read after it: the role, quoted, and whether it can run
/// `current_setting(text)` and `current_setting(text, boolean)` (`t`, `f`,
/// or none when unknown or the function isn't there).
fn refusal(server: &str, code: &str, [role, text, text_bool]: [Option<String>; 3]) -> String {
    let said = format!("(the server said: {server} ({code}))");
    let Some(function) = refused_function(server) else {
        return format!(
            "the server refused the statement morm runs at login to read its connection budget \
             and tell which server a pool reaches; no pool opens without it. {said}"
        );
    };
    let role = role.unwrap_or_else(|| "<role>".to_owned());
    let (signatures, why) = if function == "current_setting" {
        // Each signature the role isn't shown to be able to run; both when
        // that couldn't be told.
        let mut signatures: Vec<&str> = [(text, "text"), (text_bool, "text, boolean")]
            .into_iter()
            .filter(|(can, _)| can.as_deref() != Some("t"))
            .map(|(_, signature)| signature)
            .collect();
        if signatures.is_empty() {
            signatures = vec!["text", "text, boolean"];
        }
        (
            signatures,
            "to read max_connections and the reserved connection slots, so pools on one server \
             share its connection budget",
        )
    } else {
        (
            vec![""],
            "to tell which server a pool reaches, so pools on one server share its connection \
             budget however they reach it",
        )
    };
    let named = signatures
        .iter()
        .map(|signature| format!("pg_catalog.{function}({signature})"))
        .collect::<Vec<_>>()
        .join(" and ");
    let grants = signatures
        .iter()
        .map(|signature| {
            format!("GRANT EXECUTE ON FUNCTION pg_catalog.{function}({signature}) TO {role};")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let it = if signatures.len() == 1 { "it" } else { "them" };
    format!(
        "this role can't run {named}, which morm runs at login {why}; no pool opens without {it}. \
         Grant {it} to the role morm logs in as: {grants} {said}"
    )
}

/// Every pool this process has open, with its server and `max`, so pools on
/// one server share its budget (R-0650).
static SHARES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static NEXT_SHARE: AtomicU64 = AtomicU64::new(0);
/// Woken whenever a momentary extra is given back or a pool's share goes,
/// for a pool whose start waits for one (review 3's S14-23, P49-4).
static EXTRAS_BACK: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Has each pool whose start waits for a share look again: a closed pool's
/// server process has ended.
pub(crate) fn share_may_be_back() {
    EXTRAS_BACK.notify_waiters();
}

/// [`SHARES`], without the closed pools that have no server process counted
/// any more.
fn shares() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    let mut shares = SHARES.lock().unwrap_or_else(|e| e.into_inner());
    let before = shares.len();
    shares.retain(|e| {
        e.closing
            .as_ref()
            .is_none_or(|closing| closing.until().is_some())
    });
    if shares.len() < before {
        share_may_be_back();
    }
    shares
}

/// When the first of the closed pools' shares comes back at the latest, if
/// any has a limit.
fn first_back() -> Option<tokio::time::Instant> {
    let shares = SHARES.lock().unwrap_or_else(|e| e.into_inner());
    shares
        .iter()
        .filter_map(|e| match e.closing.as_ref()?.until() {
            Some(until) => until,
            // Ended since the last look: look again now.
            None => Some(tokio::time::Instant::now()),
        })
        .min()
}

struct Entry {
    /// `None` until a starting pool's first connection has logged in and
    /// said which server it reached: until then it may be any.
    server: Option<ServerId>,
    id: u64,
    /// The pool's `max`, or 1 for the first connection of one that starts.
    max: u32,
    /// Its `max` isn't worked out yet.
    starting: bool,
    /// The process's budget on that server, `per_process`, once it's known.
    budget: u32,
    /// The momentary extras this pool has open beside its `max` (R-0981):
    /// counted against the budget with every pool's on the same server.
    extras: u32,
    /// Set on the one pool per server that may keep 1 connection over a
    /// used-up budget: what to call it in a refusal.
    over: Option<String>,
    /// Set once its pool has closed: the whole entry goes once none of the
    /// pool's server processes counts any more ([`shares`]).
    closing: Option<places::Counting>,
}

impl Entry {
    /// Whether it may have server processes on `server`.
    fn on(&self, server: ServerId) -> bool {
        self.server.is_none_or(|s| s == server)
    }

    /// A starting pool's first connection has logged in, on `server`. It's on
    /// no other, so a pool that waits for room on another looks again.
    fn learned(&mut self, server: ServerId, budget: u32) {
        self.budget = budget;
        if self.server.replace(server).is_none() {
            EXTRAS_BACK.notify_waiters();
        }
    }
}

/// Whether a pool that starts should wait before it opens its first
/// connection: a server that this process's pools reach has no room in its
/// budget for one more, and some of what's taken there goes by itself, as a
/// closed pool's processes and an old connection beside its replacement end.
/// Login is what tells which server a pool reaches, so each of them is asked.
/// A closed pool that never logged in may be on any of them, so it counts on
/// each. It isn't waited for with no full one: then a server that never
/// answers would hold up every start in the process (P49-16).
///
/// A pool that waits here has nothing open and nothing counted, so no pool
/// waits for it, and it waits for no pool that starts: two can't wait for each
/// other, however small the budget.
fn start_waits(shares: &[Entry]) -> bool {
    shares.iter().any(|full| match full.server {
        None => false,
        Some(server) => {
            used_on(shares, server) >= full.budget
                && shares
                    .iter()
                    .any(|e| e.on(server) && (e.closing.is_some() || e.extras > 0))
        }
    })
}

/// An open pool's part of the budget, given back when it drops, or after
/// [`closing`](Self::closing).
pub(crate) struct Share {
    id: u64,
}

impl Share {
    /// The share of a pool that starts: 1, for its first connection, which
    /// may open once this returns. It waits while [`start_waits`], until
    /// `deadline` at most.
    async fn starting(deadline: tokio::time::Instant) -> Share {
        loop {
            let back = EXTRAS_BACK.notified();
            let mut back = std::pin::pin!(back);
            back.as_mut().enable();
            {
                let mut shares = shares();
                if tokio::time::Instant::now() >= deadline || !start_waits(&shares) {
                    return Share::add(&mut shares);
                }
            }
            let until = first_back().map_or(deadline, |first| first.min(deadline));
            let _ = tokio::time::timeout_at(until, back).await;
        }
    }

    /// A starting pool's entry, its server not known.
    fn add(shares: &mut Vec<Entry>) -> Share {
        let id = NEXT_SHARE.fetch_add(1, Ordering::Relaxed);
        shares.push(Entry {
            server: None,
            id,
            max: 1,
            starting: true,
            budget: 0,
            extras: 0,
            over: None,
            closing: None,
        });
        Share { id }
    }

    /// Its pool has closed: it comes back once none of its server processes
    /// is `counting` any more. No task waits for that: each look at the
    /// table does, so a runtime that shuts down, or that nobody runs any
    /// more, holds no share for longer.
    fn closing(self, counting: places::Counting) {
        let mut all = SHARES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(me) = all.iter_mut().find(|e| e.id == self.id) {
            me.closing = Some(counting);
        }
        drop(all);
        std::mem::forget(self);
        drop(shares());
    }

    /// Takes R-0981's momentary extra against the process's budget on this
    /// pool's server, when it has room for one more connection beside every
    /// pool's `max` and every extra already open there: whether it did. One
    /// taken is given back by [`give_extra`](Self::give_extra). So pools on
    /// one server never together pass the budget (review 1's S14-7).
    pub(crate) fn take_extra(&self) -> bool {
        take_extra(self.id)
    }

    /// Gives back an extra [`take_extra`](Self::take_extra) took.
    pub(crate) fn give_extra(&self) {
        give_extra(self.id);
    }

    /// [`take_extra`](Self::take_extra) as a replacement's step takes it:
    /// what it took, given back when that drops, so a call dropped during
    /// the extra's open gives it back too (review 2's S14-16).
    /// A pool closed while an old connection's server process ends gives
    /// neither back before, since that process counts (R-0650).
    pub(crate) fn extra(&self) -> Option<ExtraBudget> {
        take_extra(self.id).then_some(ExtraBudget { id: self.id })
    }
}

fn take_extra(id: u64) -> bool {
    let mut shares = shares();
    let Some(me) = shares.iter().find(|e| e.id == id) else {
        return false;
    };
    let (Some(server), budget) = (me.server, me.budget) else {
        return false;
    };
    if used_on(&shares, server) >= budget {
        return false;
    }
    let me = shares.iter_mut().find(|e| e.id == id).expect("found");
    me.extras += 1;
    true
}

fn give_extra(id: u64) {
    let mut shares = shares();
    if let Some(me) = shares.iter_mut().find(|e| e.id == id) {
        me.extras = me.extras.saturating_sub(1);
    }
    EXTRAS_BACK.notify_waiters();
}

/// What this process's pools on `server` use of its budget: every pool's
/// `max`, every momentary extra open there now, and a starting pool's first
/// connection, wherever it may be going (R-0981, R-0650).
fn used_on(shares: &[Entry], server: ServerId) -> u32 {
    shares
        .iter()
        .filter(|e| e.on(server))
        .fold(0_u32, |sum, e| {
            sum.saturating_add(e.max).saturating_add(e.extras)
        })
}

/// One momentary extra taken against the process's budget, given back when
/// it drops: once the server process beside the pool's `max` has ended
/// (R-0981, review 2's S14-16).
pub(crate) struct ExtraBudget {
    /// Its pool's [`Share`].
    id: u64,
}

impl Drop for ExtraBudget {
    fn drop(&mut self) {
        give_extra(self.id);
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        let mut shares = SHARES.lock().unwrap_or_else(|e| e.into_inner());
        shares.retain(|e| e.id != self.id);
        EXTRAS_BACK.notify_waiters();
    }
}

/// Lowers `min` and `max` to what the budget leaves after this process's
/// other pools on the same server, with a warning for each lowered (R-0650,
/// R-0652), and records the pool's `max` against the budget, in its entry
/// `id`, which had 1 for its first connection.
///
/// With nothing left, a pool keeps 1 connection over the budget, with a
/// warning that says so; at most one pool per server may, and a further one
/// is refused with `Error::Config` (owner decision, step 11's question 1).
/// Of pools that start at once, each leaves the others the 1 connection they
/// have open, and the last ones sized may find nothing left. No pool waits
/// for one that starts, so two can't wait for each other.
///
/// A pool that would find nothing left only because of momentary extras
/// open now waits for them to be given back, each once the connection it
/// replaced has ended on the server, and never past its `wait_timeout`, then
/// is sized as any other: so no pool is marked over the budget for an
/// extra's moment (review 3's S14-23, the owner's choice (b)). It waits the
/// same for the share of a pool that has closed, which comes back once its
/// server processes have ended, when that share would lower its `max`: a
/// pool closed and opened again isn't left small for good by one slow exit
/// (P49-4). Past `deadline` it's sized with what is still taken counted.
async fn fit_waiting(
    id: u64,
    server: &Server,
    opened: &Opened,
    min: u32,
    max: u32,
    deadline: tokio::time::Instant,
) -> Result<Fitted> {
    loop {
        // Registered before the look at the table, so an extra given back
        // between the two still wakes it.
        let back = EXTRAS_BACK.notified();
        let mut back = std::pin::pin!(back);
        back.as_mut().enable();
        let may_wait = tokio::time::Instant::now() < deadline;
        if let Some(fitted) = fit_or_wait(id, server, opened, min, max, may_wait)? {
            return Ok(fitted);
        }
        let until = first_back().map_or(deadline, |first| first.min(deadline));
        let _ = tokio::time::timeout_at(until, back).await;
    }
}

/// One look at the budget table: the pool's `min` and `max`, or, with
/// `may_wait`, `None` when it would find nothing left only because of
/// momentary extras open now, or less than its `max` while a closed pool's
/// share is still to come back.
fn fit_or_wait(
    id: u64,
    server: &Server,
    opened: &Opened,
    min: u32,
    max: u32,
    may_wait: bool,
) -> Result<Option<Fitted>> {
    let name = opened.name.as_deref();
    let budget = budget::connection_budget(&BudgetInput::new(
        server.max_connections,
        server.reserved,
        opened.pool.processes,
    ));
    let mut shares = shares();
    let me = shares.iter_mut().find(|e| e.id == id).expect("starting");
    me.learned(server.id, budget.per_process);
    // The others there, one that hasn't logged in yet among them.
    let others = |e: &&Entry| e.id != id && e.on(server.id);
    let taken = |which: &dyn Fn(&Entry) -> bool| {
        let which = shares.iter().filter(others).filter(|e| which(e));
        which.fold(0_u32, |sum, e| {
            sum.saturating_add(e.max).saturating_add(e.extras)
        })
    };
    // Extras open now count as used, so a pool started during another's
    // replacement can't bring the process past its budget (review 2's
    // S14-17, the owner's choice (a)).
    let starting = taken(&|e| e.starting && e.closing.is_none());
    let learning = taken(&|e| e.server.is_none() && e.closing.is_none());
    let used = taken(&|_| true).saturating_sub(starting);
    let extras = shares
        .iter()
        .filter(others)
        .fold(0_u32, |sum, e| sum.saturating_add(e.extras));
    let left = budget.per_process.saturating_sub(used);
    if may_wait && left == 0 && extras > 0 && budget.per_process > used.saturating_sub(extras) {
        return Ok(None);
    }
    let closing = taken(&|e| e.closing.is_some());
    let left_then = budget
        .per_process
        .saturating_sub(used.saturating_sub(closing));
    // Or for its place as the one pool over the budget.
    let over_closing = left == 0
        && shares
            .iter()
            .filter(others)
            .any(|e| e.closing.is_some() && e.over.is_some());
    // What the others that start leave it, beside the connection it has.
    let room = left.saturating_sub(starting);
    // Those that haven't said which server they reached may be elsewhere. It's
    // sized with each of them taken, at once, and gets them back in `grow`:
    // waiting would have one that never answers hold up this pool (P49-17).
    // Only with nothing left is one cut off in its login waited for too.
    let cut_off = taken(&|e| e.server.is_none() && e.closing.is_some());
    let comes_back = left_then > left && (left == 0 || closing > cut_off);
    if may_wait && room < max && (comes_back || over_closing) {
        return Ok(None);
    }
    // Every pool needs a connection, so one with nothing left keeps 1.
    let new_max = max.min(room).max(1);
    let new_min = min.min(new_max);
    let over = left == 0;
    // What it gets back if they all turn out to be elsewhere.
    let more = if over {
        0
    } else {
        let elsewhere = left + cut_off;
        max.min(elsewhere.saturating_sub(starting - learning))
            .saturating_sub(new_max)
    };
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
    let used = used.saturating_add(starting);
    if used > 0 {
        why.push_str(&format!(", {used} used by other pools in this process"));
        if starting > 0 {
            why.push_str(&format!(
                ", {starting} of them the first connections of pools starting now"
            ));
        }
        if extras > 0 {
            why.push_str(&format!(
                ", {extras} of them a replacement's momentary extra open now"
            ));
        }
        if closing > 0 {
            why.push_str(&format!(
                ", {closing} of them a closed pool's, whose last connections are still closing"
            ));
        }
    }
    if over && let Some(other) = shares.iter().filter(others).find_map(|e| e.over.as_deref()) {
        return Err(Error::Config {
            message: format!(
                "{pool} can't open: this process's other pools on this server use its whole \
                 connection budget ({why}), and {other} already keeps 1 connection over it. At \
                 most one pool per server may go over: lower `max` on the pools opened before \
                 this one, or raise max_connections on the server"
            )
            .into(),
        });
    }
    if new_max < max {
        let back = if more > 0 {
            let all = new_max + more;
            format!(", up to {all} once the other pools' logins are done")
        } else {
            String::new()
        };
        morm_core::warn::warn(format_args!(
            "{pool} max {max} lowered to {new_max}{back} ({why})"
        ));
    }
    if new_min < min {
        morm_core::warn::warn(format_args!(
            "{pool} min {min} lowered to {new_min} ({why})"
        ));
    }
    if over {
        morm_core::warn::warn(format_args!(
            "{pool} keeps 1 connection over the connection budget ({why}): this process's other \
             pools on this server use it all, so the server's other clients may be refused with \
             \"too many clients\", and a further pool opened here on this server is refused. \
             Lower `max` on the other pools, or raise max_connections on the server"
        ));
    }
    let me = shares.iter_mut().find(|e| e.id == id).expect("starting");
    me.max = new_max;
    me.starting = false;
    me.over = over.then(|| match name {
        Some(name) => format!("pool `{name}`"),
        None => "a pool with no name".to_owned(),
    });
    Ok(Some(Fitted {
        min: new_min,
        max: new_max,
        more,
    }))
}

/// A pool's size from [`fit_or_wait`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fitted {
    min: u32,
    max: u32,
    /// How much more its `max` may become once the logins it was sized
    /// beside are elsewhere or have ended: [`grow`]'s.
    more: u32,
}

/// One look for the places the pool `id` was sized without, `more` of them,
/// because other pools' logins may have been on its server: takes those its
/// server's budget has room for now. Its new `max` if it took any, and
/// whether it's done: it has them all, or the pool has closed, or every login
/// has said where it is or has ended, and nothing else that is taken there
/// goes by itself.
fn grow(shares: &mut [Entry], id: u64, more: &mut u32) -> (Option<u32>, bool) {
    let me = shares.iter().find(|e| e.id == id && e.closing.is_none());
    let Some((me, server)) = me.and_then(|me| Some((me, me.server?))) else {
        return (None, true);
    };
    let room = me.budget.saturating_sub(used_on(shares, server)).min(*more);
    let goes = |e: &Entry| e.server.is_none() || e.closing.is_some() || e.extras > 0;
    let waits = shares.iter().any(|e| e.on(server) && goes(e));
    *more -= room;
    let me = shares.iter_mut().find(|e| e.id == id).expect("found");
    me.max += room;
    ((room > 0).then_some(me.max), *more == 0 || !waits)
}

/// One connection checked out of the pool for one statement, returned when
/// it drops (R-0629). Not public API: `Conn::run` builds on it (step 14),
/// and morm's own tests reach it through `Db::__client()`.
///
/// Each statement takes the driver's client from [`Pooled::start`] and
/// hands its result to [`Pooled::finished`], which counts it and spots the
/// errors that mean the connection must go. A statement started and never
/// finished, as when a timeout drops its request, leaves the connection busy
/// on the server, so it's never handed to the next request: a cancel request
/// goes for its statement, and the connection keeps its place in the pool's
/// `max`, and so in the connection budget, until it has closed (R-0629,
/// R-0650), even if the pool closes first; meanwhile `pool_stats()` counts it
/// as busy. The limits, `max_queries`, `max_lifetime` and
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
        self.object.as_ref().expect("held until drop").client()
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
        self.object.as_ref().expect("held until drop").client()
    }
}

impl Drop for Pooled<'_> {
    /// Returns the connection, or closes it when it must go: a statement
    /// still running, a failover error, a closed connection, or a limit
    /// reached (R-0636, R-0637, R-0639, R-0640). One with a statement still
    /// running is cancelled and closed by a task of its own (R-0629).
    fn drop(&mut self) {
        self.give_back();
    }
}

impl Pooled<'_> {
    /// Returns the connection to the pool, or closes it when it must go, as
    /// its drop does.
    fn give_back(&mut self) {
        let Some(mut object) = self.object.take() else {
            return;
        };
        let pool = self.pool;
        let slot = &mut *object;
        slot.returned = Instant::now();
        let age = slot.returned.saturating_duration_since(slot.opened);
        let settings = &pool.opened.pool;
        let retire = self.in_flight
            || slot.discard
            || slot.client().is_closed()
            || (settings.max_queries != 0 && slot.queries >= settings.max_queries)
            || settings.max_lifetime.is_some_and(|limit| age >= limit)
            || pool.rule.as_ref().is_some_and(|rule| {
                rule(&ConnInfo {
                    queries: slot.queries,
                    age,
                })
            });
        if !retire {
            give(&pool.deadpool, object);
            return;
        }
        if self.in_flight
            && !slot.client().is_closed()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(cancel_and_close(pool.deadpool.clone(), object));
            return;
        }
        // Out of the pool for good; dropping the client closes it.
        drop(Object::take(object));
    }
}

impl crate::exec::Hand for Pooled<'_> {
    fn slot(&mut self) -> &mut Slot {
        self.object.as_mut().expect("held until drop")
    }

    fn has_slot(&self) -> bool {
        self.object.is_some()
    }

    fn object(&mut self) -> &mut Object<Manager> {
        self.object.as_mut().expect("held until drop")
    }

    fn core(&self) -> &managed::Pool<Manager> {
        &self.pool.deadpool
    }

    fn held(&self) -> bool {
        false
    }

    fn take_extra(&self) -> Option<ExtraBudget> {
        self.pool.with_share(Share::extra).flatten()
    }

    fn in_flight(&mut self, on: bool) {
        self.in_flight = on;
    }

    fn finished(&mut self, error: Option<&tokio_postgres::Error>) {
        let read_only = self.pool.opened.pool.read_only;
        let slot = Pooled::slot(self);
        slot.queries += 1;
        if error.is_some_and(|e| must_discard(e, read_only)) {
            slot.discard = true;
        }
    }

    /// Gives the connection back first, to the first call waiting for one,
    /// then checks out as any call does, at the end of the queue and up to
    /// `wait_timeout`, taking an idle connection other than the one it gave
    /// back when there is one (R-1246's row C2). No call waits for a
    /// connection while it holds one.
    async fn checkout_again(&mut self) -> Result<()> {
        let gave = self.object.as_ref().map(|o| o.watch.id);
        self.give_back();
        if let Some(pause) = self.pool.deadpool.manager().c2_pause.get() {
            pause.wait().await;
        }
        let got = take(&self.pool.deadpool, &self.pool.shared).await?;
        let same = Some(got.watch.id) == gave;
        // Held here from now on, so a call dropped below gives it back as any
        // other does: to a call waiting for a server process to end, if any.
        self.object = Some(got);
        if same && self.pool.deadpool.status().available > 0 {
            // Another is idle: take it without waiting, and give this one
            // back.
            // Nor for a server process to end, when that one must be
            // replaced.
            let other = self.pool.deadpool.timeout_get(&AT_ONCE);
            if let Ok(other) = DEADLINE.scope(places::after(Duration::ZERO), other).await {
                let got = self.object.replace(other).expect("held since above");
                give(&self.pool.deadpool, got);
            }
        }
        Ok(())
    }
}

/// The first wait for a cancelled statement's connection to close before
/// the cancel request is sent again, doubled each time up to
/// [`MAX_CANCEL_PAUSE`].
const FIRST_CANCEL_PAUSE: Duration = Duration::from_millis(100);
const MAX_CANCEL_PAUSE: Duration = Duration::from_secs(5);

/// Closes a connection whose request was dropped mid-statement (R-0629): a
/// cancel request goes for the statement, the client drops so the connection
/// closes once the server answers, and only then does the connection leave
/// the pool, so until it has closed it still counts against the pool's `max`
/// and the connection budget (owner decision S11-1 (a)), a pool closed
/// meanwhile for at most its `wait_timeout` more (S11-8). The cancel request
/// is sent again while the connection stays open, since one that reached the
/// server before the statement started does nothing; one that finds no
/// statement running is ignored.
pub(crate) async fn cancel_and_close(pool: managed::Pool<Manager>, object: Object<Manager>) {
    let mut closing = Closing(Some(object));
    let slot = &mut **closing.0.as_mut().expect("held until the end");
    let client = slot.client.take().expect("open until it retires");
    let token = client.cancel_token();
    drop(client);
    let connector = &pool.manager().connector;
    let mut pause = FIRST_CANCEL_PAUSE;
    loop {
        connector.cancel(&token, &slot.peer, slot.tls).await;
        if tokio::time::timeout(pause, &mut slot.task).await.is_ok() {
            break;
        }
        pause = (pause * 2).min(MAX_CANCEL_PAUSE);
    }
}

/// A connection on its way out, taken out of the pool when this drops: when
/// [`cancel_and_close`] ends, or if its task is stopped first, as when the
/// runtime shuts down, so it never goes back to the pool without its client.
struct Closing(Option<Object<Manager>>);

impl Drop for Closing {
    fn drop(&mut self) {
        if let Some(object) = self.0.take() {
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

    /// A pool that starts, its first connection open on `server`.
    fn starts(server: &Server) -> Share {
        let mut shares = shares();
        let share = Share::add(&mut shares);
        // Set here, so a test in another thread never sees it on its server.
        let me = shares.last_mut().expect("added");
        me.server = Some(server.id);
        share
    }

    /// `opened`, as the pool `name`'s.
    fn named(name: Option<&str>, opened: &Opened) -> Opened {
        let mut opened = opened.clone();
        opened.name = name.map(str::to_owned);
        opened
    }

    /// Starts a pool and sizes it, or `None` if it would wait.
    fn fit_or_wait(
        name: Option<&str>,
        server: &Server,
        opened: &Opened,
        min: u32,
        max: u32,
        may_wait: bool,
    ) -> Result<Option<(u32, u32, Share)>> {
        let share = starts(server);
        let opened = named(name, opened);
        let fitted = super::fit_or_wait(share.id, server, &opened, min, max, may_wait)?;
        Ok(fitted.map(|f| (f.min, f.max, share)))
    }

    fn fit(
        name: Option<&str>,
        server: &Server,
        opened: &Opened,
        min: u32,
        max: u32,
    ) -> Result<(u32, u32, Share)> {
        Ok(fit_or_wait(name, server, opened, min, max, false)?.expect("never waits"))
    }

    async fn fit_waiting(
        name: Option<&str>,
        server: &Server,
        opened: &Opened,
        min: u32,
        max: u32,
    ) -> Result<(u32, u32, Share)> {
        let share = starts(server);
        let opened = named(name, opened);
        let deadline = places::after(opened.pool.wait_timeout);
        let fitted = super::fit_waiting(share.id, server, &opened, min, max, deadline);
        let Fitted { min, max, .. } = fitted.await?;
        Ok((min, max, share))
    }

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

    // covers: R-0632, R-0633
    #[test]
    fn a_min_or_max_of_0_is_refused_never_turned_into_1() {
        for (min, max, name) in [(0, 5, "min"), (0, 0, "min"), (1, 0, "max")] {
            let mut o = opened("");
            o.pool.min = AutoCount::Fixed(min);
            o.pool.max = AutoCount::Fixed(max);
            let Err(Error::Config { message }) = limits(&o) else {
                panic!("{min}, {max}: refused");
            };
            assert!(message.contains(&format!("{name} is 0")), "{message}");
        }
        let mut o = opened("[server]\ncores = 2\n");
        o.pool.max = AutoCount::Fixed(0);
        let Err(Error::Config { message }) = limits(&o) else {
            panic!("an auto min beside a max of 0: refused");
        };
        assert!(message.contains("max is 0"), "{message}");
    }

    /// A server with a made-up identifier no other test uses, so the shares
    /// are the test's alone.
    fn server(system_identifier: u64, in_recovery: bool, max_connections: u32) -> Server {
        Server {
            max_connections,
            reserved: 3,
            id: ServerId {
                system_identifier,
                in_recovery,
            },
            zone: "UTC".to_owned(),
            strings: "on".to_owned(),
        }
    }

    // covers: R-0650, R-0652
    #[test]
    fn pools_that_start_at_once_leave_each_other_the_connection_they_have() {
        let opened = opened("");
        let name = |n: &str| named(Some(n), &opened);
        let one = server(0x7e57_0009, false, 12);
        // A budget of 4: two pools have their first connections open.
        let (a, b) = (starts(&one), starts(&one));
        let size = |share: &Share, n: &str, server| {
            super::fit_or_wait(share.id, server, &name(n), 1, 4, true)
                .map(|fitted| fitted.map(|f| (f.min, f.max, f.more)))
        };
        let capture = morm_core::warn::Capture::start();
        // Neither waits for the other.
        assert_eq!(size(&a, "a", &one).unwrap(), Some((1, 3, 0)));
        assert!(!a.take_extra(), "b has the fourth");
        assert_eq!(size(&b, "b", &one).unwrap(), Some((1, 1, 0)));
        let why = "max_connections=12, reserved=3, margin=5";
        assert_eq!(
            capture.finish(),
            [
                format!(
                    "pool `a` max 4 lowered to 3 ({why}, 1 used by other pools in this process, \
                     1 of them the first connections of pools starting now)"
                ),
                format!(
                    "pool `b` max 4 lowered to 1 ({why}, 3 used by other pools in this process)"
                ),
            ]
        );
        // A budget of 1: each has a connection, so the first one sized is in
        // the budget, the second over it, and the third is refused.
        let two = server(0x7e57_000a, false, 9);
        let (a, b, c) = (starts(&two), starts(&two), starts(&two));
        let capture = morm_core::warn::Capture::start();
        assert_eq!(size(&a, "a", &two).unwrap(), Some((1, 1, 0)));
        assert_eq!(size(&b, "b", &two).unwrap(), Some((1, 1, 0)));
        assert!(size(&c, "c", &two).is_err());
        let warnings = capture.finish();
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(warnings[0].starts_with("pool `a` max 4 lowered to 1"));
        assert!(warnings[1].starts_with("pool `b` max 4 lowered to 1"));
        assert!(warnings[2].starts_with("pool `b` keeps 1 connection over"));
    }

    // covers: R-0650
    #[test]
    fn a_pool_gets_back_the_places_of_logins_that_were_elsewhere_and_no_more() {
        let id = |system_identifier| {
            Some(ServerId {
                system_identifier,
                in_recovery: false,
            })
        };
        let entry = |id, server, max| Entry {
            server,
            id,
            max,
            starting: server.is_none(),
            budget: 6,
            extras: 0,
            over: None,
            closing: None,
        };
        // Sized to 3 of 6, beside three logins.
        let mut shares = vec![
            entry(0, id(1), 3),
            entry(1, None, 1),
            entry(2, None, 1),
            entry(3, None, 1),
        ];
        let mut more = 3;
        assert_eq!(grow(&mut shares, 0, &mut more), (None, false));
        // One is elsewhere, and one on the same server.
        shares[1].server = id(2);
        assert_eq!(grow(&mut shares, 0, &mut more), (Some(4), false));
        shares[2].server = id(1);
        assert_eq!(grow(&mut shares, 0, &mut more), (None, false));
        // The last one is elsewhere, but an extra has its place for now.
        shares[3].server = id(2);
        shares[2].extras = 1;
        assert_eq!(grow(&mut shares, 0, &mut more), (None, false));
        shares[2].extras = 0;
        assert_eq!(grow(&mut shares, 0, &mut more), (Some(5), true));
        assert_eq!((more, used_on(&shares, id(1).unwrap())), (1, 6));
        // No more than it asked for, and nothing once it has closed.
        shares.truncate(1);
        assert_eq!(grow(&mut shares, 0, &mut more), (Some(6), true));
        shares[0].max = 3;
        assert_eq!(grow(&mut shares, 0, &mut more), (None, true));
        shares.clear();
        assert_eq!(grow(&mut shares, 0, &mut 3), (None, true));
    }

    // covers: R-0650
    #[tokio::test]
    async fn a_start_that_learns_its_server_wakes_the_pools_waiting_for_room() {
        let mut entry = Entry {
            server: None,
            id: 0,
            max: 1,
            starting: true,
            budget: 0,
            extras: 0,
            over: None,
            closing: None,
        };
        let one = server(0x7e57_000b, false, 12).id;
        let other = server(0x7e57_000c, false, 12).id;
        assert!(entry.on(one) && entry.on(other));
        let mut back = std::pin::pin!(EXTRAS_BACK.notified());
        back.as_mut().enable();
        entry.learned(one, 4);
        let woken = tokio::time::timeout(Duration::from_secs(5), back).await;
        assert!(woken.is_ok());
        assert!(entry.on(one) && !entry.on(other));
        assert_eq!(entry.budget, 4);
    }

    // covers: R-0650
    #[tokio::test(start_paused = true)]
    async fn a_pool_starts_to_connect_only_where_what_goes_by_itself_leaves_room() {
        let limit = Duration::from_secs(5);
        let id = |system_identifier| ServerId {
            system_identifier,
            in_recovery: false,
        };
        let entry = |server: Option<ServerId>, max, budget| Entry {
            server,
            id: 0,
            max,
            starting: server.is_none(),
            budget,
            extras: 0,
            over: None,
            closing: None,
        };
        // A closed pool with one connection whose process hasn't ended.
        let places = Places::<()>::new(1, limit);
        let Ok(Got::Place(place)) = places.take(places::after(limit), || None, Some).await else {
            panic!("a place");
        };
        let _socket = places::SocketPlace::new(place.place().unwrap()).unwrap();
        places.close(false);
        let closing = |max| Entry {
            closing: Some(places.counting()),
            ..entry(Some(id(1)), max, 4)
        };
        let extra = |max| Entry {
            extras: 1,
            ..entry(Some(id(1)), max, 4)
        };
        let live = |max| entry(Some(id(1)), max, 4);
        let start = || entry(None, 1, 0);
        let cut_off = || Entry {
            server: None,
            ..closing(1)
        };
        for (waits, shares) in [
            (false, vec![]),
            // Full, and a closed pool's share or an extra goes by itself.
            (true, vec![closing(4)]),
            (true, vec![live(2), closing(2)]),
            (true, vec![extra(3)]),
            // A pool that has still to log in may be on that server.
            (true, vec![closing(3), start()]),
            // So may one that closed before it logged in.
            (true, vec![live(3), cut_off()]),
            // There is room.
            (false, vec![closing(3)]),
            (false, vec![live(2), cut_off()]),
            (false, vec![extra(2)]),
            (false, vec![closing(2), start()]),
            // No server is known to be full, however many closed so.
            (false, vec![cut_off(), cut_off(), cut_off()]),
            // Nothing goes by itself, a pool that starts neither: that one
            // over the budget, or refused, once its server is known.
            (false, vec![live(4)]),
            (false, vec![live(3), start()]),
            (false, vec![start(), start()]),
            // Full and closing, but on different servers.
            (
                false,
                vec![
                    live(4),
                    Entry {
                        server: Some(id(2)),
                        ..closing(3)
                    },
                ],
            ),
        ] {
            let all: Vec<_> = shares.iter().map(|e| (e.max, e.extras)).collect();
            assert_eq!(start_waits(&shares), waits, "{all:?}");
        }
    }

    // covers: R-0981, R-0650
    #[test]
    fn pools_on_one_server_share_the_budgets_room_for_momentary_extras() {
        // Review 1's S14-7: two pools whose max values add up to the budget
        // less one can't each open an extra at once.
        let opened = opened("");
        let one = server(0x7e57_0003, false, 100);
        let (_, max, a) = fit(Some("a"), &one, &opened, 1, 45).unwrap();
        assert_eq!(max, 45);
        let (_, max, b) = fit(Some("b"), &one, &opened, 1, 46).unwrap();
        assert_eq!(max, 46, "92 less 45");
        assert!(a.take_extra(), "91 of 92: room for one");
        assert!(!b.take_extra(), "the other pool's extra fills it");
        assert!(!a.take_extra());
        // Another server's budget is its own.
        let (_, _, other) =
            fit(Some("o"), &server(0x7e57_0004, false, 100), &opened, 1, 91).unwrap();
        assert!(other.take_extra());
        a.give_extra();
        assert!(b.take_extra(), "given back");
        b.give_extra();
        other.give_extra();
        // A pool that closes gives back its extra with its max.
        assert!(a.take_extra());
        drop(a);
        assert!(b.take_extra());
    }

    // covers: R-0981, R-0650, R-0652
    #[test]
    fn a_pool_started_during_another_pools_replacement_counts_its_extra_as_used() {
        // Review 2's S14-17, the owner's choice (a): with a budget of 3 and
        // pool A at max 1 with its extra open, B gets max 1, not 2.
        let opened = opened("");
        let one = server(0x7e57_0005, false, 11);
        let (_, max, a) = fit(Some("a"), &one, &opened, 1, 1).unwrap();
        assert_eq!(max, 1);
        let extra = a.extra().expect("room for A's extra");
        let capture = morm_core::warn::Capture::start();
        let (_, max, b) = fit(Some("b"), &one, &opened, 1, 3).unwrap();
        assert_eq!(max, 1, "3 less A's max and its extra");
        let why = "max_connections=11, reserved=3, margin=5";
        assert_eq!(
            capture.finish(),
            [format!(
                "pool `b` max 3 lowered to 1 ({why}, 2 used by other pools in this process, 1 \
                 of them a replacement's momentary extra open now)"
            )]
        );
        // The budget then holds: no room for another extra until A's is
        // given back.
        assert!(b.extra().is_none());
        drop(extra);
        let extra = b.extra().expect("given back when it drops");
        assert!(a.extra().is_none());
        drop(extra);
        // Once given back, a pool started now gets the whole rest.
        drop(b);
        let (_, max, _c) = fit(Some("c"), &one, &opened, 1, 3).unwrap();
        assert_eq!(max, 2);
    }

    // covers: R-0981, R-0650, R-0652
    #[tokio::test]
    async fn a_pool_that_finds_the_budget_used_up_only_by_open_extras_waits_for_them() {
        // Review 3's S14-23, the owner's choice (b): a budget of 3, pool A at
        // max 2 with its extra open. B, asking for 1, would find nothing
        // left only because of that extra: it waits until it's given back,
        // then gets 1 with no mark over the budget. C, which then finds the
        // pools' max values filling the budget, keeps 1 over it with the
        // warning, and isn't refused.
        let opened = opened("");
        let one = server(0x7e57_0006, false, 11);
        let (_, max, a) = fit(Some("a"), &one, &opened, 1, 2).unwrap();
        assert_eq!(max, 2);
        let extra = a.extra().expect("room for A's extra");
        assert!(
            fit_or_wait(Some("b"), &one, &opened, 1, 1, true)
                .unwrap()
                .is_none(),
            "B waits"
        );
        let capture = morm_core::warn::Capture::start();
        let b = fit_waiting(Some("b"), &one, &opened, 1, 1);
        let mut b = std::pin::pin!(b);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), b.as_mut())
                .await
                .is_err(),
            "still waiting while A's extra is open"
        );
        drop(extra);
        let (_, max, b) = tokio::time::timeout(Duration::from_secs(5), b)
            .await
            .expect("woken when A's extra is given back")
            .unwrap();
        assert_eq!(max, 1);
        assert_eq!(
            capture.finish(),
            Vec::<String>::new(),
            "no mark, no warning"
        );
        let capture = morm_core::warn::Capture::start();
        let (_, max, c) = fit_waiting(Some("c"), &one, &opened, 1, 1).await.unwrap();
        assert_eq!(max, 1);
        let warnings = capture.finish();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with("pool `c` keeps 1 connection over the connection budget"),
            "{warnings:?}"
        );
        assert!(!warnings[0].contains("momentary extra"), "{warnings:?}");
        drop((a, b, c));
        // A pool whose wait_timeout runs out while the extra is still open
        // is sized with it counted, as before the wait.
        let short = super::tests::opened("[pool]\nwait_timeout = \"50ms\"\n");
        let two = server(0x7e57_0007, false, 11);
        let (_, _, a) = fit(Some("a"), &two, &short, 1, 2).unwrap();
        let extra = a.extra().expect("room for A's extra");
        let capture = morm_core::warn::Capture::start();
        let (_, max, b) = tokio::time::timeout(
            Duration::from_secs(5),
            fit_waiting(Some("b"), &two, &short, 1, 1),
        )
        .await
        .expect("bounded by wait_timeout")
        .unwrap();
        assert_eq!(max, 1);
        let warnings = capture.finish();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("1 of them a replacement's momentary extra open now"),
            "{warnings:?}"
        );
        drop((extra, a, b));
    }

    // covers: R-0650, R-0652
    #[test]
    fn pools_on_one_server_share_its_budget_and_each_lowering_warns() {
        let opened = opened("");
        let one = server(0x7e57_0001, false, 100);
        let capture = morm_core::warn::Capture::start();
        let (min, max, first) = fit(None, &one, &opened, 10, 160).unwrap();
        assert_eq!((min, max), (10, 92));
        let (min, max, second) = fit(Some("jobs"), &one, &opened, 4, 50).unwrap();
        assert_eq!((min, max), (1, 1), "nothing left: 1, over the budget");
        // Another server has its own budget, and so does a replica of this
        // one, which shares its identifier but is in recovery.
        let (_, max, third) = fit(
            Some("other"),
            &server(0x7e57_0002, false, 100),
            &opened,
            2,
            20,
        )
        .unwrap();
        assert_eq!(max, 20);
        let (_, max, replica) = fit(
            Some("replica"),
            &server(0x7e57_0001, true, 100),
            &opened,
            2,
            20,
        )
        .unwrap();
        assert_eq!(max, 20);
        drop(second);
        drop(first);
        // Given back when a pool closes.
        let (min, max, fourth) = fit(Some("jobs"), &one, &opened, 30, 50).unwrap();
        assert_eq!((min, max), (30, 50));
        let (min, max, fifth) = fit(None, &one, &opened, 60, 160).unwrap();
        assert_eq!((min, max), (42, 42));
        let why = "max_connections=100, reserved=3, margin=5";
        let over = "keeps 1 connection over the connection budget";
        assert_eq!(
            capture.finish(),
            [
                format!("pool max 160 lowered to 92 ({why})"),
                format!(
                    "pool `jobs` max 50 lowered to 1 ({why}, 92 used by other pools in this \
                     process)"
                ),
                format!(
                    "pool `jobs` min 4 lowered to 1 ({why}, 92 used by other pools in this \
                     process)"
                ),
                format!(
                    "pool `jobs` {over} ({why}, 92 used by other pools in this process): this \
                     process's other pools on this server use it all, so the server's other \
                     clients may be refused with \"too many clients\", and a further pool \
                     opened here on this server is refused. Lower `max` on the other pools, or \
                     raise max_connections on the server"
                ),
                format!(
                    "pool max 160 lowered to 42 ({why}, 50 used by other pools in this process)"
                ),
                format!(
                    "pool min 60 lowered to 42 ({why}, 50 used by other pools in this process)"
                ),
            ]
        );
        // The budget is used up: one pool may go over, with that warning even
        // when its max is already 1, and a further one is refused.
        let capture = morm_core::warn::Capture::start();
        let (min, max, sixth) = fit(Some("cron"), &one, &opened, 1, 1).unwrap();
        assert_eq!((min, max), (1, 1));
        let warnings = capture.finish();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with(&format!("pool `cron` {over}")),
            "{warnings:?}"
        );
        let Err(Error::Config { message }) = fit(Some("audit"), &one, &opened, 1, 4) else {
            panic!("a second pool over the budget is refused");
        };
        assert!(
            message.starts_with(&format!(
                "pool `audit` can't open: this process's other pools on this server use its \
                 whole connection budget ({why}, 93 used by other pools in this process), and \
                 pool `cron` already keeps 1 connection over it. At most one pool per server \
                 may go over"
            )),
            "{message}"
        );
        // Refused, it holds no share: once the one over closes, the next may.
        drop(sixth);
        let (_, max, seventh) = fit(None, &one, &opened, 2, 4).unwrap();
        assert_eq!(max, 1);
        let Err(Error::Config { message }) = fit(Some("cron"), &one, &opened, 1, 1) else {
            panic!("refused while a pool with no name is over");
        };
        assert!(
            message.contains("a pool with no name already keeps 1"),
            "{message}"
        );
        // Once that one has closed, a pool waits for its last connections to
        // end instead, and is refused only when its time is up.
        let places = Places::<()>::new(1, Duration::from_secs(60));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let end = places::after(Duration::from_secs(60));
        let place = runtime.block_on(places.take(end, || None, Some));
        let Ok(Got::Place(place)) = place else {
            panic!("a place");
        };
        let ending = places::SocketPlace::new(place.place().unwrap()).unwrap();
        places.close(false);
        seventh.closing(places.counting());
        let waits = |may_wait| fit_or_wait(Some("cron"), &one, &opened, 1, 1, may_wait);
        assert!(waits(true).unwrap().is_none());
        assert!(waits(false).is_err());
        drop(ending);
        let (_, max, eighth) = waits(true).unwrap().unwrap();
        assert_eq!(max, 1);
        // The pool over this server's budget doesn't stop one on another
        // server, whose budget here is 0, from going over its own.
        let (_, max, other) = fit(None, &server(0x7e57_0008, false, 8), &opened, 1, 10).unwrap();
        assert_eq!(max, 1);
        drop((third, replica, fourth, fifth, eighth, other));
        // processes divides the budget.
        let opened = super::tests::opened("[pool]\nprocesses = 2\n");
        let capture = morm_core::warn::Capture::start();
        let (_, max, _share) = fit(None, &one, &opened, 2, 160).unwrap();
        assert_eq!(max, 46);
        assert_eq!(
            capture.finish(),
            ["pool max 160 lowered to 46 (max_connections=100, reserved=3, margin=5, processes=2)"]
        );
    }

    // covers: R-0650
    #[test]
    fn the_refusal_names_the_function_the_server_refused_or_no_grant_at_all() {
        let some = |v: &str| Some(v.to_owned());
        // An identity function: its reason and its grant.
        assert_eq!(
            refusal(
                "permission denied for function pg_is_in_recovery",
                "42501",
                [some("app"), some("t"), some("t")]
            ),
            "this role can't run pg_catalog.pg_is_in_recovery(), which morm runs at login to \
             tell which server a pool reaches, so pools on one server share its connection \
             budget however they reach it; no pool opens without it. Grant it to the role morm \
             logs in as: GRANT EXECUTE ON FUNCTION pg_catalog.pg_is_in_recovery() TO app; (the \
             server said: permission denied for function pg_is_in_recovery (42501))"
        );
        // current_setting: the budget's reason, and only the signature the
        // role can't run.
        let one = refusal(
            "permission denied for function current_setting",
            "42501",
            [some("\"App\""), some("t"), some("f")],
        );
        assert_eq!(
            one,
            "this role can't run pg_catalog.current_setting(text, boolean), which morm runs at \
             login to read max_connections and the reserved connection slots, so pools on one \
             server share its connection budget; no pool opens without it. Grant it to the role \
             morm logs in as: GRANT EXECUTE ON FUNCTION pg_catalog.current_setting(text, \
             boolean) TO \"App\"; (the server said: permission denied for function \
             current_setting (42501))"
        );
        // Both signatures when the role can run neither, or when that
        // couldn't be told; the role as a placeholder when it couldn't be read.
        for probe in [
            [some("app"), some("f"), None],
            [None, None, None],
            [None, some("t"), some("t")],
        ] {
            let role = probe[0].clone().unwrap_or_else(|| "<role>".to_owned());
            let both = refusal(
                "permission denied for function current_setting",
                "42501",
                probe,
            );
            assert!(
                both.starts_with(
                    "this role can't run pg_catalog.current_setting(text) and \
                     pg_catalog.current_setting(text, boolean), which"
                ),
                "{both}"
            );
            assert!(
                both.contains(&format!(
                    "no pool opens without them. Grant them to the role morm logs in as: GRANT \
                     EXECUTE ON FUNCTION pg_catalog.current_setting(text) TO {role}; GRANT \
                     EXECUTE ON FUNCTION pg_catalog.current_setting(text, boolean) TO {role}; \
                     (the server said:"
                )),
                "{both}"
            );
        }
        // A message naming none of them: the server's words, no grant.
        let none = refusal(
            "permission denied for schema pg_catalog",
            "42501",
            [some("app"), some("t"), some("t")],
        );
        assert_eq!(
            none,
            "the server refused the statement morm runs at login to read its connection budget \
             and tell which server a pool reaches; no pool opens without it. (the server said: \
             permission denied for schema pg_catalog (42501))"
        );
        assert!(!none.contains("GRANT"));
    }

    // covers: R-0670
    #[test]
    fn a_session_in_any_zone_but_utc_refuses_the_pool_naming_the_zone_and_both_fixes() {
        let o = opened("[database]\nuser = \"app\"\npooler = \"transaction\"\n");
        // DI3's names and DI4's UTC0, as Postgres spells them.
        for zone in UTC_NAMES {
            check_zone(zone, &o).unwrap();
        }
        for zone in [
            "Europe/Berlin",
            "Europe/London",
            "UTC+0",
            "<+00>-00",
            "utc",
            "",
        ] {
            let Err(Error::Config { message }) = check_zone(zone, &o) else {
                panic!("{zone:?} is refused");
            };
            assert!(
                message.contains(&format!("TimeZone '{zone}', not UTC")),
                "{message}"
            );
            assert!(
                message.contains("Let the pooler pass TimeZone"),
                "{message}"
            );
            assert!(
                message.contains("ALTER ROLE \"app\" SET timezone = 'UTC'"),
                "{message}"
            );
        }
    }

    // covers: R-1221
    #[test]
    fn a_session_with_standard_conforming_strings_off_refuses_the_pool() {
        let o = opened("[database]\nuser = \"app\"\npooler = \"transaction\"\n");
        check_strings("on", &o).unwrap();
        for value in ["off", "", "On"] {
            let Err(Error::Config { message }) = check_strings(value, &o) else {
                panic!("{value:?} is refused");
            };
            assert!(
                message.contains(&format!("standard_conforming_strings '{value}', not on")),
                "{message}"
            );
            assert!(
                message.contains("Let the pooler pass standard_conforming_strings"),
                "{message}"
            );
            assert!(
                message.contains("ALTER ROLE \"app\" SET standard_conforming_strings = on"),
                "{message}"
            );
        }
    }

    // covers: R-0675
    #[test]
    fn behind_a_pooler_max_must_be_set_explicitly() {
        let file = "[database]\npooler = \"transaction\"\n";
        let Err(Error::Config { message }) = limits(&opened(file)) else {
            panic!("an \"auto\" max behind a pooler is refused");
        };
        assert!(message.contains("max can't be \"auto\""), "{message}");
        assert!(
            message.contains("max_client_conn and pool size"),
            "{message}"
        );
        let file = "[database]\npooler = \"transaction\"\n[pool]\nmin = 2\nmax = 9\n";
        assert_eq!(limits(&opened(file)).unwrap(), (2, 9));
        // Straight to Postgres, "auto" stays.
        limits(&opened("")).unwrap();
    }

    fn load(file: &str, vars: &[(&str, &str)], name: Option<&str>) -> Result<Opened> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let env = move |k: &str| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let config = Config::load_from(
            Some(File {
                path: "morm.toml",
                text: file,
            }),
            &env,
        )?;
        Ok(config.open(name)?)
    }

    fn bit(file: &str) -> bool {
        servers_bit(&load(file, &[], None).unwrap())
    }

    // covers: R-1289, T-0329
    #[test]
    fn the_servers_setting_sets_each_pools_servers_bit() {
        use morm_core::config::Servers;
        assert_eq!(load("", &[], None).unwrap().pool.servers, Servers::Auto);
        let two = "[database]\nhost = \"a,b\"\nport = \"1,2\"\n";
        let two_url = "[database]\nurl = \"postgres://u@a:1,b:2/d\"\n";
        // "auto": several for a read_only pool, and for two hosts whatever
        // target_session_attrs is but "read-write".
        assert!(servers_bit(
            &load("[pools.r]\nread_only = true\n", &[], Some("r")).unwrap()
        ));
        for attrs in [
            "",
            "target_session_attrs = \"any\"\n",
            "target_session_attrs = \"read-only\"\n",
        ] {
            assert!(bit(&format!("{two}{attrs}")), "{attrs}");
            assert!(bit(&format!("{two_url}{attrs}")), "{attrs}");
        }
        assert!(!bit(""), "one host");
        assert!(!bit(&format!(
            "{two}target_session_attrs = \"read-write\"\n"
        )));
        // "several" and "one".
        assert!(bit("[pool]\nservers = \"several\"\n"));
        assert!(bit(&format!(
            "{two}target_session_attrs = \"read-write\"\n[pool]\nservers = \"several\"\n"
        )));
        assert!(!servers_bit(
            &load(
                "[pools.r]\nread_only = true\nservers = \"one\"\n",
                &[],
                Some("r")
            )
            .unwrap()
        ));
        assert!(!bit(&format!("{two}[pool]\nservers = \"one\"\n")));
        assert!(!servers_bit(
            &load(
                &format!("{two}[pools.r]\nread_only = true\nservers = \"one\"\n"),
                &[],
                Some("r")
            )
            .unwrap()
        ));
        // [pool]'s value reaches a profile that sets none; a profile's own
        // overrides it; MORM_POOL_SERVERS overrides both for the startup
        // pool only.
        let file = "[pool]\nservers = \"several\"\n[pools.a]\n[pools.b]\nservers = \"one\"\n";
        assert_eq!(
            load(file, &[], Some("a")).unwrap().pool.servers,
            Servers::Several
        );
        assert_eq!(
            load(file, &[], Some("b")).unwrap().pool.servers,
            Servers::One
        );
        let env = [("MORM_POOL_SERVERS", "one")];
        assert_eq!(load(file, &env, None).unwrap().pool.servers, Servers::One);
        let env = [("MORM_POOL", "a"), ("MORM_POOL_SERVERS", "one")];
        assert_eq!(load(file, &env, None).unwrap().pool.servers, Servers::One);
        let config = Config::load_from(
            Some(File {
                path: "morm.toml",
                text: file,
            }),
            &|k| (k == "MORM_POOL_SERVERS").then(|| "one".to_owned()),
        )
        .unwrap();
        assert_eq!(
            config.profile("a").unwrap().pool.servers,
            Servers::Several,
            "db.pool"
        );
        // Values it refuses, naming the key, its table and the three values.
        for bad in ["\"Several\"", "\"two\"", "\"\"", "true", "2"] {
            for (table, file) in [
                ("[pool]", format!("[pool]\nservers = {bad}\n")),
                ("[pools.a]", format!("[pools.a]\nservers = {bad}\n")),
            ] {
                let Err(Error::Config { message }) = load(&file, &[], None) else {
                    panic!("{table} {bad}: refused");
                };
                assert!(message.contains("servers"), "{message}");
                assert!(
                    message.contains("\"several\"") && message.contains("\"one\""),
                    "{message}"
                );
            }
        }
        let Err(Error::Config { message }) = load("", &[("MORM_POOL_SERVERS", "many")], None)
        else {
            panic!("MORM_POOL_SERVERS=many: refused");
        };
        assert!(message.contains("MORM_POOL_SERVERS"), "{message}");
        for file in [
            "[database]\nservers = \"one\"\n",
            "[server]\nservers = \"one\"\n",
        ] {
            let Err(Error::Config { message }) = load(file, &[], None) else {
                panic!("{file}: refused");
            };
            assert!(message.contains("unknown key"), "{message}");
        }
        for file in [
            "[pool]\nserver = \"several\"\n",
            "[pools.a]\nserver = \"several\"\n",
        ] {
            let Err(Error::Config { message }) = load(file, &[], None) else {
                panic!("{file}: refused");
            };
            assert!(message.contains("servers"), "{file}: {message}");
        }
        // The machine set up with each loaded bit: a lower <n> from a read
        // that doesn't overlap is refused with "several" on one host, and
        // adopted for a read_only pool with "one".
        for (file, name, adopts) in [
            ("[pool]\nservers = \"several\"\n", None, false),
            (
                "[pools.r]\nread_only = true\nservers = \"one\"\n",
                Some("r"),
                true,
            ),
        ] {
            let opened = load(file, &[], name).unwrap();
            let m = Machine::new(stale::Cfg {
                pooled: false,
                marker: false,
                several: servers_bit(&opened),
                cooldown: Duration::from_secs(60),
                cooldown_max: 64,
                pending_expiry: None,
                pending_max: 0,
            });
            let r = |n| Read {
                n,
                xmin: Some(1),
                lowest: 1,
                next: 1,
            };
            let t = m.ticket();
            m.arrive(t, Some(&r(5)));
            let t = m.ticket();
            assert_eq!(m.arrive(t, Some(&r(3))), adopts, "{file}");
        }
    }

    // covers: R-0450
    #[test]
    fn max_holds_is_a_quarter_of_max_at_least_1() {
        for (max, holds) in [(1, 1), (3, 1), (4, 1), (8, 2), (9, 2), (40, 10)] {
            assert_eq!(max_holds(AutoCount::Auto, max), holds, "max {max}");
        }
        assert_eq!(max_holds(AutoCount::Fixed(7), 40), 7);
    }
}
