//! Which server processes a pool may have: a place for each, kept from
//! before its connection opens until the server process has ended, so a
//! process slow to exit still counts against the pool's `max` after its
//! connection has left the pool (R-0981, R-0650).
//!
//! `deadpool` counts slots, and a slot is free as soon as its connection is
//! dropped. A new connection takes a place here first, and waits for one
//! while the pool has `max` connections open or still ending. A place goes
//! back when its server process has ended, or `wait_timeout` after its
//! connection closed, so a server that never answers keeps none for ever.
//!
//! Nothing here runs at a checkout that reuses a connection.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::Notify;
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

/// A pool's places.
pub(crate) struct Places {
    state: Mutex<State>,
    /// Calls waiting for a place take it in the order they came.
    turn: tokio::sync::Mutex<()>,
    /// Woken when a place may have come free.
    freed: Notify,
    /// The pool's `wait_timeout`.
    limit: Duration,
}

struct State {
    max: usize,
    closed: bool,
    next: u64,
    taken: HashMap<u64, Taken>,
}

/// Whose a taken place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    /// A connection in the pool, or opening for it.
    Open,
    /// One that has left the pool, until its server process has ended or
    /// this time.
    Ending(Instant),
    /// The one beside the pool's `max`, as its momentary extra: a
    /// replacement while it opens, then the connection it replaced.
    Beside,
}

impl State {
    /// A place for a new connection, or when the first one still ending
    /// stops counting, if none ends before.
    fn take(&mut self) -> std::result::Result<u64, Option<Instant>> {
        let now = Instant::now();
        let mut used = 0;
        let mut first: Option<Instant> = None;
        for taken in self.taken.values() {
            match *taken {
                Taken::Open => used += 1,
                Taken::Ending(until) if until > now => {
                    used += 1;
                    first = Some(first.map_or(until, |f| f.min(until)));
                }
                Taken::Ending(_) | Taken::Beside => {}
            }
        }
        if used < self.max {
            Ok(self.add(Taken::Open))
        } else {
            Err(first)
        }
    }

    fn add(&mut self, taken: Taken) -> u64 {
        let id = self.next;
        self.next += 1;
        self.taken.insert(id, taken);
        id
    }
}

impl Places {
    pub(crate) fn new(max: usize, limit: Duration) -> Arc<Places> {
        Arc::new(Places {
            state: Mutex::new(State {
                max,
                closed: false,
                next: 0,
                taken: HashMap::new(),
            }),
            turn: tokio::sync::Mutex::new(()),
            freed: Notify::new(),
            limit,
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sets how many there are, as the pool is sized.
    pub(crate) fn resize(&self, max: usize) {
        self.lock().max = max;
        self.freed.notify_one();
    }

    /// Gives no more places: a call waiting for one gets `PoolClosed`
    /// (R-1304).
    pub(crate) fn close(&self) {
        self.lock().closed = true;
        self.freed.notify_one();
    }

    fn place(self: &Arc<Self>, id: u64, extra: Option<ExtraHeld>) -> Arc<Place> {
        Arc::new(Place {
            places: Arc::clone(self),
            id,
            extra: Mutex::new(extra),
        })
    }

    /// A place for a connection about to open, waiting until `deadline` for
    /// a server process to end when the pool has `max` already, then
    /// `PoolBusy`.
    pub(crate) async fn take(self: &Arc<Self>, deadline: Instant) -> Result<Arc<Place>> {
        let waited = timeout_at(deadline, async {
            let _turn = self.turn.lock().await;
            loop {
                let first = {
                    let mut state = self.lock();
                    if state.closed {
                        return Err(Error::PoolClosed);
                    }
                    match state.take() {
                        Ok(id) => return Ok(id),
                        Err(first) => first,
                    }
                };
                // Only the call whose turn it is waits here, and a wake
                // between the look and this wait is kept for it.
                match first {
                    Some(at) => drop(timeout_at(at, self.freed.notified()).await),
                    None => self.freed.notified().await,
                }
            }
        })
        .await;
        let id = match waited {
            Ok(taken) => taken?,
            // One that ended, or stopped counting, just now.
            Err(_) => self.lock().take().map_err(|_| Error::PoolBusy)?,
        };
        Ok(self.place(id, None))
    }

    /// The place beside the pool's `max` that a replacement opens in, which
    /// keeps the pool's extra and its part of the budget.
    pub(crate) fn beside(self: &Arc<Self>, extra: ExtraHeld) -> Arc<Place> {
        let id = self.lock().add(Taken::Beside);
        self.place(id, Some(extra))
    }
}

/// One place, kept by its connection's slot and by the task that reads its
/// socket to the server's end-of-file: free once both have let it go.
pub(crate) struct Place {
    places: Arc<Places>,
    id: u64,
    /// The pool's momentary extra, on the place beside its `max`.
    extra: Mutex<Option<ExtraHeld>>,
}

impl Place {
    /// How long after its connection closed it's kept at most.
    pub(crate) fn limit(&self) -> Duration {
        self.places.limit
    }

    /// Its connection has left the pool: it counts until its server process
    /// has ended, `wait_timeout` from now at the latest.
    fn ending(&self) {
        {
            let mut state = self.places.lock();
            if let Some(taken @ Taken::Open) = state.taken.get_mut(&self.id) {
                *taken = Taken::Ending(after(self.places.limit));
            }
        }
        self.places.freed.notify_one();
    }

    /// A replacement that opened beside `old` takes its place, and `old`
    /// keeps the extra until its server process has ended.
    fn replace(&self, old: &Place) {
        {
            let mut state = self.places.lock();
            state.taken.insert(self.id, Taken::Open);
            state.taken.insert(old.id, Taken::Beside);
        }
        let extra = lock(&self.extra).take();
        *lock(&old.extra) = extra;
    }
}

fn lock(extra: &Mutex<Option<ExtraHeld>>) -> MutexGuard<'_, Option<ExtraHeld>> {
    extra.lock().unwrap_or_else(|e| e.into_inner())
}

impl Drop for Place {
    /// Its server process has ended, or its time is up. The extra, if it
    /// has it, goes back with it.
    fn drop(&mut self) {
        self.places.lock().taken.remove(&self.id);
        self.places.freed.notify_one();
    }
}

/// A slot's place: once the slot drops, the place counts only until the
/// connection's server process has ended.
pub(crate) struct SlotPlace(Option<Arc<Place>>);

impl SlotPlace {
    pub(crate) fn new(place: Arc<Place>) -> SlotPlace {
        SlotPlace(Some(place))
    }

    /// The connection closes now, before its slot drops.
    pub(crate) fn ending(&self) {
        if let Some(place) = &self.0 {
            place.ending();
        }
    }

    /// Takes it out, for the connection that opens in the slot next.
    pub(crate) fn take(&mut self) -> Option<Arc<Place>> {
        self.0.take()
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

    /// A connection in the pool: its slot's hold on its place, and its
    /// socket task's.
    async fn open(places: &Arc<Places>) -> (SlotPlace, Arc<Place>) {
        let place = places.take(after(W)).await.expect("a place");
        (SlotPlace::new(Arc::clone(&place)), place)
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
        let mut third = std::pin::pin!(places.take(after(W)));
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
        let mut fourth = std::pin::pin!(places.take(after(W)));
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
        let opened = places.take(after(W)).await;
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
        let r = places.take(deadline).await;
        assert!(matches!(r, Err(Error::PoolBusy)));
        assert_eq!(start.elapsed().as_millis(), 1000);
        // One whose time is already up waits for nothing.
        let r = places.take(Instant::now()).await;
        assert!(matches!(r, Err(Error::PoolBusy)));
        assert_eq!(start.elapsed().as_millis(), 1000);
        drop(task);
        assert!(places.take(Instant::now()).await.is_ok(), "a free place");
    }

    // covers: R-0981, R-0643
    #[tokio::test(start_paused = true)]
    async fn waiting_calls_take_places_in_order_and_a_dropped_one_takes_none() {
        let places = Places::new(1, W);
        let (slot, task) = open(&places).await;
        let mut first = Box::pin(places.take(after(W)));
        let mut second = Box::pin(places.take(after(W)));
        let mut third = Box::pin(places.take(after(W)));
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
        let mut first = std::pin::pin!(places.take(after(W)));
        let mut second = std::pin::pin!(places.take(after(W)));
        assert!(waits(first.as_mut()).await);
        assert!(waits(second.as_mut()).await);
        let start = Instant::now();
        places.close();
        assert!(matches!(first.await, Err(Error::PoolClosed)));
        assert!(matches!(second.await, Err(Error::PoolClosed)));
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    // covers: R-0981, R-0650
    #[tokio::test(start_paused = true)]
    async fn the_replaced_connection_keeps_the_extra_until_its_process_has_ended() {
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
            places.take(Instant::now()).await,
            Err(Error::PoolBusy)
        ));
        drop(old_task);
        assert_eq!(how(), Replacement::Extra, "given back as it ended");
        // A replacement whose call is dropped once its connection has logged
        // in keeps the extra until that connection's process has ended.
        let dropped = places.beside(ExtraHeld::unbudgeted(&machine));
        let dropped_task = Arc::clone(&dropped);
        drop(dropped);
        assert_eq!(how(), Replacement::InSlot);
        drop(dropped_task);
        assert_eq!(how(), Replacement::Extra);
        machine.extra_ended(|| ());
        drop((new, new_task));
        assert!(places.take(Instant::now()).await.is_ok());
    }
}
