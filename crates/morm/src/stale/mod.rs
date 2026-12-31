//! The stale-session machine (R-1270): every stale-statement and
//! stale-session rule, as one module with no I/O.
//!
//! It holds the pool's stale-session state, and its functions take a signal,
//! the call's context and the clock, and return a decision. The pool and
//! connection code (`crate::run`) carries the decisions out, doing the I/O
//! between steps. A **step** is a stretch of one call's machine work with no
//! I/O in it, run under the pool's stale lock, [`Machine::inner`], held for
//! that step alone and never across I/O or an `.await`. The seven things that
//! run with no lock are a connection's read at open and at its transaction's
//! end (which touch only that connection's own words, kept by the caller in
//! [`ConnState`]), a read's ticket, the pending check and lookup before a
//! cached run ([`Machine::before_run`]), a prepare's read of the marker
//! ([`Machine::marker_text`]) and a checkout's compare-and-swap
//! ([`Machine::checkout`]).
//!
//! This step builds the state, the rows outside a transaction (R-0718's A1
//! and C1, R-0981's A2 to A4, R-1246's C2) and the events (R-0982's E1 to
//! E8). The rows inside a transaction, B and D, are step 20's; the pending
//! entries they create, and the confirming runs that judge them, are here,
//! so the machine is written once.

pub(crate) mod atomics;
#[cfg(all(test, morm_loom))]
mod loom;
#[cfg(test)]
mod tests;

use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64 as StdAtomicU64, Ordering as StdOrdering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atomics::{SeqLock, WindowEnd, Word, word};

/// Calls T-0318's test hook at a [`Point`]; nothing outside tests.
macro_rules! hook {
    ($machine:expr, $point:ident) => {
        #[cfg(test)]
        if let Some(h) = $machine.hook.get() {
            h(Point::$point);
        }
    };
}

/// The machine's clock: real time, or a test's.
pub(crate) trait Clock: Send + Sync {
    /// Time since the machine started.
    fn now(&self) -> Duration;
}

/// The real clock.
pub(crate) struct RealClock(Instant);

impl RealClock {
    pub(crate) fn new() -> Self {
        RealClock(Instant::now())
    }
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// A pool's stale clock in a test's hands, which morm's tests get through
/// `__private::stale_clock`: what they assert inside a `stale_cooldown`
/// window must not depend on how fast the machine runs them (T-0306). It
/// goes on from the pool's own time until the test stops it. Not public API.
pub struct StaleClock {
    /// The time it was last set to, and when it last started from there,
    /// none while it's stopped.
    at: Mutex<(Duration, Option<Instant>)>,
}

impl StaleClock {
    fn new(now: Duration) -> Self {
        StaleClock {
            at: Mutex::new((now, Some(Instant::now()))),
        }
    }

    fn at(&self) -> std::sync::MutexGuard<'_, (Duration, Option<Instant>)> {
        self.at.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn read((time, since): (Duration, Option<Instant>)) -> Duration {
        time + since.map_or(Duration::ZERO, |s| s.elapsed())
    }

    /// Its time now.
    pub fn now(&self) -> Duration {
        Self::read(*self.at())
    }

    /// Stops it where it is, so no window ends until it moves.
    pub fn stop(&self) {
        let mut at = self.at();
        *at = (Self::read(*at), None);
    }

    /// Lets it run again, from where it stopped, with real time.
    pub fn start(&self) {
        let mut at = self.at();
        *at = (Self::read(*at), Some(Instant::now()));
    }

    /// Moves it forward by `by`.
    pub fn advance(&self, by: Duration) {
        self.at().0 += by;
    }
}

/// A pool-wide action (R-0982), in rank order: a due *replace* outranks a
/// due *clear* or *salt*. A pool takes *clear* straight to Postgres and
/// *salt* behind PgBouncer, never both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Action {
    /// Every connection clears both statement caches at its next checkout
    /// or cached run.
    Clear = 1,
    /// Behind PgBouncer: a fresh salt in the marker, then *clear*.
    Salt = 2,
    /// Straight to Postgres: every connection is replaced at its next
    /// checkout.
    Replace = 3,
}

impl Action {
    fn from_bits(bits: u8) -> Option<Action> {
        match bits {
            1 => Some(Action::Clear),
            2 => Some(Action::Salt),
            3 => Some(Action::Replace),
            _ => None,
        }
    }
}

/// What a pool's machine is set up with, from its settings (R-1262, R-1289).
#[derive(Clone, Debug)]
pub(crate) struct Cfg {
    /// Behind PgBouncer in transaction mode.
    pub(crate) pooled: bool,
    /// Behind PgBouncer with the statement caches on: the cached text carries
    /// the marker.
    pub(crate) marker: bool,
    /// The servers bit: the pool can reach more than one server.
    pub(crate) several: bool,
    pub(crate) cooldown: Duration,
    pub(crate) cooldown_max: usize,
    /// `None`: pending entries are off.
    pub(crate) pending_expiry: Option<Duration>,
    pub(crate) pending_max: usize,
}

impl Cfg {
    fn pending_on(&self) -> bool {
        self.pending_expiry.is_some_and(|e| !e.is_zero()) && self.pending_max > 0
    }
}

/// Whether a pool reaches several servers (R-1289): `"several"`, or `"auto"`
/// with a `read_only` pool or a host list of more than one host whose
/// `target_session_attrs` isn't `"read-write"`.
pub(crate) fn several(
    servers: morm_core::config::Servers,
    read_only: bool,
    hosts: usize,
    target: morm_core::config::TargetSessionAttrs,
) -> bool {
    use morm_core::config::{Servers, TargetSessionAttrs};
    match servers {
        Servers::Several => true,
        Servers::One => false,
        _ => read_only || (hosts > 1 && target != TargetSessionAttrs::ReadWrite),
    }
}

/// What one read of `<n>` found on a connection: R-0981's one statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Read {
    /// `<n>`; `0` with no comment row.
    pub(crate) n: u64,
    /// The comment row's `xmin`; `None` with no row.
    pub(crate) xmin: Option<u32>,
    /// The snapshot's lowest running xid, the next xid when none runs.
    pub(crate) lowest: u64,
    /// The snapshot's next xid.
    pub(crate) next: u64,
}

impl Read {
    /// Reads R-0981's statement's four columns, as text.
    pub(crate) fn parse(
        description: Option<&str>,
        xmin: Option<&str>,
        lowest: Option<&str>,
        next: Option<&str>,
    ) -> Read {
        let n = description
            .and_then(|d| d.strip_prefix("morm statement generation "))
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(0);
        let xmin = xmin.and_then(|x| x.parse().ok());
        let lowest = lowest.and_then(|x| x.parse().ok()).unwrap_or(0);
        let next = next.and_then(|x| x.parse().ok()).unwrap_or(lowest);
        Read {
            n: if xmin.is_some() { n } else { 0 },
            xmin,
            lowest,
            next,
        }
    }
}

/// R-0981's one statement for every read of `<n>`: the comment, its row's
/// `xmin`, and the snapshot's lowest running xid and next xid. It assigns no
/// xid, needs no grant and works the same on a standby.
pub(crate) const READ_N: &str = "SELECT d.description, d.xmin::text, \
     pg_catalog.pg_snapshot_xmin(pg_catalog.pg_current_snapshot())::text, \
     pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text \
     FROM (SELECT) AS o LEFT JOIN pg_catalog.pg_description AS d ON d.objoid = \
     (SELECT n.oid FROM pg_catalog.pg_namespace AS n WHERE n.nspname = '_morm') \
     AND d.classoid = 'pg_catalog.pg_namespace'::pg_catalog.regclass AND d.objsubid = 0";

/// What a connection opened under, in a pool that reaches several servers
/// straight to Postgres: three words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OpenedUnder {
    pub(crate) n: u64,
    pub(crate) xmin: Option<u32>,
    /// `C`: the first full xid at or after the read's lowest running xid
    /// whose low 32 bits are `xmin`, or that lowest running xid with no row.
    pub(crate) c: u64,
}

impl OpenedUnder {
    /// From the read at open.
    pub(crate) fn from_read(r: &Read) -> OpenedUnder {
        let c = match r.xmin {
            None => r.lowest,
            Some(x) => {
                let low = r.lowest as u32;
                r.lowest + u64::from(x.wrapping_sub(low))
            }
        };
        OpenedUnder {
            n: r.n,
            xmin: r.xmin,
            c,
        }
    }

    /// Whether its server changed since the connection opened, by a later
    /// read on it.
    pub(crate) fn changed(&self, r: &Read) -> bool {
        r.n != self.n || r.xmin != self.xmin || r.next > self.c
    }
}

/// What the machine keeps per connection, beside it in its slot.
#[derive(Clone, Debug)]
pub(crate) struct ConnState {
    /// When it opened, on the machine's clock.
    pub(crate) opened_at: Duration,
    /// What it opened under, in a pool that reaches several servers
    /// straight to Postgres.
    pub(crate) under: Option<OpenedUnder>,
    /// Its transaction's end reads `<n>` on it.
    pub(crate) end_read: bool,
    /// The two generations it last saw.
    pub(crate) stmt_gen: u32,
    pub(crate) conn_gen: u32,
}

/// What a checkout does to its connection (E6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Checkout {
    /// Behind the connection generation: replace it.
    Replace,
    /// Behind the statement generation: clear both caches.
    Clear,
    Keep,
}

/// A pending entry as a run found it (R-0718).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The confirming bytes' hash, `None` once its confirming role ended.
    pub(crate) bytes: Option<u64>,
    /// A `0A000` set them, and requested its action at the failure.
    pub(crate) marked: bool,
    /// An `XX000` set them.
    pub(crate) xx: bool,
    /// Row B2 discarded the connection: its confirmation requests *replace*.
    pub(crate) replace: bool,
}

impl Entry {
    /// The SQLSTATE its confirming run is judged against.
    pub(crate) fn first_code(&self) -> &'static str {
        if self.marked {
            "0A000"
        } else if self.xx {
            "XX000"
        } else {
            "22P02"
        }
    }
}

/// What [`Machine::before_run`] tells a cached run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Before {
    /// The connection was behind a generation, and cleared its caches.
    pub(crate) cleared: bool,
    /// The statement's pending entry: run it unnamed.
    pub(crate) entry: Option<Entry>,
}

/// A request's outcome in its step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Req {
    Taken,
    Due,
    /// Straight to Postgres, its call hasn't read `<n>` and the window is
    /// closed: read `<n>` on the call's connection, then
    /// [`Machine::request_read`].
    Read,
}

/// How a replacement opens (R-0981).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Replacement {
    /// As the pool's one momentary extra, beside the old connection.
    Extra,
    /// After closing the old connection, in its slot.
    InSlot,
}

/// How a replacement's open ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    Ok,
    /// `53300` on the open beside the old connection.
    TooMany,
    Failed,
}

#[derive(Clone, Copy, Debug)]
struct Window {
    n: u64,
    end: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Epoch {
    id: u64,
    t: Duration,
    n: u64,
    end: Duration,
    suspended: bool,
    extras_ended: bool,
}

#[derive(Clone, Copy, Debug)]
struct Pend {
    slot: usize,
    text: u64,
    entry: Entry,
    expiry: Duration,
}

/// The state only steps read and change, under the stale lock.
#[derive(Default)]
struct Inner {
    last_read_n: Option<u64>,
    /// The last-read `<n>` the step holding the lock started with: every
    /// begun take the step finishes is taken under it (R-1270).
    n0: u64,
    horizon: u64,
    highest: u64,
    window: Option<Window>,
    epoch: Option<Epoch>,
    next_epoch: u64,
    extra: bool,
    /// Oldest first.
    pending: Vec<Pend>,
    /// Oldest first: a text's hash and its expiry.
    cooldown: Vec<(u64, Duration)>,
    salt: u64,
}

/// The machine's counters, for `pool_stats()`.
#[derive(Default)]
pub(crate) struct Counters {
    pub(crate) stale_statements: StdAtomicU64,
    pub(crate) pending_unnamed_direct: StdAtomicU64,
    pub(crate) pending_unnamed_pooler: StdAtomicU64,
    pub(crate) stale_epochs: StdAtomicU64,
    pub(crate) stale_replacements: StdAtomicU64,
    pub(crate) actions_taken: StdAtomicU64,
    pub(crate) actions_deferred: StdAtomicU64,
    pub(crate) salts_added: StdAtomicU64,
    pub(crate) markers_adopted: StdAtomicU64,
}

impl Counters {
    pub(crate) fn add(c: &StdAtomicU64) {
        c.fetch_add(1, StdOrdering::Relaxed);
    }
    pub(crate) fn get(c: &StdAtomicU64) -> u64 {
        c.load(StdOrdering::Relaxed)
    }
}

/// One pool's stale-session machine.
pub(crate) struct Machine {
    pub(crate) cfg: Cfg,
    clock: Box<dyn Clock>,
    /// The clock in a test's hands, once one asked for it through
    /// `__private::stale_clock`: unset otherwise, so telling the time checks
    /// one pointer.
    test_clock: std::sync::OnceLock<Arc<StaleClock>>,
    word: Word,
    window_end: WindowEnd,
    /// `<n>` and the salt (0 for none).
    marker: SeqLock<2>,
    /// Each slot: the text's hash (0 for an empty slot), the confirming
    /// bytes' hash (0 for none), and the expiry with the bits: the expiry's
    /// nanoseconds on the machine's clock above the three bits, so a lookup
    /// with no lock sees an entry that has expired as no entry.
    slots: Box<[SeqLock<3>]>,
    tickets: StdAtomicU64,
    inner: Mutex<Inner>,
    pub(crate) counters: Counters,
    /// T-0318's test hook, called at each [`Point`].
    #[cfg(test)]
    pub(crate) hook: std::sync::OnceLock<Box<dyn Fn(Point) + Send + Sync>>,
}

/// Where T-0318's test hook is called.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    /// Inside a request's step, holding the stale lock.
    Step,
    /// In a step's take, after it judged the gate open and before its own
    /// compare-and-swap.
    BeforeSwap,
    /// In a checkout, after its compare-and-swap won the starting bit and
    /// before `finish_take`.
    CheckoutWon,
    /// In `on_moved`, after it set the last-read `<n>` and before it removes
    /// the entries.
    Moved,
}

/// A 64-bit hash of a statement's text or a call's parameter bytes, never 0.
pub(crate) fn hash(bytes: &[u8]) -> u64 {
    // A fixed SipHash, so a text hashes the same in every connection.
    #[expect(deprecated, reason = "a fixed-key SipHash, the same in every run")]
    let mut h = std::hash::SipHasher::new();
    h.write(bytes);
    h.finish().max(1)
}

/// A fresh random 64-bit salt, never 0: the standard library's per-process
/// random hasher keys, a counter and the time.
fn fresh_salt() -> u64 {
    static N: StdAtomicU64 = StdAtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(N.fetch_add(1, StdOrdering::Relaxed));
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish().max(1)
}

const MARKED: u64 = 1;
const XX: u64 = 2;
const REPLACE: u64 = 4;
/// A slot's third word: the bits below, the expiry above.
const BITS_WIDTH: u32 = 3;
const BITS: u64 = (1 << BITS_WIDTH) - 1;

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX).max(1)
}

impl Machine {
    pub(crate) fn new(cfg: Cfg) -> Machine {
        Machine::with_clock(cfg, Box::new(RealClock::new()))
    }

    pub(crate) fn with_clock(cfg: Cfg, clock: Box<dyn Clock>) -> Machine {
        let slots = (0..if cfg.pending_on() { cfg.pending_max } else { 0 })
            .map(|_| SeqLock::new([0, 0, 0]))
            .collect();
        Machine {
            cfg,
            clock,
            test_clock: std::sync::OnceLock::new(),
            word: Word::new(),
            window_end: WindowEnd::new(),
            marker: SeqLock::new([0, 0]),
            slots,
            tickets: StdAtomicU64::new(0),
            inner: Mutex::new(Inner::default()),
            counters: Counters::default(),
            #[cfg(test)]
            hook: std::sync::OnceLock::new(),
        }
    }

    pub(crate) fn now(&self) -> Duration {
        match self.test_clock.get() {
            Some(clock) => clock.now(),
            None => self.clock.now(),
        }
    }

    /// Puts the machine's clock in a test's hands, once; the same one after.
    pub(crate) fn test_clock(&self) -> Arc<StaleClock> {
        Arc::clone(
            self.test_clock
                .get_or_init(|| Arc::new(StaleClock::new(self.clock.now()))),
        )
    }

    /// Starts a step: takes the stale lock and records the last-read `<n>`
    /// the step starts with.
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.n0 = inner.last_read_n.unwrap_or(0);
        inner
    }

    /// A connection's state as it opens.
    pub(crate) fn conn_state(&self, under: Option<OpenedUnder>) -> ConnState {
        let w = self.word.load();
        ConnState {
            opened_at: self.now(),
            under,
            end_read: false,
            stmt_gen: word::stmt(w),
            conn_gen: word::conn(w),
        }
    }

    // ---- With no lock --------------------------------------------------

    /// A checkout (E4, E6): one acquire read of the generation word; while
    /// an action is due and the starting bit is clear, one read of the
    /// window's end, and once it has ended one compare-and-swap that sets
    /// the starting bit, after which [`finish_take`](Self::finish_take)
    /// takes the action in one step.
    pub(crate) fn checkout(&self, conn: &mut ConnState) -> Checkout {
        let (mut w, end, won) =
            atomics::checkout_swap(&self.word, &self.window_end, || nanos(self.now()));
        if end.is_some() {
            if won {
                hook!(self, CheckoutWon);
                let mut inner = self.lock();
                self.finish_take(&mut inner);
            }
            w = self.word.load();
        }
        if word::conn(w) != conn.conn_gen {
            return Checkout::Replace;
        }
        if word::stmt(w) != conn.stmt_gen {
            conn.stmt_gen = word::stmt(w);
            return Checkout::Clear;
        }
        Checkout::Keep
    }

    /// The pending check before every run of a cached statement: one acquire
    /// read of the generation word, which clears the connection's caches when
    /// it's behind either generation, and, while the entry count isn't zero,
    /// the lookup of the statement's entry.
    pub(crate) fn before_run(&self, conn: &mut ConnState, text: u64) -> Before {
        let (w, slot) = atomics::pending_check(&self.word, &self.slots, text);
        let cleared = word::stmt(w) != conn.stmt_gen || word::conn(w) != conn.conn_gen;
        if cleared {
            conn.stmt_gen = word::stmt(w);
        }
        let entry = slot.and_then(|s| Self::entry_of(s, self.now()));
        Before { cleared, entry }
    }

    /// A pending entry's lookup at `now`, each slot read whole: a slot whose
    /// expiry has passed is no entry, though no step has removed it yet. For
    /// tests: a run looks up through `before_run`.
    #[cfg(test)]
    pub(crate) fn lookup(&self, text: u64, now: Duration) -> Option<Entry> {
        self.slots.iter().find_map(|s| {
            let words = s.read();
            if words[0] == text {
                Self::entry_of(words, now)
            } else {
                None
            }
        })
    }

    /// The entry a slot read whole holds at `now`: none once it has
    /// expired.
    fn entry_of([_, b, packed]: [u64; 3], now: Duration) -> Option<Entry> {
        let bits = packed & BITS;
        (nanos(now) < packed >> BITS_WIDTH).then_some(Entry {
            bytes: (b != 0).then_some(b),
            marked: bits & MARKED != 0,
            xx: bits & XX != 0,
            replace: bits & REPLACE != 0,
        })
    }

    /// The marker a cached statement's text starts with, behind PgBouncer
    /// with the caches on, read whole after the generation word.
    pub(crate) fn marker_text(&self) -> Option<String> {
        if !self.cfg.marker {
            return None;
        }
        let [n, salt] = self.marker.read();
        Some(if salt == 0 {
            format!("/* morm g{n} */ ")
        } else {
            format!("/* morm g{n}.{salt:016x} */ ")
        })
    }

    /// The marker as `pool_stats()` shows it, `g<n>` or `g<n>.<salt>`.
    pub(crate) fn marker_stat(&self) -> Option<String> {
        if !self.cfg.marker {
            return None;
        }
        let [n, salt] = self.marker.read();
        Some(if salt == 0 {
            format!("g{n}")
        } else {
            format!("g{n}.{salt:016x}")
        })
    }

    /// A read's ticket, taken as it's sent: one atomic add.
    pub(crate) fn ticket(&self) -> u64 {
        self.tickets.fetch_add(1, StdOrdering::Relaxed)
    }

    /// Raises the connection generation outside the gate: `Db::__raise_generation`,
    /// morm's tests' hook for what a *replace* action does (R-0975).
    pub(crate) fn raise_connection_generation(&self) {
        loop {
            let w = self.word.load();
            if self.word.swap(w, word::raise_conn(w)).is_ok() {
                return;
            }
        }
    }

    /// The generation word, for tests.
    #[cfg(test)]
    pub(crate) fn word(&self) -> u64 {
        self.word.load()
    }

    // ---- Steps -----------------------------------------------------------

    /// The step that applies a read of `<n>` (R-1270's read order): `None`
    /// when the read failed, which applies nothing. Whether it counted as
    /// moved; with no last-read `<n>` yet it's the start read.
    pub(crate) fn arrive(&self, ticket: u64, read: Option<&Read>) -> bool {
        let mut inner = self.lock();
        self.arrive_in(&mut inner, ticket, read)
    }

    fn arrive_in(&self, inner: &mut Inner, t: u64, read: Option<&Read>) -> bool {
        let Some(r) = read else { return false };
        if word::starting(self.word.load()) {
            self.finish_take(inner);
        }
        let tickets = self.tickets.load(StdOrdering::Relaxed);
        let Some(last) = inner.last_read_n else {
            inner.last_read_n = Some(r.n);
            inner.horizon = tickets;
            inner.highest = r.n;
            if self.cfg.marker {
                self.marker.write([r.n, 0]);
            }
            return false;
        };
        if t < inner.horizon {
            return false;
        }
        inner.horizon = tickets;
        if r.n > last || (r.n < last && !self.cfg.several) {
            self.on_moved(inner, r.n);
            return true;
        }
        false
    }

    /// The pool's last-read `<n>`.
    #[cfg(test)]
    pub(crate) fn last_read_n(&self) -> Option<u64> {
        self.lock().last_read_n
    }

    /// E1: a moved `<n>` is adopted.
    fn on_moved(&self, inner: &mut Inner, n: u64) {
        inner.last_read_n = Some(n);
        hook!(self, Moved);
        self.clear_tables(inner);
        if self.cfg.pooled {
            let salt = if n > inner.highest {
                inner.highest = n;
                0
            } else {
                fresh_salt()
            };
            inner.salt = salt;
            if self.cfg.marker {
                self.marker.write([n, salt]);
            }
            // Raise the statement generation, clearing the due bits and the
            // starting bit: the adoption takes the place of a due action.
            loop {
                let w = self.word.load();
                let to = word::with_due(word::raise_stmt(w), 0) & !word::STARTING;
                if self.word.swap(w, to).is_ok() {
                    break;
                }
            }
            Counters::add(&self.counters.markers_adopted);
            let now = self.now();
            self.start_window(inner, now, n);
        }
    }

    fn start_window(&self, inner: &mut Inner, now: Duration, n: u64) {
        let end = now + self.cfg.cooldown * 12 / 10;
        inner.window = Some(Window { n, end });
        self.window_end.store(nanos(end));
    }

    /// Removes every pending and cool-down entry.
    fn clear_tables(&self, inner: &mut Inner) {
        for p in inner.pending.drain(..) {
            self.slots[p.slot].write([0, 0, 0]);
        }
        inner.cooldown.clear();
        self.set_count(0);
    }

    fn set_count(&self, count: usize) {
        loop {
            let w = self.word.load();
            if word::count(w) as usize == count {
                return;
            }
            let to = word::with_count(w, u32::try_from(count).unwrap_or(u32::MAX));
            if self.word.swap(w, to).is_ok() {
                return;
            }
        }
    }

    /// The gate, in the step that takes or defers.
    fn gate_open(&self, inner: &mut Inner, now: Duration) -> bool {
        if word::starting(self.word.load()) {
            self.finish_take(inner);
        }
        match inner.window {
            None => true,
            Some(w) => now >= w.end || inner.last_read_n.unwrap_or(0) != w.n,
        }
    }

    /// E5: takes `action`, or the due one when it outranks it, in a step
    /// that judged the gate open. A checkout's compare-and-swap that lands
    /// between that judging and this step's own compare-and-swap begins a
    /// take, which this step finishes, starting a window: the gate is judged
    /// again, and `action` is left due when it's closed. Whether it was
    /// taken.
    fn take(&self, inner: &mut Inner, action: Action) -> bool {
        let now = self.now();
        let n = inner.last_read_n.unwrap_or(0);
        loop {
            let w = self.word.load();
            if word::starting(w) {
                self.finish_take(inner);
                if !self.gate_open(inner, self.now()) {
                    self.set_due(inner, action);
                    return false;
                }
                continue;
            }
            hook!(self, BeforeSwap);
            let a = Action::from_bits(word::due(w)).map_or(action, |due| due.max(action));
            if a == Action::Salt {
                self.new_salt(inner, n);
            }
            let raised = if a == Action::Replace {
                word::raise_conn(w)
            } else {
                word::raise_stmt(w)
            };
            if self.word.swap(w, word::with_due(raised, 0)).is_ok() {
                self.took(inner, a, now, n);
                return true;
            }
        }
    }

    fn new_salt(&self, inner: &mut Inner, n: u64) {
        let salt = fresh_salt();
        inner.salt = salt;
        if self.cfg.marker {
            self.marker.write([n, salt]);
        }
    }

    fn took(&self, inner: &mut Inner, a: Action, now: Duration, n: u64) {
        Counters::add(&self.counters.actions_taken);
        if a == Action::Salt {
            Counters::add(&self.counters.salts_added);
        }
        self.start_window(inner, now, n);
        self.clear_tables(inner);
    }

    fn set_due(&self, inner: &mut Inner, action: Action) {
        loop {
            let w = self.word.load();
            if word::starting(w) {
                self.finish_take(inner);
                // Judged again: the take just started a window.
                if self.gate_open(inner, self.now()) {
                    let _ = self.take(inner, action);
                    return;
                }
                continue;
            }
            let due = Action::from_bits(word::due(w)).map_or(action, |d| d.max(action));
            if self.word.swap(w, word::with_due(w, due as u8)).is_ok() {
                Counters::add(&self.counters.actions_deferred);
                return;
            }
        }
    }

    /// A checkout's take, done as one step, under `n0`, the last-read `<n>`
    /// the step started with: a take begun during a step that moved `<n>`
    /// counts as begun before the move.
    fn finish_take(&self, inner: &mut Inner) {
        let n0 = inner.n0;
        let now = self.now();
        loop {
            let w = self.word.load();
            if !word::starting(w) {
                return;
            }
            let Some(a) = Action::from_bits(word::due(w)) else {
                if self.word.swap(w, w & !word::STARTING).is_ok() {
                    return;
                }
                continue;
            };
            if a == Action::Salt {
                self.new_salt(inner, n0);
            }
            let raised = if a == Action::Replace {
                word::raise_conn(w)
            } else {
                word::raise_stmt(w)
            };
            if self
                .word
                .swap(w, word::with_due(raised, 0) & !word::STARTING)
                .is_ok()
            {
                self.took(inner, a, now, n0);
                return;
            }
        }
    }

    /// A request (R-0982), judged in its step by the pool's last-read `<n>`.
    /// `unread`: its call hasn't read `<n>`, isn't in an open transaction and
    /// isn't on a held connection; straight to Postgres with the window
    /// closed it then reads.
    pub(crate) fn request(&self, action: Action, unread: bool) -> Req {
        let mut inner = self.lock();
        hook!(self, Step);
        let now = self.now();
        if self.gate_open(&mut inner, now) {
            return if self.take(&mut inner, action) {
                Req::Taken
            } else {
                Req::Due
            };
        }
        if unread && !self.cfg.pooled {
            return Req::Read;
        }
        self.set_due(&mut inner, action);
        Req::Due
    }

    /// A request's own read applied, then the request judged, in one step:
    /// whether the read counted as moved, and the request's outcome.
    pub(crate) fn request_read(
        &self,
        action: Action,
        ticket: u64,
        read: Option<&Read>,
    ) -> (bool, Req) {
        let mut inner = self.lock();
        let moved = self.arrive_in(&mut inner, ticket, read);
        let now = self.now();
        if self.gate_open(&mut inner, now) {
            let req = if self.take(&mut inner, action) {
                Req::Taken
            } else {
                Req::Due
            };
            (moved, req)
        } else {
            self.set_due(&mut inner, action);
            (moved, Req::Due)
        }
    }

    /// R-0981's test, in the step that applies the call's read, or with no
    /// read (`read: None`), which judges by the last-read `<n>`: whether the
    /// connection is old, and the epoch the test used.
    pub(crate) fn old(
        &self,
        conn: &ConnState,
        ticket: Option<u64>,
        read: Option<&Read>,
    ) -> (bool, u64) {
        let mut inner = self.lock();
        if let Some(t) = ticket {
            self.arrive_in(&mut inner, t, read);
        }
        let now = self.now();
        let n = inner.last_read_n.unwrap_or(0);
        let fresh = match inner.epoch {
            None => true,
            Some(e) => now >= e.end || e.n != n,
        };
        if fresh {
            inner.next_epoch += 1;
            inner.epoch = Some(Epoch {
                id: inner.next_epoch,
                t: now,
                n,
                end: now + self.cfg.cooldown,
                suspended: false,
                extras_ended: false,
            });
            Counters::add(&self.counters.stale_epochs);
        }
        let e = inner.epoch.expect("set");
        let by_server = self.cfg.several
            && read.is_some()
            && conn.under.is_some_and(|u| u.changed(read.expect("some")));
        ((conn.opened_at < e.t || by_server) && !e.suspended, e.id)
    }

    /// Whether the epoch in force is suspended.
    pub(crate) fn suspended(&self) -> bool {
        self.lock().epoch.is_some_and(|e| e.suspended)
    }

    /// The step that decides a replacement: beside the old connection when
    /// the pool's extra is free, the epoch's extras haven't ended and
    /// `take_budget` takes the extra against the process's budget, which every
    /// pool on the server shares; otherwise in the old one's slot.
    /// `take_budget` runs only when the rest allows an extra, so a budget it
    /// takes always goes with the pool's bit, and both are given back
    /// together after the open ([`replaced_giving`](Self::replaced_giving)),
    /// or when the call is dropped first
    /// ([`extra_dropped`](Self::extra_dropped)).
    pub(crate) fn replacement(
        &self,
        epoch: u64,
        take_budget: impl FnOnce() -> bool,
    ) -> Replacement {
        let mut inner = self.lock();
        let ended = inner.epoch.is_some_and(|e| e.id == epoch && e.extras_ended);
        if !inner.extra && !ended && take_budget() {
            inner.extra = true;
            Replacement::Extra
        } else {
            Replacement::InSlot
        }
    }

    /// The step after a replacement's open: gives back the extra; a `53300`
    /// beside the old connection ends that epoch's extras; a failed open
    /// suspends it, unless a newer one has started since.
    pub(crate) fn replaced(&self, epoch: u64, how: Replacement, opened: Opened) {
        self.replaced_giving(epoch, how, opened, || ());
    }

    /// [`replaced`](Self::replaced), giving back the process's budget
    /// `replacement`'s `take_budget` took with `give_budget`, in the same
    /// step as the pool's bit.
    pub(crate) fn replaced_giving(
        &self,
        epoch: u64,
        how: Replacement,
        opened: Opened,
        give_budget: impl FnOnce(),
    ) {
        let mut inner = self.lock();
        if how == Replacement::Extra {
            inner.extra = false;
            give_budget();
        }
        if let Some(e) = inner.epoch.as_mut().filter(|e| e.id == epoch) {
            match opened {
                Opened::TooMany if how == Replacement::Extra => e.extras_ended = true,
                Opened::TooMany | Opened::Failed => e.suspended = true,
                Opened::Ok => {}
            }
        }
        if opened == Opened::Ok {
            Counters::add(&self.counters.stale_replacements);
        }
    }

    /// The step when a call is dropped (a timeout, a cancel or a panic)
    /// while its replacement opens the extra: gives back the pool's bit and,
    /// in the same step, the process's budget with `give_budget`. The open's
    /// result is unknown, so it neither suspends the epoch nor ends its
    /// extras, and counts no replacement (review 2's S14-16).
    pub(crate) fn extra_dropped(&self, give_budget: impl FnOnce()) {
        let mut inner = self.lock();
        inner.extra = false;
        give_budget();
    }

    /// Counts a held connection marked for replacement on release (row A4).
    pub(crate) fn replace_on_release(&self) {
        Counters::add(&self.counters.stale_replacements);
    }

    // ---- Pending entries and the cool-down ---------------------------------

    fn expire(&self, inner: &mut Inner, now: Duration) {
        let before = inner.pending.len();
        inner.pending.retain(|p| {
            let keep = now < p.expiry;
            if !keep {
                self.slots[p.slot].write([0, 0, 0]);
            }
            keep
        });
        if inner.pending.len() != before {
            self.set_count(inner.pending.len());
        }
        inner.cooldown.retain(|&(_, expiry)| now < expiry);
    }

    fn write_slot(&self, p: &Pend) {
        let bits = (u64::from(p.entry.marked) * MARKED)
            | (u64::from(p.entry.xx) * XX)
            | (u64::from(p.entry.replace) * REPLACE);
        let expiry = nanos(p.expiry).min(u64::MAX >> BITS_WIDTH) << BITS_WIDTH;
        self.slots[p.slot].write([p.text, p.entry.bytes.unwrap_or(0), expiry | bits]);
    }

    /// *Entry*, in a row: creates or refreshes the statement's entry, its
    /// confirming bytes this call's, marked by a `0A000`, its `XX000` bit by
    /// an `XX000`, its *replace* bit cleared, its expiry unchanged. Nothing
    /// with pending entries off.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "made by step 20's rows B1, B2 and D1")
    )]
    pub(crate) fn entry(&self, text: u64, bytes: u64, marked: bool, xx: bool) {
        let Some(expiry) = self.cfg.pending_expiry.filter(|_| self.cfg.pending_on()) else {
            return;
        };
        let mut inner = self.lock();
        let now = self.now();
        self.expire(&mut inner, now);
        let entry = Entry {
            bytes: Some(bytes),
            marked,
            xx,
            replace: false,
        };
        if let Some(p) = inner.pending.iter_mut().find(|p| p.text == text) {
            p.entry = entry;
            let p = *p;
            self.write_slot(&p);
            return;
        }
        if inner.pending.len() >= self.cfg.pending_max {
            let oldest = inner.pending.remove(0);
            self.slots[oldest.slot].write([0, 0, 0]);
        }
        let used: Vec<usize> = inner.pending.iter().map(|p| p.slot).collect();
        let slot = (0..self.slots.len())
            .find(|s| !used.contains(s))
            .expect("a free slot below the cap");
        let p = Pend {
            slot,
            text,
            entry,
            expiry: now + expiry,
        };
        self.write_slot(&p);
        inner.pending.push(p);
        self.set_count(inner.pending.len());
    }

    /// Row B2's `expect_confirm`: sets the entry's *replace* bit when it holds
    /// the call's bytes. Whether it did.
    #[cfg_attr(not(test), expect(dead_code, reason = "called by step 20's row B2"))]
    pub(crate) fn mark_replace(&self, text: u64, bytes: u64) -> bool {
        let mut inner = self.lock();
        let Some(p) = inner
            .pending
            .iter_mut()
            .find(|p| p.text == text && p.entry.bytes == Some(bytes))
        else {
            return false;
        };
        p.entry.replace = true;
        let p = *p;
        self.write_slot(&p);
        true
    }

    /// Removes the statement's entry.
    pub(crate) fn remove_entry(&self, text: u64) {
        let mut inner = self.lock();
        if let Some(i) = inner.pending.iter().position(|p| p.text == text) {
            let p = inner.pending.remove(i);
            self.slots[p.slot].write([0, 0, 0]);
            self.set_count(inner.pending.len());
        }
    }

    /// Ends the entry's confirming role, clearing its bytes only if it still
    /// holds `bytes`; the entry stays.
    pub(crate) fn end_confirm(&self, text: u64, bytes: u64) {
        let mut inner = self.lock();
        if let Some(p) = inner
            .pending
            .iter_mut()
            .find(|p| p.text == text && p.entry.bytes == Some(bytes))
        {
            p.entry.bytes = None;
            let p = *p;
            self.write_slot(&p);
        }
    }

    /// Expires what time has ended (E7): pending and cool-down entries. Every
    /// step that reads the tables expires them first; tests call it alone.
    #[cfg(test)]
    pub(crate) fn tick(&self) {
        let mut inner = self.lock();
        let now = self.now();
        self.expire(&mut inner, now);
    }

    /// Whether the statement is in the cool-down, behind PgBouncer.
    pub(crate) fn in_cooldown(&self, text: u64) -> bool {
        let mut inner = self.lock();
        let now = self.now();
        self.expire(&mut inner, now);
        inner.cooldown.iter().any(|&(t, _)| t == text)
    }

    /// Puts the statement in the cool-down, the oldest dropped at the cap.
    pub(crate) fn cooldown(&self, text: u64) {
        let mut inner = self.lock();
        let now = self.now();
        self.expire(&mut inner, now);
        inner.cooldown.retain(|&(t, _)| t != text);
        if inner.cooldown.len() >= self.cfg.cooldown_max {
            inner.cooldown.remove(0);
        }
        inner.cooldown.push((text, now + self.cfg.cooldown));
    }

    /// The sizes of the pending and cool-down tables.
    pub(crate) fn table_sizes(&self) -> (usize, usize) {
        let mut inner = self.lock();
        let now = self.now();
        self.expire(&mut inner, now);
        (inner.pending.len(), inner.cooldown.len())
    }
}

// ---- Signals (R-1245) ------------------------------------------------------

/// A server error as the machine reads it: its SQLSTATE, the routine field
/// and the message, none of them translated but the message, and whether it
/// ended the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signal {
    pub(crate) code: String,
    pub(crate) routine: Option<String>,
    pub(crate) message: String,
    /// Sent as `FATAL` or `PANIC`: the server ends the session after it, so
    /// it's R-1245's lost connection, never a signal and on the no-confirm
    /// list, and the caller gets its own typed error, such as
    /// `TransactionTimeout` (review 1's S14-6).
    pub(crate) fatal: bool,
}

impl Signal {
    pub(crate) fn from_db(db: &tokio_postgres::error::DbError) -> Signal {
        use tokio_postgres::error::Severity;
        // The untranslated severity, which every supported server sends; the
        // translated one only if it's missing.
        let fatal = match db.parsed_severity() {
            Some(s) => matches!(s, Severity::Fatal | Severity::Panic),
            None => matches!(db.severity(), "FATAL" | "PANIC"),
        };
        Signal {
            code: db.code().code().to_owned(),
            routine: db.routine().map(str::to_owned),
            message: db.message().to_owned(),
            fatal,
        }
    }

    /// A signal sent as `FATAL`, for tests.
    #[cfg(test)]
    pub(crate) fn fatal(code: &str, message: &str) -> Signal {
        Signal {
            fatal: true,
            ..Signal::new(code, "", message)
        }
    }

    #[cfg(test)]
    pub(crate) fn new(code: &str, routine: &str, message: &str) -> Signal {
        Signal {
            code: code.to_owned(),
            routine: (!routine.is_empty()).then(|| routine.to_owned()),
            message: message.to_owned(),
            fatal: false,
        }
    }

    fn routine(&self) -> &str {
        self.routine.as_deref().unwrap_or("")
    }

    fn retired(&self) -> bool {
        self.message.contains(RETIRED)
    }

    /// `22P02` from `enum_in`.
    fn enum_in(&self) -> bool {
        self.code == "22P02" && self.routine() == "enum_in"
    }

    /// `XX000` `cache lookup failed for type`, an `elog`, never translated.
    fn cache_lookup(&self) -> bool {
        self.code == "XX000" && self.message.starts_with("cache lookup failed for type")
    }

    /// The transient `XX000`.
    pub(crate) fn transient(&self) -> bool {
        self.code == "XX000" && self.message.starts_with("could not open relation with OID")
    }

    /// The statement-class `0A000`: from `RevalidateCachedQuery`, or with no
    /// such routine its English message, but never Postgres 18's
    /// `sql_postrewrite_callback`.
    pub(crate) fn stale_0a000(&self) -> bool {
        self.code == "0A000"
            && match self.routine() {
                "RevalidateCachedQuery" => true,
                "sql_postrewrite_callback" => false,
                _ => self.message == "cached plan must not change result type",
            }
    }

    /// The session-class `42804` from plpgsql's three parameter routines, or
    /// its English message.
    fn param_42804(&self) -> bool {
        self.code == "42804"
            && (matches!(
                self.routine(),
                "plpgsql_param_eval_recfield"
                    | "plpgsql_param_eval_generic"
                    | "plpgsql_param_eval_generic_ro"
            ) || (self.message.starts_with("type of parameter ")
                && self
                    .message
                    .contains("does not match that when preparing the plan")))
    }
}

/// The identifier a retired enum type and its labels carry.
pub(crate) const RETIRED: &str = "_morm_retired_";

/// What cures a signal: R-1245's classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// A fresh statement.
    Statement,
    /// A new session.
    Session,
    /// Neither: returned as it is.
    None,
}

/// What a call is, for the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ctx {
    /// It ran a cached statement, not a fresh run or an unnamed one.
    pub(crate) cached: bool,
    /// Its SQL casts a parameter to a type that isn't built in.
    pub(crate) casts_custom: bool,
    /// A bound parameter's text holds `_morm_retired_`.
    pub(crate) param_retired: bool,
    /// A `db.hold()` connection.
    pub(crate) held: bool,
}

/// Whether an outcome is on R-1245's no-confirm list: a lost connection
/// (`None`), or a SQLSTATE of class `08`, `40`, `53` or `57`, `55P03` or
/// `25P02`.
pub(crate) fn no_confirm(code: Option<&str>) -> bool {
    match code {
        None => true,
        Some(c) => {
            matches!(&c[..2.min(c.len())], "08" | "40" | "53" | "57")
                || c == "55P03"
                || c == "25P02"
        }
    }
}

/// A fresh run's outcome: `Ok`, a server error's SQLSTATE, or a lost
/// connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Ok,
    Error(Signal),
    Lost,
}

impl Outcome {
    /// Its SQLSTATE, `""` for `Ok`; `None` for a lost connection, which an
    /// error that ended the session is too.
    fn code(&self) -> Option<&str> {
        match self {
            Outcome::Ok => Some(""),
            Outcome::Error(s) if !s.fatal => Some(&s.code),
            Outcome::Error(_) | Outcome::Lost => None,
        }
    }

    /// A confirmation of a first error whose SQLSTATE is `first`: it
    /// succeeds, or ends in another SQLSTATE that's off the no-confirm list.
    pub(crate) fn confirms(&self, first: &str) -> bool {
        match self.code() {
            Some("") => true,
            Some(c) => c != first && !no_confirm(Some(c)),
            None => false,
        }
    }

    pub(crate) fn same(&self, first: &str) -> bool {
        self.code() == Some(first)
    }

    pub(crate) fn is_25p02(&self) -> bool {
        self.code() == Some("25P02")
    }

    pub(crate) fn on_no_confirm(&self) -> bool {
        !matches!(self, Outcome::Ok) && no_confirm(self.code())
    }
}

/// R-0981's parameter test: a `22P02` holding `_morm_retired_` whose call
/// binds text holding it is the client's own label, returned as it is.
pub(crate) fn param_test(sig: &Signal, ctx: &Ctx) -> bool {
    sig.code == "22P02" && sig.retired() && ctx.param_retired
}

/// R-1245's rows in their order: the parameter test's, the transient
/// `XX000`, the seventh, then the rest from the top. `cached`: from a cached
/// statement, not a fresh run or an unnamed one. Outside a transaction.
pub(crate) fn class(sig: &Signal, ctx: &Ctx) -> Class {
    if sig.fatal || param_test(sig, ctx) || sig.transient() || no_confirm(Some(&sig.code)) {
        return Class::None;
    }
    // The seventh: a 22P02 from enum_in naming a retired type, from any
    // statement, a cached one included.
    if sig.enum_in() && sig.retired() {
        return Class::Session;
    }
    if ctx.cached {
        if sig.stale_0a000() {
            return Class::Statement;
        }
        // The second: every cached statement's 22P02 from enum_in, reading
        // no message text.
        if sig.enum_in() {
            return Class::Statement;
        }
        // The fourth: XX000 from a cached statement, statement first.
        if sig.cache_lookup() {
            return Class::Statement;
        }
    } else if sig.cache_lookup() {
        // The fifth.
        return Class::Session;
    }
    if sig.param_42804() {
        return Class::Session;
    }
    // The third: any other error from a cached statement that casts a
    // parameter to a type that isn't built in (choice I).
    if ctx.cached && ctx.casts_custom {
        return Class::Statement;
    }
    Class::None
}

// ---- The rows outside a transaction ---------------------------------------

/// What a call does first on an error, outside a transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum First {
    /// The error as it is.
    AsIs,
    /// The transient `XX000`: once more on the same connection.
    RetrySame,
    /// R-0718's fresh run: A1, C1.
    Fresh,
    /// A stale session: A2 to A4, C2.
    Session,
}

pub(crate) fn first(sig: &Signal, ctx: &Ctx) -> First {
    if sig.fatal || param_test(sig, ctx) {
        return First::AsIs;
    }
    if sig.transient() {
        return First::RetrySame;
    }
    match class(sig, ctx) {
        Class::Statement => First::Fresh,
        Class::Session => First::Session,
        Class::None => First::AsIs,
    }
}

/// What a fresh run's outcome asks for, rows A1 and C1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FreshRequest {
    None,
    /// Straight to Postgres: request *clear*, reading `<n>` when its gate
    /// is closed, unless on a held connection.
    Clear {
        unread: bool,
    },
    /// Behind PgBouncer: read `<n>`, then *salt* unless it moved.
    ReadThenSalt,
}

/// What happens after the fresh run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterFresh {
    /// The fresh run's result.
    Fresh,
    /// The original error: the fresh run got `25P02`, never having run.
    Original,
    /// A stale session the fresh run met: A2 to A4, C2.
    Session,
}

pub(crate) fn after_fresh(
    cfg: &Cfg,
    first_sig: &Signal,
    fresh: &Outcome,
    ctx: &Ctx,
) -> (FreshRequest, AfterFresh) {
    let request = if fresh.confirms(&first_sig.code) || first_sig.code == "0A000" {
        if cfg.pooled {
            FreshRequest::ReadThenSalt
        } else {
            FreshRequest::Clear { unread: !ctx.held }
        }
    } else {
        FreshRequest::None
    };
    if fresh.is_25p02() {
        return (request, AfterFresh::Original);
    }
    if let Outcome::Error(s) = fresh {
        let fresh_ctx = Ctx {
            cached: false,
            ..*ctx
        };
        if class(s, &fresh_ctx) == Class::Session && !param_test(s, ctx) {
            return (request, AfterFresh::Session);
        }
    }
    (request, AfterFresh::Fresh)
}

/// A stale session straight to Postgres, after R-0981's read and test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionDecision {
    /// Not old: as it is (A3); `end_read` marks the connection's read at
    /// its call's end, in a pool that reaches several servers with no read.
    AsIs { end_read: bool },
    /// A4: `SchemaChanged`, replaced on release.
    Held { request_replace: bool },
    /// A2: replace, and run the call there; `sure` requested *replace* at
    /// the failure.
    Replace { sure: bool },
}

pub(crate) fn session_decision(
    machine: &Machine,
    sig: &Signal,
    ctx: &Ctx,
    old: bool,
    read_found: bool,
) -> SessionDecision {
    if !old {
        let end_read = machine.cfg.several && !read_found && !ctx.held && !machine.suspended();
        return SessionDecision::AsIs { end_read };
    }
    let sure = sig.code == "42804" || sig.code == "XX000";
    if ctx.held {
        SessionDecision::Held {
            request_replace: sure,
        }
    } else {
        SessionDecision::Replace { sure }
    }
}
