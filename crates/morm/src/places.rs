//! Which server processes a pool may have: a place for each, kept from
//! before its connection opens until the server process has ended, so a
//! process slow to exit still counts against the pool's `max` after its
//! connection has left the pool, or its open was cut off (R-0981, R-0650).
//!
//! `deadpool` counts slots, and a slot is free as soon as its connection is
//! dropped. A new connection takes a place here first, and waits for one
//! while the pool has `max` connections open or still ending. A place goes
//! back when its server process has ended, or `wait_timeout` after its
//! connection closed, so a server that never answers keeps none for ever.
//!
//! Once its pool has closed, a place counts against the process's connection
//! budget for as long ([`Counting`]), R-0650.
//!
//! A call waiting here has left `deadpool`'s own queue, so a connection that
//! comes back meanwhile is handed to it ([`Places::give`]), ahead of calls
//! that came later.
//!
//! A checkout that reuses a connection runs nothing here, and its return
//! only looks whether anyone waits.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::task::AbortHandle;
use tokio::time::{Instant, timeout_at};

use crate::exec::ExtraHeld;
use crate::{Error, Result};

tokio::task_local! {
    /// When a checkout that has had to wait gives up, so its wait for a
    /// slot and its wait for a place are one `wait_timeout` together.
    pub(crate) static DEADLINE: Instant;
}

/// `limit` from now, on tokio's clock.
pub(crate) fn after(limit: Duration) -> Instant {
    let now = Instant::now();
    // A limit too long to add never ends in practice.
    now.checked_add(limit)
        .unwrap_or_else(|| now + Duration::from_secs(60 * 60 * 24 * 365 * 30))
}

/// A pool's places, and the calls waiting for one. `T` is a connection that
/// came back to the pool: dropping one puts it with the pool's idle ones.
pub(crate) struct Places<T> {
    counts: Arc<Counts>,
    /// Calls waiting take a place, or a connection that came back, in the
    /// order they came.
    turn: tokio::sync::Mutex<()>,
    /// How many calls wait: [`Back::waiting`], for a connection's return to
    /// read with no lock.
    waiting: AtomicUsize,
    back: Mutex<Back<T>>,
}

/// The connections handed to the waiting calls and not taken yet, which are
/// put with the idle ones once no call waits.
struct Back<T> {
    waiting: usize,
    given: VecDeque<T>,
}

/// What a call that needs a connection gets.
pub(crate) enum Got<C> {
    /// A place to open one in.
    Place(SlotPlace),
    /// A connection that came back while it waited.
    Back(C),
}

/// Which places are taken, shared with each of them.
struct Counts {
    state: Mutex<State>,
    /// Woken when a place may have come free, or a connection come back.
    freed: Notify,
    /// Woken when the pool closes.
    closing: Notify,
    /// The pool's `wait_timeout`.
    limit: Duration,
}

struct State {
    max: usize,
    closed: bool,
    next: u64,
    taken: HashMap<u64, Entry>,
}

/// One place taken.
struct Entry {
    whose: Taken,
    /// How many of its sockets are open or opening. None opens once the pool
    /// has closed, so a closed pool's place counts only while it has one.
    sockets: u32,
}

/// Whose a taken place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    /// A connection in the pool, or opening for it.
    Open,
    /// A `db.hold()`'s, which goes on when its pool is dropped.
    Held,
    /// One that has left the pool, or whose open failed or was dropped,
    /// until its server process has ended or this time.
    Ending(Instant),
    /// The one beside the pool's `max`, as its momentary extra: a
    /// replacement while it opens, then the connection it replaced, which
    /// has until this time, once it's closing.
    Beside(Option<Instant>),
}

impl State {
    /// A place for a new connection, or when the first one still ending
    /// stops counting, if none ends before.
    fn take(&mut self) -> std::result::Result<u64, Option<Instant>> {
        let now = Instant::now();
        let mut used = 0;
        let mut first: Option<Instant> = None;
        for entry in self.taken.values() {
            match entry.whose {
                Taken::Open | Taken::Held => used += 1,
                Taken::Ending(until) if until > now => {
                    used += 1;
                    first = Some(first.map_or(until, |f| f.min(until)));
                }
                Taken::Ending(_) | Taken::Beside(_) => {}
            }
        }
        if used < self.max {
            Ok(self.add(Taken::Open))
        } else {
            Err(first)
        }
    }

    fn add(&mut self, whose: Taken) -> u64 {
        let id = self.next;
        self.next += 1;
        // No socket opens in one taken after the pool closed.
        if !self.closed {
            self.taken.insert(id, Entry { whose, sockets: 0 });
        }
        id
    }

    /// Makes an open pool's place `whose`. A closed pool's keeps the time it
    /// has.
    fn set(&mut self, id: u64, whose: Taken) {
        if !self.closed
            && let Some(entry) = self.taken.get_mut(&id)
        {
            entry.whose = whose;
        }
    }

    /// Its connection closes now: it counts until `until` at the latest.
    fn ending(&mut self, id: u64, until: Instant) {
        if let Some(entry) = self.taken.get_mut(&id) {
            entry.whose = match entry.whose {
                Taken::Open | Taken::Held => Taken::Ending(until),
                Taken::Beside(None) => Taken::Beside(Some(until)),
                ending => ending,
            };
        }
    }
}

impl Counts {
    /// Wakes what may wait for a place: a call, or, once the pool has
    /// closed, a pool that starts and waits for this one's budget share.
    fn changed(&self, closed: bool) {
        self.freed.notify_one();
        if closed {
            crate::pool::share_may_be_back();
        }
    }
}

/// A closed pool's server processes that count against the budget still.
pub(crate) struct Counting(Arc<Counts>);

impl Counting {
    /// `None` once there's none, for good. Otherwise when the last one stops
    /// counting at the latest, or `Some(None)` while a hold that outlives
    /// its pool has one.
    pub(crate) fn until(&self) -> Option<Option<Instant>> {
        let now = Instant::now();
        let mut last = None;
        for entry in lock(&self.0.state).taken.values() {
            match entry.whose {
                Taken::Open | Taken::Held | Taken::Beside(None) => return Some(None),
                Taken::Ending(until) | Taken::Beside(Some(until)) if until > now => {
                    last = last.max(Some(until));
                }
                Taken::Ending(_) | Taken::Beside(_) => {}
            }
        }
        last.map(Some)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl<T> Places<T> {
    pub(crate) fn new(max: usize, limit: Duration) -> Places<T> {
        Places {
            counts: Arc::new(Counts {
                state: Mutex::new(State {
                    max,
                    closed: false,
                    next: 0,
                    taken: HashMap::new(),
                }),
                freed: Notify::new(),
                closing: Notify::new(),
                limit,
            }),
            turn: tokio::sync::Mutex::new(()),
            waiting: AtomicUsize::new(0),
            back: Mutex::new(Back {
                waiting: 0,
                given: VecDeque::new(),
            }),
        }
    }

    /// Sets how many there are, as the pool is sized.
    pub(crate) fn resize(&self, max: usize) {
        lock(&self.counts.state).max = max;
        self.counts.freed.notify_one();
    }

    /// How many there are now.
    pub(crate) fn max(&self) -> usize {
        lock(&self.counts.state).max
    }

    /// Gives no more places, nor opens a socket in one: a call waiting for
    /// one gets `PoolClosed` (R-1304). Each server process counts from now
    /// until it has ended, `wait_timeout` at the latest, but with
    /// `keep_held` a hold's counts as long as the hold has it. Only the
    /// first call does anything.
    pub(crate) fn close(&self, keep_held: bool) {
        {
            let mut state = lock(&self.counts.state);
            if state.closed {
                return;
            }
            state.closed = true;
            let until = after(self.counts.limit);
            state.taken.retain(|_, entry| entry.sockets > 0);
            let ids: Vec<u64> = state
                .taken
                .iter()
                .filter(|(_, entry)| !(keep_held && entry.whose == Taken::Held))
                .map(|(id, _)| *id)
                .collect();
            for id in ids {
                state.ending(id, until);
            }
        }
        self.counts.closing.notify_waiters();
        self.counts.changed(true);
    }

    /// What of it counts against the budget, once it has closed.
    pub(crate) fn counting(&self) -> Counting {
        Counting(Arc::clone(&self.counts))
    }

    pub(crate) fn is_closed(&self) -> bool {
        lock(&self.counts.state).closed
    }

    /// Waits until the pool has closed.
    pub(crate) async fn closed(&self) {
        let closing = self.counts.closing.notified();
        let mut closing = std::pin::pin!(closing);
        closing.as_mut().enable();
        if !self.is_closed() {
            closing.await;
        }
    }

    fn place(&self, id: u64, extra: Option<ExtraHeld>) -> Arc<Place> {
        Arc::new(Place {
            counts: Arc::clone(&self.counts),
            id,
            extra: Mutex::new(extra.map(|held| Extra {
                _held: held,
                runtime: Handle::current(),
                timer: None,
            })),
        })
    }

    /// A place for a connection about to open. When the pool has `max`
    /// already, it waits until `deadline` for a server process to end or a
    /// connection to come back, then `PoolBusy`. `idle` takes one of the
    /// pool's idle connections, if it has any: one may have come back just
    /// before this call began to wait. `usable` takes one out of the pool,
    /// or closes it when it can't be handed out.
    pub(crate) async fn take<C>(
        &self,
        deadline: Instant,
        idle: impl Fn() -> Option<T>,
        usable: impl Fn(T) -> Option<C>,
    ) -> Result<Got<C>> {
        let _waiting = Waiting::new(self);
        let waited = timeout_at(deadline, async {
            let _turn = self.turn.lock().await;
            loop {
                let first = match self.look(&idle, &usable)? {
                    Ok(got) => return Ok(got),
                    Err(first) => first,
                };
                // Only the call whose turn it is waits here, and a wake
                // between the look and this wait is kept for it.
                let freed = self.counts.freed.notified();
                match first {
                    Some(at) => drop(timeout_at(at, freed).await),
                    None => freed.await,
                }
            }
        })
        .await;
        match waited {
            Ok(got) => got,
            // One that ended, stopped counting or came back just now.
            Err(_) => self.look(&idle, &usable)?.map_err(|_| Error::PoolBusy),
        }
    }

    /// What there is now: a connection handed over, a place, or an idle
    /// connection. Otherwise when the first place still ending stops
    /// counting.
    fn look<C>(
        &self,
        idle: &impl Fn() -> Option<T>,
        usable: &impl Fn(T) -> Option<C>,
    ) -> Result<std::result::Result<Got<C>, Option<Instant>>> {
        if self.is_closed() {
            return Err(Error::PoolClosed);
        }
        let given = || lock(&self.back).given.pop_front();
        if let Some(back) = std::iter::from_fn(given).find_map(usable) {
            return Ok(Ok(Got::Back(back)));
        }
        let taken = lock(&self.counts.state).take();
        Ok(match taken {
            Ok(id) => Ok(Got::Place(SlotPlace::new(self.place(id, None)))),
            Err(first) => std::iter::from_fn(idle)
                .find_map(usable)
                .map(Got::Back)
                .ok_or(first),
        })
    }

    /// Takes a connection that comes back to the pool: for the first call
    /// waiting here, if any, otherwise with the idle ones.
    pub(crate) fn give(&self, back: impl Into<T>) {
        if self.waiting.load(Ordering::Relaxed) > 0 {
            let mut to = lock(&self.back);
            // Under the lock: the last call to leave puts back what it
            // finds here, so nothing is left behind.
            if to.waiting > 0 {
                to.given.push_back(back.into());
                drop(to);
                self.counts.freed.notify_one();
                return;
            }
        }
        self.put_idle(back);
    }

    /// Puts a connection with the pool's idle ones, which wakes the calls in
    /// `deadpool`'s queue, and one that began to wait here meanwhile.
    fn put_idle(&self, back: impl Into<T>) {
        drop(back);
        // Either that call finds it as it looks at the idle ones, under the
        // lock `deadpool` has them in, or it looked before this took that
        // lock, and then its count, made before it looked, is seen here.
        if self.waiting.load(Ordering::Relaxed) > 0 {
            self.counts.freed.notify_one();
        }
    }

    /// The place beside the pool's `max` that a replacement opens in, which
    /// keeps the pool's extra and its part of the budget.
    pub(crate) fn beside(&self, extra: ExtraHeld) -> Arc<Place> {
        let id = lock(&self.counts.state).add(Taken::Beside(None));
        self.place(id, Some(extra))
    }
}

/// A call that waits, counted until it has what it needs or is dropped.
struct Waiting<'a, T>(&'a Places<T>);

impl<'a, T> Waiting<'a, T> {
    fn new(places: &'a Places<T>) -> Waiting<'a, T> {
        let mut back = lock(&places.back);
        back.waiting += 1;
        places.waiting.store(back.waiting, Ordering::Relaxed);
        Waiting(places)
    }
}

impl<T> Drop for Waiting<'_, T> {
    fn drop(&mut self) {
        let left = {
            let mut back = lock(&self.0.back);
            back.waiting -= 1;
            self.0.waiting.store(back.waiting, Ordering::Relaxed);
            if back.waiting > 0 {
                return;
            }
            std::mem::take(&mut back.given)
        };
        for back in left {
            self.0.put_idle(back);
        }
    }
}

/// One place, kept by its connection's slot, or the open that is to be one,
/// and by the task that reads each of its sockets to the server's
/// end-of-file ([`SocketPlace`]): free once all have let it go, or, in a
/// closed pool, once the tasks have.
pub(crate) struct Place {
    counts: Arc<Counts>,
    id: u64,
    /// The pool's momentary extra, on the place beside its `max`.
    extra: Mutex<Option<Extra>>,
}

/// The momentary extra, and what gives it back at the latest.
struct Extra {
    _held: ExtraHeld,
    runtime: Handle,
    /// Gives it back `wait_timeout` after the connection beside the pool's
    /// `max` closed, whatever its socket task is waiting for.
    timer: Option<AbortHandle>,
}

impl Drop for Extra {
    fn drop(&mut self) {
        if let Some(timer) = &self.timer {
            timer.abort();
        }
    }
}

impl Place {
    /// Its connection has left the pool, or never got there: it counts until
    /// its server process has ended, `wait_timeout` from now at the latest,
    /// and so does the extra, if it has it.
    fn ending(self: &Arc<Self>) {
        let limit = self.counts.limit;
        let closed = {
            let mut state = lock(&self.counts.state);
            state.ending(self.id, after(limit));
            state.closed
        };
        self.counts.changed(closed);
        if let Some(extra) = &mut *lock(&self.extra)
            && extra.timer.is_none()
        {
            let place = Arc::downgrade(self);
            let _in = extra.runtime.enter();
            let end = tokio::time::sleep(limit);
            let timer = extra.runtime.spawn(async move {
                end.await;
                if let Some(place) = place.upgrade() {
                    let extra = lock(&place.extra).take();
                    drop(extra);
                }
            });
            extra.timer = Some(timer.abort_handle());
        }
    }

    /// A replacement that opened beside `old` takes its place, and `old`
    /// keeps the extra until its server process has ended.
    fn replace(&self, old: &Place) {
        {
            let mut state = lock(&self.counts.state);
            state.set(self.id, Taken::Open);
            state.set(old.id, Taken::Beside(None));
        }
        let extra = lock(&self.extra).take();
        *lock(&old.extra) = extra;
    }
}

impl Drop for Place {
    /// Its server process has ended, or its time is up. The extra, if it
    /// has it, goes back with it.
    fn drop(&mut self) {
        let closed = {
            let mut state = lock(&self.counts.state);
            state.taken.remove(&self.id);
            state.closed
        };
        self.counts.changed(closed);
    }
}

/// A place as one of its sockets has it, from before it opens until its
/// server process has ended, or its time is up.
pub(crate) struct SocketPlace(Arc<Place>);

impl SocketPlace {
    /// For a socket about to open, unless the pool has closed.
    pub(crate) fn new(place: &Arc<Place>) -> Result<SocketPlace> {
        let mut state = lock(&place.counts.state);
        if state.closed {
            return Err(Error::PoolClosed);
        }
        if let Some(entry) = state.taken.get_mut(&place.id) {
            entry.sockets += 1;
        }
        drop(state);
        Ok(SocketPlace(Arc::clone(place)))
    }

    /// How long after its connection closed it's kept at most.
    pub(crate) fn limit(&self) -> Duration {
        self.0.counts.limit
    }
}

impl Drop for SocketPlace {
    fn drop(&mut self) {
        let (counts, id) = (&self.0.counts, self.0.id);
        let closed = {
            let mut state = lock(&counts.state);
            let closed = state.closed;
            if let Some(entry) = state.taken.get_mut(&id) {
                entry.sockets -= 1;
                if closed && entry.sockets == 0 {
                    state.taken.remove(&id);
                }
            }
            closed
        };
        // In an open pool its slot may have it still; if not, the place
        // drops next, and wakes a call then.
        if closed {
            counts.changed(true);
        }
    }
}

/// A slot's place, or that of an open that is to be one: once this drops,
/// the place counts only until the connection's server process has ended.
pub(crate) struct SlotPlace(Option<Arc<Place>>);

impl SlotPlace {
    pub(crate) fn new(place: Arc<Place>) -> SlotPlace {
        SlotPlace(Some(place))
    }

    /// The place, for the sockets opened in it.
    pub(crate) fn place(&self) -> Option<&Arc<Place>> {
        self.0.as_ref()
    }

    /// The connection closes now, before its slot drops.
    pub(crate) fn ending(&self) {
        if let Some(place) = &self.0 {
            place.ending();
        }
    }

    /// Takes it out, for the connection that opens in the slot next.
    pub(crate) fn take(&mut self) -> SlotPlace {
        SlotPlace(self.0.take())
    }

    /// The next connection opens in it now, the one before having ended or
    /// run out of time.
    pub(crate) fn reopen(&self) {
        if let Some(place) = &self.0 {
            lock(&place.counts.state).set(place.id, Taken::Open);
        }
    }

    /// A hold has its connection now: whether it can, its pool not closed.
    pub(crate) fn hold(&self) -> bool {
        let Some(place) = &self.0 else { return false };
        let mut state = lock(&place.counts.state);
        state.set(place.id, Taken::Held);
        !state.closed
    }

    /// The hold is done with it, but a statement still runs there: it's as
    /// any other's until it has closed, or, in a closed pool, ends now.
    pub(crate) fn unhold(&self) {
        if let Some(place) = &self.0 {
            let closed = {
                let mut state = lock(&place.counts.state);
                state.set(place.id, Taken::Open);
                state.closed
            };
            if closed {
                place.ending();
            }
        }
    }

    /// This slot's connection, opened beside `old`'s, takes its place.
    pub(crate) fn replace(&self, old: &SlotPlace) {
        if let (Some(new), Some(old)) = (&self.0, &old.0) {
            new.replace(old);
        }
    }
}

impl Drop for SlotPlace {
    fn drop(&mut self) {
        self.ending();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stale::{Cfg, Machine, Opened, Replacement};

    const W: Duration = Duration::from_secs(5);

    /// A place for a connection, in a pool with none idle and none coming
    /// back.
    async fn take(places: &Places<()>, deadline: Instant) -> Result<SlotPlace> {
        match places.take(deadline, || None, Some).await? {
            Got::Place(place) => Ok(place),
            Got::Back(()) => panic!("none came back"),
        }
    }

    /// A connection in the pool: its slot's hold on its place, and its
    /// socket task's.
    async fn open(places: &Places<()>) -> (SlotPlace, Arc<Place>) {
        let place = take(places, after(W)).await.expect("a place");
        let task = Arc::clone(place.place().expect("taken"));
        (place, task)
    }

    /// A pool's stale-session machine, and the epoch a replacement is for.
    fn machine() -> (Arc<Machine>, u64) {
        let machine = Arc::new(Machine::new(Cfg {
            pooled: false,
            marker: false,
            several: false,
            cooldown: Duration::from_secs(60),
            cooldown_max: 64,
            pending_expiry: None,
            pending_max: 0,
        }));
        let conn = machine.conn_state(None);
        let (_, epoch) = machine.old(&conn, None, None);
        (machine, epoch)
    }

    /// Whether `f` is still waiting once everything that can run has.
    async fn waits<F: Future>(f: std::pin::Pin<&mut F>) -> bool {
        tokio::time::timeout(Duration::ZERO, f).await.is_err()
    }

    // covers: R-0981, R-0650
    #[tokio::test(start_paused = true)]
    async fn a_place_counts_until_its_server_process_has_ended() {
        let places = Places::new(2, W);
        let (slot_a, task_a) = open(&places).await;
        let (slot_b, task_b) = open(&places).await;
        let mut third = std::pin::pin!(take(&places, after(W)));
        assert!(waits(third.as_mut()).await, "two of two taken");
        // Out of the pool, but its server process hasn't ended.
        drop(slot_a);
        tokio::time::advance(W / 2).await;
        assert!(waits(third.as_mut()).await, "still ending");
        drop(task_a);
        let start = Instant::now();
        let third = third.await.expect("its process has ended");
        assert_eq!(start.elapsed(), Duration::ZERO, "woken, not timed");
        // A slot and its task end in either order.
        drop(task_b);
        let mut fourth = std::pin::pin!(take(&places, after(W)));
        assert!(waits(fourth.as_mut()).await, "b's slot is in the pool");
        drop(slot_b);
        let _fourth = fourth.await.expect("b has gone");
        drop(third);
    }

    // covers: R-0981, R-0643
    #[tokio::test(start_paused = true)]
    async fn a_process_that_never_ends_counts_for_wait_timeout_and_no_longer() {
        let places = Places::new(1, W);
        let (slot, _task) = open(&places).await;
        // The checkout that closed it, which waited for nothing before: its
        // own wait_timeout started no earlier, so it opens then.
        drop(slot);
        let start = Instant::now();
        let opened = take(&places, after(W)).await;
        assert!(opened.is_ok());
        assert_eq!(start.elapsed().as_millis(), W.as_millis());
    }

    // covers: R-0981, R-0643
    #[tokio::test(start_paused = true)]
    async fn a_checkout_that_waited_before_waits_only_to_its_own_deadline_then_pool_busy() {
        let places = Places::new(1, W);
        let (slot, task) = open(&places).await;
        let deadline = after(W);
        tokio::time::advance(W - Duration::from_secs(1)).await;
        drop(slot);
        let start = Instant::now();
        // The process still has four of its five seconds left then, so
        // opening beside it would break the bound.
        let r = take(&places, deadline).await;
        assert!(matches!(r, Err(Error::PoolBusy)));
        assert_eq!(start.elapsed().as_millis(), 1000);
        // One whose time is already up waits for nothing.
        let r = take(&places, Instant::now()).await;
        assert!(matches!(r, Err(Error::PoolBusy)));
        assert_eq!(start.elapsed().as_millis(), 1000);
        drop(task);
        assert!(take(&places, Instant::now()).await.is_ok(), "a free place");
    }

    // covers: R-0981, R-0643
    #[tokio::test(start_paused = true)]
    async fn waiting_calls_take_places_in_order_and_a_dropped_one_takes_none() {
        let places = Places::new(1, W);
        let (slot, task) = open(&places).await;
        let mut first = Box::pin(take(&places, after(W)));
        let mut second = Box::pin(take(&places, after(W)));
        let mut third = Box::pin(take(&places, after(W)));
        assert!(waits(first.as_mut()).await);
        assert!(waits(second.as_mut()).await);
        assert!(waits(third.as_mut()).await);
        drop(slot);
        // Freed for the first, which is dropped before it looks.
        drop(task);
        drop(first);
        assert!(waits(third.as_mut()).await, "the second's turn");
        let second = second.await.expect("the dropped call's wake isn't lost");
        assert!(waits(third.as_mut()).await);
        drop(second);
        assert!(third.await.is_ok());
    }

    // covers: R-0981, R-1304
    #[tokio::test(start_paused = true)]
    async fn a_closed_pool_ends_every_wait_for_a_place() {
        let places = Places::new(1, W);
        let (_slot, _task) = open(&places).await;
        let mut first = std::pin::pin!(take(&places, after(W)));
        let mut second = std::pin::pin!(take(&places, after(W)));
        assert!(waits(first.as_mut()).await);
        assert!(waits(second.as_mut()).await);
        let start = Instant::now();
        places.close(false);
        assert!(matches!(first.await, Err(Error::PoolClosed)));
        assert!(matches!(second.await, Err(Error::PoolClosed)));
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    // covers: R-0650
    #[tokio::test(start_paused = true)]
    async fn a_closed_pool_counts_each_process_until_it_has_ended_or_its_time_is_up() {
        for keep_held in [false, true] {
            let places = Places::new(6, W);
            let mut slots = Vec::new();
            let mut sockets = Vec::new();
            for _ in 0..5 {
                let slot = take(&places, after(W)).await.unwrap();
                sockets.push(SocketPlace::new(slot.place().unwrap()).unwrap());
                slots.push(slot);
            }
            let unopened = take(&places, after(W)).await.unwrap();
            // The first left the pool a second ago, the second's process has
            // ended with its slot still in use, and a hold has the third.
            drop(slots.remove(0));
            drop(sockets.remove(1));
            assert!(slots[1].hold());
            tokio::time::advance(Duration::from_secs(1)).await;
            places.close(keep_held);
            let end = Instant::now() + W;
            let counting = places.counting();
            let hold = keep_held.then_some(None);
            assert_eq!(counting.until(), Some(hold.unwrap_or(Some(end))));
            // No socket opens from now on, and a hold starts on none.
            let late = SocketPlace::new(unopened.place().unwrap());
            assert!(matches!(late, Err(Error::PoolClosed)));
            assert!(!slots[2].hold());
            slots[2].reopen();
            // A hold dropped mid-statement has its wait_timeout from then.
            tokio::time::advance(Duration::from_secs(1)).await;
            slots[1].unhold();
            let held_end = if keep_held { Instant::now() + W } else { end };
            assert_eq!(counting.until(), Some(Some(held_end)));
            // Each ends, its slot still there.
            drop(sockets.remove(1));
            assert_eq!(counting.until(), Some(Some(end)));
            drop(sockets.remove(0));
            drop(sockets.remove(0));
            assert_eq!(counting.until(), Some(Some(end)));
            tokio::time::advance(W - Duration::from_millis(1001)).await;
            assert_eq!(counting.until(), Some(Some(end)));
            tokio::time::advance(Duration::from_millis(1)).await;
            assert_eq!(counting.until(), None, "its time is up");
            drop(sockets);
            assert!(lock(&places.counts.state).taken.is_empty());
        }
    }

    // covers: R-0650
    #[tokio::test(start_paused = true)]
    async fn a_closed_pool_counts_a_replacement_and_what_it_replaces() {
        let (machine, _) = machine();
        for replaced in [false, true] {
            let places = Places::new(1, W);
            let (old, _) = open(&places).await;
            let old_socket = SocketPlace::new(old.place().unwrap()).unwrap();
            let new = SlotPlace::new(places.beside(ExtraHeld::unbudgeted(&machine)));
            let new_socket = SocketPlace::new(new.place().unwrap()).unwrap();
            if replaced {
                new.replace(&old);
            }
            places.close(false);
            let end = Instant::now() + W;
            if !replaced {
                new.replace(&old);
            }
            let counting = places.counting();
            drop(old_socket);
            assert_eq!(counting.until(), Some(Some(end)), "the new one's");
            drop(new_socket);
            assert_eq!(counting.until(), None);
        }
    }

    // covers: R-0981, R-0650
    #[tokio::test(start_paused = true)]
    async fn the_replaced_connection_keeps_the_extra_until_its_process_has_ended() {
        let (machine, epoch) = machine();
        let how = || machine.replacement(epoch, || true);
        let places = Places::new(1, W);
        let (old, old_task) = open(&places).await;
        assert_eq!(how(), Replacement::Extra);
        // The new connection opens beside the pool's one place.
        let new_task = places.beside(ExtraHeld::unbudgeted(&machine));
        let new = SlotPlace::new(Arc::clone(&new_task));
        machine.replaced(epoch, Replacement::Extra, Opened::Ok);
        new.replace(&old);
        drop(old);
        tokio::time::advance(W / 2).await;
        assert_eq!(how(), Replacement::InSlot, "the old process is ending");
        // The new one has the pool's one place now.
        assert!(matches!(
            take(&places, Instant::now()).await,
            Err(Error::PoolBusy)
        ));
        drop(old_task);
        assert_eq!(how(), Replacement::Extra, "given back as it ended");
        machine.extra_ended(|| ());
        drop((new, new_task));
        assert!(take(&places, Instant::now()).await.is_ok());
    }
    // covers: R-0981, R-0650
    #[tokio::test(start_paused = true)]
    async fn an_open_that_ended_keeps_its_place_or_the_extra_for_wait_timeout_at_most() {
        // Its socket task waits for an answer that never comes, so it never
        // lets go by itself (P49-1).
        let places = Places::new(1, W);
        let (opening, _task) = open(&places).await;
        // A call already waiting, with much longer to go, is woken to learn
        // when that place stops counting.
        let mut next = std::pin::pin!(take(&places, after(W * 3)));
        assert!(waits(next.as_mut()).await, "still opening");
        let start = Instant::now();
        drop(opening);
        let _next = next.await.expect("counted no longer");
        assert_eq!(start.elapsed().as_millis(), W.as_millis());
        // The extra, on tokio's clock, to the millisecond.
        let (machine, epoch) = machine();
        let how = || machine.replacement(epoch, || true);
        assert_eq!(how(), Replacement::Extra);
        let task = places.beside(ExtraHeld::unbudgeted(&machine));
        tokio::time::sleep(W * 2).await;
        assert_eq!(how(), Replacement::InSlot, "no limit on an open itself");
        drop(SlotPlace::new(Arc::clone(&task)));
        tokio::time::sleep(W - Duration::from_millis(1)).await;
        assert_eq!(how(), Replacement::InSlot, "its process hasn't ended");
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert_eq!(how(), Replacement::Extra, "given back at wait_timeout");
        // It went back once: the place going too gives back no other.
        drop(task);
        assert_eq!(how(), Replacement::InSlot);
        // Ended before that, it goes back at once, and its timer with it.
        let task = places.beside(ExtraHeld::unbudgeted(&machine));
        drop(SlotPlace::new(Arc::clone(&task)));
        drop(task);
        assert_eq!(how(), Replacement::Extra);
        tokio::time::sleep(W * 2).await;
        assert_eq!(how(), Replacement::InSlot);
    }

    // covers: R-0981, R-0650
    #[tokio::test(start_paused = true)]
    async fn the_process_beside_max_takes_none_of_the_pools_own_places() {
        let places = Places::new(2, W);
        let (machine, epoch) = machine();
        let (old, _old_task) = open(&places).await;
        assert_eq!(
            machine.replacement(epoch, || true),
            Replacement::Extra,
            "beside it"
        );
        let new = SlotPlace::new(places.beside(ExtraHeld::unbudgeted(&machine)));
        new.replace(&old);
        drop(old);
        // The old process is still ending, and the pool has one of its two:
        // the second opens without waiting.
        let second = take(&places, Instant::now()).await.expect("below max");
        assert!(take(&places, Instant::now()).await.is_err(), "two of two");
        drop((new, second));
    }

    /// A made-up pool for the calls that wait: its idle connections, and a
    /// connection that goes back to them as it's dropped, as `deadpool`'s
    /// does.
    #[derive(Default)]
    struct Pool {
        idle: Mutex<Vec<Conn>>,
    }

    struct Conn {
        id: u64,
        slot: SlotPlace,
    }

    struct Returned {
        pool: Arc<Pool>,
        conn: Option<Conn>,
    }

    impl Drop for Returned {
        fn drop(&mut self) {
            if let Some(conn) = self.conn.take() {
                lock(&self.pool.idle).push(conn);
            }
        }
    }

    impl Pool {
        fn returned(self: &Arc<Self>, conn: Conn) -> Returned {
            Returned {
                pool: Arc::clone(self),
                conn: Some(conn),
            }
        }

        /// A checkout as the pool's: an idle connection, or what
        /// [`Places::take`] gives.
        async fn get(
            self: &Arc<Self>,
            places: &Places<Returned>,
            deadline: Instant,
        ) -> Result<Conn> {
            let idle = lock(&self.idle).pop();
            match idle {
                Some(conn) => Ok(conn),
                None => self.wait(places, deadline).await,
            }
        }

        /// The same once `deadpool` has found none idle.
        async fn wait(
            self: &Arc<Self>,
            places: &Places<Returned>,
            deadline: Instant,
        ) -> Result<Conn> {
            let idle = || {
                let conn = lock(&self.idle).pop();
                conn.map(|c| self.returned(c))
            };
            let got = places.take(deadline, idle, |mut r| r.conn.take()).await?;
            Ok(match got {
                Got::Back(conn) => conn,
                Got::Place(slot) => Conn {
                    id: slot.place().expect("taken").id,
                    slot,
                },
            })
        }
    }

    // covers: R-0643, R-0650
    #[tokio::test(start_paused = true)]
    async fn a_connection_that_comes_back_goes_to_the_first_call_waiting_at_once() {
        let pool = Arc::new(Pool::default());
        let places = Places::new(2, W);
        let (a, b) = (
            pool.get(&places, after(W)).await.unwrap(),
            pool.get(&places, after(W)).await.unwrap(),
        );
        // b leaves the pool, and its process doesn't end.
        let _b_task = Arc::clone(b.slot.place().unwrap());
        drop(b);
        let id = a.id;
        let mut first = Box::pin(pool.get(&places, after(W)));
        let mut second = Box::pin(pool.get(&places, after(W)));
        let mut third = Box::pin(pool.get(&places, after(W)));
        assert!(waits(first.as_mut()).await);
        assert!(waits(second.as_mut()).await);
        assert!(waits(third.as_mut()).await);
        let start = Instant::now();
        places.give(pool.returned(a));
        assert!(lock(&pool.idle).is_empty(), "no later call can take it");
        assert!(waits(second.as_mut()).await, "the first's turn");
        // The first is dropped before it looks: the next one gets it.
        drop(first);
        let a = second.await.unwrap();
        assert_eq!((a.id, start.elapsed()), (id, Duration::ZERO));
        // The only call left is dropped with one handed to it: it goes with
        // the idle ones, where the next call finds it.
        assert!(waits(third.as_mut()).await);
        places.give(pool.returned(a));
        drop(third);
        assert_eq!(lock(&pool.idle).len(), 1);
        // One that came back after `deadpool` looked and before the call
        // began to wait is found too.
        let a = pool.wait(&places, after(W)).await.unwrap();
        assert_eq!((a.id, start.elapsed()), (id, Duration::ZERO));
        // With nobody waiting it goes with the idle ones.
        places.give(pool.returned(a));
        assert_eq!(lock(&pool.idle).len(), 1);
        // A call at its deadline takes one that is there.
        let a = pool.wait(&places, Instant::now()).await.unwrap();
        assert_eq!(a.id, id);
    }

    /// Runs its function as it's dropped.
    struct AsItDrops(Option<Box<dyn FnOnce()>>);

    impl Drop for AsItDrops {
        fn drop(&mut self) {
            if let Some(f) = self.0.take() {
                f();
            }
        }
    }

    // covers: R-0643, R-0650
    #[tokio::test(start_paused = true)]
    async fn a_call_that_begins_to_wait_just_as_a_connection_goes_idle_is_woken_for_it() {
        use std::cell::{Cell, RefCell};
        use std::task::{Context, Waker};
        type Call = std::pin::Pin<Box<dyn Future<Output = Result<Got<()>>>>>;
        // Leaked, since the connection that comes back holds the call.
        let places: &'static Places<AsItDrops> = Box::leak(Box::new(Places::new(1, W)));
        let idle: &'static Cell<bool> = Box::leak(Box::default());
        let look = || idle.take().then(|| AsItDrops(None));
        let Got::Place(_open) = places.take(after(W), look, |_| Some(())).await.unwrap() else {
            panic!("a place");
        };
        let call: Call = Box::pin(places.take(after(W), look, |_| Some(())));
        let call: &'static RefCell<Call> = Box::leak(Box::new(RefCell::new(call)));
        // No call waits as the connection comes back. One begins to, and
        // finds none idle, just before the connection goes with the idle ones.
        places.give(AsItDrops(Some(Box::new(|| {
            let mut call = call.borrow_mut();
            let first = call.as_mut().poll(&mut Context::from_waker(Waker::noop()));
            assert!(first.is_pending());
            idle.set(true);
        }))));
        let mut call = call.borrow_mut();
        let got = call.as_mut().poll(&mut Context::from_waker(Waker::noop()));
        assert!(
            matches!(got, std::task::Poll::Ready(Ok(Got::Back(())))),
            "its wake was lost"
        );
    }

    /// A small random generator, the same numbers for the same seed.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % n as u64).unwrap()
        }
    }

    // covers: R-0981, R-0650, R-0643
    #[tokio::test(start_paused = true)]
    async fn in_any_order_the_bound_holds_no_wake_is_lost_and_nothing_leaks() {
        type Get<'a> = std::pin::Pin<Box<dyn Future<Output = Result<Conn>> + 'a>>;
        for seed in 1..=400 {
            let mut rng = Rng(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
            let max = 1 + rng.below(4);
            let pool = Arc::new(Pool::default());
            let places = Places::new(max, W);
            // Each call waiting, oldest first, with its deadline; the
            // connections in use; each old process with when it stops
            // counting.
            let mut calls: VecDeque<(Instant, Get<'_>)> = VecDeque::new();
            let mut used: Vec<Conn> = Vec::new();
            let mut ending: Vec<(Instant, Arc<Place>)> = Vec::new();
            for step in 0..120 {
                let now = Instant::now();
                match rng.below(8) {
                    0 | 1 => {
                        let deadline = after(W / 4 * (1 + rng.below(8) as u32));
                        let mut get: Get<'_> = Box::pin(pool.get(&places, deadline));
                        // It takes its place in the queue.
                        match tokio::time::timeout(Duration::ZERO, get.as_mut()).await {
                            Ok(got) => used.push(got.unwrap()),
                            Err(_) => calls.push_back((deadline, get)),
                        }
                    }
                    2 | 3 if !used.is_empty() => {
                        let conn = used.swap_remove(rng.below(used.len()));
                        places.give(pool.returned(conn));
                    }
                    4 if !used.is_empty() => {
                        // Out of the pool, its process slow to end.
                        let conn = used.swap_remove(rng.below(used.len()));
                        ending.push((now + W, Arc::clone(conn.slot.place().unwrap())));
                        drop(conn);
                    }
                    5 if !ending.is_empty() => {
                        ending.swap_remove(rng.below(ending.len()));
                    }
                    6 if !calls.is_empty() => {
                        // Dropped, perhaps with something handed to it.
                        calls.remove(rng.below(calls.len()));
                    }
                    _ => tokio::time::advance(W / 8).await,
                }
                // Sometimes two things happen before any call runs.
                if rng.below(3) == 0 {
                    continue;
                }
                // Every call that can go on has, in order: each poll may
                // wake the next one.
                let now = Instant::now();
                let mut served = true;
                while std::mem::take(&mut served) {
                    let mut i = 0;
                    while i < calls.len() {
                        let (deadline, get) = &mut calls[i];
                        let got = tokio::time::timeout(Duration::ZERO, get.as_mut()).await;
                        let Ok(got) = got else {
                            i += 1;
                            continue;
                        };
                        served = true;
                        match got {
                            Ok(conn) => {
                                assert!(
                                    i == 0 || *deadline <= now,
                                    "{seed}/{step}: served before an older call"
                                );
                                used.push(conn);
                            }
                            Err(e) => {
                                assert!(matches!(e, Error::PoolBusy), "{seed}/{step}: {e:?}");
                                assert!(*deadline <= now, "{seed}/{step}: before its deadline");
                            }
                        }
                        calls.remove(i);
                    }
                }
                let idle = lock(&pool.idle).len();
                let counted = ending.iter().filter(|(until, _)| *until > now).count();
                let open = used.len() + idle + counted;
                assert!(open <= max, "{seed}/{step}: {open} of {max}");
                if let Some((deadline, _)) = calls.front() {
                    assert!(*deadline > now, "{seed}/{step}: past its deadline");
                    assert_eq!(open, max, "{seed}/{step}: a place free and a call waiting");
                    assert_eq!(idle, 0, "{seed}/{step}: one idle and a call waiting");
                }
            }
            drop(calls);
            assert_eq!(lock(&places.back).waiting, 0);
            assert!(lock(&places.back).given.is_empty());
            drop((used, ending));
            let idle = std::mem::take(&mut *lock(&pool.idle));
            drop(idle);
            assert!(
                lock(&places.counts.state).taken.is_empty(),
                "{seed}: leaked"
            );
        }
    }

    // covers: R-0643, R-0650
    #[test]
    fn a_return_on_another_thread_never_misses_a_call_that_begins_to_wait() {
        // One connection and four threads: a call that finds it in use goes
        // on only once it's given back, so with a wake lost it would wait
        // the whole hour.
        let hour = Duration::from_secs(3600);
        let places = Arc::new(Places::new(1, hour));
        let pool = Arc::new(Pool::default());
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let (places, pool) = (Arc::clone(&places), Arc::clone(&pool));
                std::thread::spawn(move || {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .unwrap();
                    runtime.block_on(async {
                        for i in 0..20_000 {
                            let get = pool.get(&places, after(hour));
                            if i % 7 == 0 {
                                // Some are dropped as they wait.
                                let mut get = std::pin::pin!(get);
                                let first = std::future::poll_fn(|cx| {
                                    std::task::Poll::Ready(get.as_mut().poll(cx))
                                });
                                if let std::task::Poll::Ready(got) = first.await {
                                    places.give(pool.returned(got.unwrap()));
                                }
                                continue;
                            }
                            let got = tokio::time::timeout(Duration::from_secs(60), get).await;
                            let conn = got.expect("a wake was lost").unwrap();
                            places.give(pool.returned(conn));
                        }
                    });
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(lock(&pool.idle).len(), 1, "the one connection, idle");
        assert_eq!(lock(&places.counts.state).taken.len(), 1);
    }
}
