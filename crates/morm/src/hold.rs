//! `db.hold()`: one pool connection kept for session state, closed when it's
//! released or dropped, never reused (R-0689 to R-0700).

use std::fmt;
use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use deadpool::managed::{self, Object};
use morm_core::config::Pooler;
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_postgres::error::{DbError, Severity, SqlState};

use crate::conn::{Conn, Db, Query, RowSink, Tx};
use crate::connect::{
    Event, KEEPALIVE_IDLE, KEEPALIVE_INTERVAL, KEEPALIVE_RETRIES, TCP_USER_TIMEOUT, Watch,
};
use crate::param::Params;
use crate::pool::{Manager, Share, Shared, Slot, cancel_and_close, take};
use crate::{Error, Result};

/// What `.on_connect(..)` keeps: a function that sets a held connection's
/// session state up, run on every connection the hold opens.
type OnConnect = Arc<dyn for<'h> Fn(&'h Held) -> Setup<'h> + Send + Sync + 'static>;

/// The future an `on_connect` function returns, boxed, since it runs only
/// when a hold opens a connection, never on a query.
type Setup<'h> = Pin<Box<dyn Future<Output = Result<()>> + Send + 'h>>;

/// How long a lost connection's socket task gets to finish, so the error that
/// closed it is kept before `ConnectionLost` reads it. A connection the server
/// ended has already closed its socket, so this is never waited out in
/// practice.
const LOST_WAIT: Duration = Duration::from_secs(1);

/// `db.hold_options()`: a held connection's options, before it's taken.
///
/// Not a future, and it has no `IntoFuture`: it ends in `.hold()`, returning
/// `impl Future<Output = Result<Held>> + Send`, so nothing is boxed (owner
/// decision, "Step 03's questions 10 to 12").
pub struct HoldOptions<'d> {
    pub(crate) db: &'d Db,
    pub(crate) on_connect: Option<OnConnect>,
}

impl HoldOptions<'_> {
    /// Runs `setup` on every connection the hold opens, before it's used: the
    /// first, and each one opened after a lost connection, so the session
    /// state a held connection needs is put back after a reconnect (R-0699).
    /// `held.listen(..)`'s channels are subscribed again by themselves, after
    /// `setup` has run.
    ///
    /// `setup` gets the new connection and returns a boxed future, which runs
    /// only when a connection opens, never on a query:
    ///
    /// ```text
    /// let held = db
    ///     .hold_options()
    ///     .on_connect(|held| Box::pin(async move { held.sql(sql!("SET work_mem = '64MB'")).run().await }))
    ///     .hold()
    ///     .await?;
    /// ```
    ///
    /// An error from `setup` is returned from `.hold()`, or from the use that
    /// reconnected, and that connection is closed.
    pub fn on_connect<F>(mut self, setup: F) -> Self
    where
        F: for<'h> Fn(&'h Held) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'h>>
            + Send
            + Sync
            + 'static,
    {
        self.on_connect = Some(Arc::new(setup));
        self
    }

    /// Takes the held connection with these options:
    /// `db.hold_options().on_connect(..).hold().await?`.
    ///
    /// `#[track_caller]`, as [`Db::hold`] is, so the hold records the file
    /// and line that called `.hold()` (R-0700; owner decision, "Step 03's
    /// question 14").
    #[track_caller]
    pub fn hold(self) -> impl Future<Output = Result<Held>> + Send {
        let created_at = Location::caller();
        Held::take(self.db, self.on_connect, created_at)
    }
}

impl fmt::Debug for HoldOptions<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HoldOptions")
            .field("on_connect", &self.on_connect.is_some())
            .finish_non_exhaustive()
    }
}

/// `db.hold()`: one pool connection kept, with its session state, until it's
/// released, and closed then, never reused. Queries run on it as on `db`.
///
/// Release it with `db.release(held).await` or `held.release().await`; both
/// take it by value, so it can't be used after. If it's dropped instead, on an
/// early return, a `?` error, a panic or a cancelled task, the drop closes it
/// just the same (R-0693, R-0694).
#[must_use = "a held connection is closed as soon as it's dropped; keep it in a variable \
              and release it with db.release(held) when its session state is no longer needed"]
pub struct Held {
    inner: Mutex<Inner>,
    /// The pool's core, for a new connection after one is lost.
    core: managed::Pool<Manager>,
    shared: Arc<Shared>,
    /// The pool's budget share, kept until this connection has closed.
    share: Option<Arc<Share>>,
    /// This hold in the pool's list; `None` for the connection an
    /// `on_connect` function sets up, which isn't a hold of its own yet and
    /// never opens another.
    id: Option<u64>,
    on_connect: Option<OnConnect>,
    /// The `hold_warn_after` warning, stopped when the hold ends.
    warning: Option<tokio::task::AbortHandle>,
    /// The notifications its connections receive (R-1303).
    notes: Arc<Notes>,
    /// Lost connections not yet reported. A plain lock, never held across
    /// an await, so a loss is recorded in the same poll that finds it.
    losses: std::sync::Mutex<Losses>,
}

struct Inner {
    /// The connection, or `None` before it opens and after it's lost. Only a
    /// connection fully set up is stored here (R-0699).
    object: Option<Object<Manager>>,
    /// A statement was started and not finished, as when its future was
    /// dropped: the connection is busy on the server.
    in_flight: bool,
    /// The channels `listen` subscribed to, subscribed again on a new
    /// connection (R-0699).
    channels: Vec<String>,
}

/// Where a hold's connections send what they receive (R-1303).
struct Notes {
    /// Each connection the hold takes gets a copy.
    tx: UnboundedSender<Event>,
    rx: Mutex<UnboundedReceiver<Event>>,
}

/// A hold's lost connections, recorded as soon as a loss is found and
/// cleared only by returning `ConnectionLost`, so a use cut off between the
/// two never loses the report (R-0697, R-1303). Two marks, each cleared
/// only by its own kind of use: the listener's `ConnectionLost` never stands
/// in for another task's, whose session state went with the session.
#[derive(Default)]
struct Losses {
    /// Not yet returned by a statement use: any use but `notification()`
    /// and `listen()`, which reconnects for the listener.
    uses: Option<Lost>,
    /// Not yet returned by `notification()`, which learns of every loss
    /// while the hold listens, even one another use has reported.
    listener: Option<Lost>,
    /// Connections whose loss is recorded already, so the [`Event::Closed`]
    /// each sends later isn't recorded again.
    recorded: Vec<u64>,
}

/// One lost connection.
#[derive(Clone)]
struct Lost {
    /// Its [`Watch::id`].
    id: u64,
    /// A recovery conflict ended it, by the statement's error or the socket
    /// task's [`Event::Closed`].
    conflict: bool,
    /// Its socket task's, read when the loss is returned, for the error
    /// that closed it.
    watch: Option<Arc<Watch>>,
}

impl Lost {
    fn error(&self) -> Error {
        Error::ConnectionLost {
            recovery_conflict: self.conflict
                || self
                    .watch
                    .as_ref()
                    .is_some_and(|w| ended_by_conflict(None, w)),
        }
    }
}

/// A notification a held connection received on a channel it listens on,
/// from [`Held::notification`] (R-1303).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// The channel it was sent on.
    pub channel: String,
    /// Its payload; empty when none was sent.
    pub payload: String,
    /// The backend pid of the session that sent it.
    pub process_id: i32,
}

impl Held {
    /// `db.hold()` and `.hold()`: counts the hold, refused past `max_holds`,
    /// then takes its connection and sets it up.
    async fn take(
        db: &Db,
        on_connect: Option<OnConnect>,
        created_at: &'static Location<'static>,
    ) -> Result<Held> {
        let pool = &db.pool;
        let opened = pool.opened();
        // R-0673: behind PgBouncer in transaction mode, a session can't be
        // kept, so nothing holding one can work.
        if opened.connection.pooler == Pooler::Transaction {
            return Err(Error::PoolerMode {
                feature: "db.hold()",
            });
        }
        let shared = Arc::clone(pool.shared());
        let id = shared.start_hold(created_at)?;
        let warning = warn_after(
            Arc::downgrade(&shared),
            id,
            opened.pool.hold_warn_after,
            created_at,
        );
        let (tx, rx) = unbounded_channel();
        // Built before its connection, so a failure from here on drops it,
        // which stops counting the hold.
        let held = Held {
            inner: Mutex::new(Inner {
                object: None,
                in_flight: false,
                channels: Vec::new(),
            }),
            core: pool.core().clone(),
            shared,
            share: pool.budget_share(),
            id: Some(id),
            on_connect,
            warning,
            notes: Arc::new(Notes {
                tx,
                rx: Mutex::new(rx),
            }),
            losses: std::sync::Mutex::default(),
        };
        {
            let mut inner = held.inner.lock().await;
            held.open(&mut inner).await?;
        }
        Ok(held)
    }

    /// Takes a connection from the pool, sets it up, and only then stores it
    /// in `inner`: the server's TCP keepalives and user timeout, the
    /// `on_connect` function, then the channels this hold listens on. Until
    /// it's stored, a [`Taken`] owns it, so if this future is dropped or a
    /// step fails, the connection is closed, never put back in the pool
    /// (R-0698), and the hold is left with none, so its next use tries again
    /// (R-0699).
    async fn open(&self, inner: &mut Inner) -> Result<()> {
        let object = take(&self.core, &self.shared).await?;
        let watch = Arc::clone(&object.watch);
        // Before anything is sent, so no notification is missed; a pooled
        // connection has never had one.
        let _ = watch.notify.set(self.notes.tx.clone());
        let mut taken = Taken {
            object: Some(object),
            in_flight: false,
            core: self.core.clone(),
            share: self.share.clone(),
        };
        // R-0696: the server ends a dead client's session within about a
        // minute, releasing its locks, as the client side notices a dead
        // server: keepalives while nothing is outstanding, the user timeout
        // while something is, such as a notification. Postgres ignores them
        // over a Unix socket.
        if taken.slot().tcp {
            taken
                .simple(&format!(
                    "SET tcp_keepalives_idle = {}; SET tcp_keepalives_interval = {}; \
                     SET tcp_keepalives_count = {KEEPALIVE_RETRIES}; SET tcp_user_timeout = {}",
                    KEEPALIVE_IDLE.as_secs(),
                    KEEPALIVE_INTERVAL.as_secs(),
                    TCP_USER_TIMEOUT.as_millis(),
                ))
                .await
                .map_err(|e| setup_error(e, &watch))?;
        }
        let mut channels = inner.channels.clone();
        if let Some(on_connect) = &self.on_connect {
            // The function runs on a hold of its own, whose drop closes the
            // connection, and which never opens another: a connection lost
            // during it is ConnectionLost, never one set up without it.
            let mut setup = Held {
                inner: Mutex::new(Inner {
                    object: taken.object.take(),
                    in_flight: false,
                    channels: Vec::new(),
                }),
                core: self.core.clone(),
                shared: Arc::clone(&self.shared),
                share: self.share.clone(),
                id: None,
                on_connect: None,
                warning: None,
                notes: Arc::clone(&self.notes),
                losses: std::sync::Mutex::default(),
            };
            on_connect(&setup).await?;
            let done = setup.inner.get_mut();
            taken.object = done.object.take();
            taken.in_flight = done.in_flight;
            if taken.object.is_none() {
                return Err(Error::ConnectionLost {
                    recovery_conflict: ended_by_conflict(None, &watch),
                });
            }
            for channel in done.channels.drain(..) {
                if !channels.contains(&channel) {
                    channels.push(channel);
                }
            }
        }
        for channel in &channels {
            taken
                .simple(&format!("LISTEN {}", quote_ident(channel)))
                .await
                .map_err(|e| setup_error(e, &watch))?;
        }
        // Closed already: lost before it was used.
        if !watch.adopt() {
            return Err(Error::ConnectionLost {
                recovery_conflict: ended_by_conflict(None, &watch),
            });
        }
        inner.channels = channels;
        // A statement on_connect cut off may still be running (R-0698).
        inner.in_flight = taken.in_flight;
        inner.object = taken.object.take();
        Ok(())
    }

    /// Subscribes this connection to `channel`, with `LISTEN`, and keeps the
    /// name, so a connection opened after a lost one subscribes again by
    /// itself (R-0689, R-0699).
    ///
    /// It's also how a listener reconnects after `notification()` returned
    /// `ConnectionLost`: it never reports or clears a loss the hold's other
    /// uses haven't been told of, since `LISTEN`'s only session state is
    /// the channel list, subscribed again here. It returns `ConnectionLost`
    /// only for a loss it finds itself, and the other uses and the listener
    /// are still told of that one (R-0697, R-1303).
    pub async fn listen(&self, channel: &str) -> Result<()> {
        let statement = format!("LISTEN {}", quote_ident(channel));
        let mut inner = self.ready(By::Listen).await?;
        inner.in_flight = true;
        let client = inner.object.as_ref().expect("ready").client();
        let result = client.simple_query(&statement).await;
        inner.in_flight = false;
        match result {
            Ok(_) => {
                if !inner.channels.iter().any(|c| c == channel) {
                    inner.channels.push(channel.to_owned());
                }
                Ok(())
            }
            Err(e) => Err(self.failed(&mut inner, e, By::Listen).await),
        }
    }

    /// Waits for the next notification on a channel this hold listens on
    /// (R-1303). Each one is kept until it's read, so read them as they
    /// come; a hold that listens but never reads keeps every one until it
    /// reads or is released.
    ///
    /// When the connection is lost, it returns `ConnectionLost` once, since
    /// notifications sent meanwhile are lost; also if another use has
    /// reported the loss and opened a new connection, and also if a call is
    /// cut off, as by a `select!` or a timeout, while it finds the loss: a
    /// listener always learns it may have missed some. The hold's other
    /// uses are told separately: the next one also returns `ConnectionLost`
    /// once, so a task that relied on the lost session's state (an advisory
    /// lock, a temp table, a `SET`) learns it's gone (R-0697). Neither this
    /// nor `listen()` takes that report from them.
    ///
    /// Then, to miss nothing: first make the hold reconnect with
    /// `held.listen(channel)` again (every channel is subscribed again; it
    /// returns `ConnectionLost` only if the new connection is lost too, so
    /// call it again until it succeeds). Then reload what the listener
    /// serves, then call this again. What arrives meanwhile is kept, and
    /// may repeat what the reload read (R-0699).
    pub async fn notification(&self) -> Result<Notification> {
        loop {
            {
                let mut inner = self.inner.lock().await;
                if let Some(e) = self.report(&mut inner, By::Listener) {
                    return Err(e);
                }
                self.reopen(&mut inner).await?;
                if inner.object.as_ref().expect("open").client().is_closed() {
                    return Err(self.lost(&mut inner, None, By::Listener).await);
                }
            }
            let event = self.notes.rx.lock().await.recv().await;
            match event.expect("the hold keeps a sender") {
                Event::Notification(n) => return Ok(n),
                Event::Closed {
                    id,
                    recovery_conflict,
                } => {
                    // Recorded before any await; the loop's start returns
                    // it, or the next use does if this call is cut off.
                    let mut losses = self.losses();
                    if let Some(i) = losses.recorded.iter().position(|r| *r == id) {
                        losses.recorded.swap_remove(i);
                    } else {
                        losses.record(
                            &Lost {
                                id,
                                conflict: recovery_conflict,
                                watch: None,
                            },
                            true,
                        );
                    }
                }
            }
        }
    }

    /// Releases it: closes the connection, never reusing it, and frees its
    /// slot at once (R-0692, R-0698). The same as `db.release(held).await`.
    /// It takes `self`, so using `held` after is a compile error (R-0690).
    pub async fn release(mut self) {
        let inner = self.inner.get_mut();
        let in_flight = inner.in_flight;
        let Some(object) = inner.object.take() else {
            return;
        };
        if let Some(slot) = close(&self.core, &self.share, object, in_flight) {
            let mut slot = slot;
            // Dropping the client sends Terminate; the socket task ends once
            // it's out, so the session is gone when this returns, or about to
            // be.
            drop(slot.client.take());
            let _ = tokio::time::timeout(LOST_WAIT, &mut slot.task).await;
        }
    }

    /// Opens a connection when this hold has none: after a lost one, a new
    /// connection from the pool, set up as the first was (R-0699). The
    /// connection an `on_connect` function runs on never opens another.
    async fn reopen(&self, inner: &mut Inner) -> Result<()> {
        if inner.object.is_none() {
            if self.id.is_none() {
                return Err(Error::ConnectionLost {
                    recovery_conflict: false,
                });
            }
            self.open(inner).await?;
        }
        Ok(())
    }

    /// The connection, opened first when this hold has none. Reconnecting
    /// holds the lock, so other uses wait for it to finish. A connection
    /// found closed is lost: `ConnectionLost`, and its slot is freed
    /// (R-0697).
    async fn ready(&self, by: By) -> Result<tokio::sync::MutexGuard<'_, Inner>> {
        let mut inner = self.inner.lock().await;
        if let Some(e) = self.report(&mut inner, by) {
            return Err(e);
        }
        self.reopen(&mut inner).await?;
        if inner.object.as_ref().expect("open").client().is_closed() {
            return Err(self.lost(&mut inner, None, by).await);
        }
        Ok(inner)
    }

    /// The error for a failed statement: `ConnectionLost` when the session is
    /// gone, freeing its slot, or `TransactionTimeout` when
    /// `transaction_timeout` ended it; morm's own error when an encoder or a decoder
    /// returned one, such as `Error::Validation` for writing an enum's
    /// `unknown` variant (R-0979, R-1056); otherwise the server's error.
    async fn failed(&self, inner: &mut Inner, e: tokio_postgres::Error, by: By) -> Error {
        if ends_session(&e) {
            self.lost(inner, Some(&e), by).await
        } else {
            crate::__private::pg_error(e)
        }
    }

    /// The connection is gone: its slot is freed, and the next use opens a
    /// new one. `ConnectionLost` names a recovery conflict when one ended it,
    /// read from the statement's error or from the error the socket task kept
    /// (R-0697, SG). The loss is recorded before the wait for the socket
    /// task, so if this future is dropped there, the next use returns it.
    /// What it returns is the mark of the use `by` names, or for `listen()`
    /// this loss, leaving both marks.
    async fn lost(&self, inner: &mut Inner, e: Option<&tokio_postgres::Error>, by: By) -> Error {
        let object = inner.object.take().expect("lost only once");
        inner.in_flight = false;
        let mut slot = Object::take(object);
        let lost = Lost {
            id: slot.watch.id,
            conflict: e
                .and_then(tokio_postgres::Error::as_db_error)
                .is_some_and(is_recovery_conflict),
            watch: Some(Arc::clone(&slot.watch)),
        };
        {
            let mut losses = self.losses();
            losses.recorded.push(lost.id);
            losses.record(&lost, !inner.channels.is_empty());
        }
        drop(slot.client.take());
        let _ = tokio::time::timeout(LOST_WAIT, &mut slot.task).await;
        // Only a use holding the hold's lock, as this one does, clears it.
        let reported = self.report(inner, by).unwrap_or_else(|| lost.error());
        // A session transaction_timeout ended returns TransactionTimeout, as
        // on the pool, with its slot freed all the same (R-0697, Q7); the
        // listener is still told of the loss.
        if e.is_some_and(ended_by_timeout) && matches!(by, By::Statement) {
            return Error::TransactionTimeout;
        }
        reported
    }

    /// A loss not yet returned, cleared here, in the poll that returns it:
    /// for `notification()`, one the listener hasn't had; for a statement,
    /// one no statement use has had; for `listen()`, none. Each clears only
    /// its own mark, so the listener and the other uses are each told of a
    /// loss once, a listener told of an older loss never clears the mark of
    /// a newer one, and the listener's reconnecting `listen()` never takes
    /// another task's report (R-0697, R-1303). A connection still stored
    /// whose loss is recorded is taken out, freeing its slot, so the use
    /// opens a new one.
    fn report(&self, inner: &mut Inner, by: By) -> Option<Error> {
        let (lost, known) = {
            let mut losses = self.losses();
            let lost = match by {
                By::Listener => losses.listener.take(),
                By::Statement => losses.uses.take(),
                By::Listen => None,
            };
            let known = inner.object.as_ref().is_some_and(|o| {
                let id = o.watch.id;
                [&lost, &losses.uses, &losses.listener]
                    .into_iter()
                    .flatten()
                    .any(|l| l.id == id)
            });
            (lost, known)
        };
        if known {
            let mut slot = Object::take(inner.object.take().expect("checked"));
            inner.in_flight = false;
            drop(slot.client.take());
        }
        lost.map(|l| l.error())
    }

    fn losses(&self) -> std::sync::MutexGuard<'_, Losses> {
        self.losses.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Which kind of use is asking, for the loss mark it reports and clears.
#[derive(Clone, Copy)]
enum By {
    /// `notification()`: the listener's mark.
    Listener,
    /// `listen()`: neither; it reconnects for the listener and never takes
    /// another task's report (R-1303).
    Listen,
    /// Any statement: the other uses' mark.
    Statement,
}

impl Losses {
    /// Records a loss for the next use, and for the listener when it
    /// listens; one already waiting covers it.
    fn record(&mut self, lost: &Lost, listener: bool) {
        if self.uses.is_none() {
            self.uses = Some(lost.clone());
        }
        if listener && self.listener.is_none() {
            self.listener = Some(lost.clone());
        }
    }
}

/// A connection taken for a hold and not yet stored in it. Dropped first,
/// as when the future setting it up is dropped or a step fails, it closes
/// the connection, never putting it back in the pool, since the hold's
/// setup may have changed its session (R-0698).
struct Taken {
    object: Option<Object<Manager>>,
    /// A statement was sent and not answered.
    in_flight: bool,
    core: managed::Pool<Manager>,
    share: Option<Arc<Share>>,
}

impl Taken {
    fn slot(&self) -> &Slot {
        self.object.as_ref().expect("taken")
    }

    /// Runs `sql` with the simple protocol.
    async fn simple(&mut self, sql: &str) -> std::result::Result<(), tokio_postgres::Error> {
        self.in_flight = true;
        let result = self.slot().client().simple_query(sql).await;
        self.in_flight = false;
        result.map(drop)
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        if let Some(object) = self.object.take() {
            drop(close(&self.core, &self.share, object, self.in_flight));
        }
    }
}

/// Takes a connection out of the pool for good: at once, freeing its slot,
/// or, with a statement still running on it, once a cancel request has
/// stopped it and it has closed (R-0629). `Some` when it's out at once, for
/// the caller to finish closing; dropping it closes the connection.
fn close(
    core: &managed::Pool<Manager>,
    share: &Option<Arc<Share>>,
    object: Object<Manager>,
    in_flight: bool,
) -> Option<Slot> {
    if in_flight
        && !object.client().is_closed()
        && let Ok(runtime) = tokio::runtime::Handle::try_current()
    {
        runtime.spawn(cancel_and_close(core.clone(), share.clone(), object));
        return None;
    }
    Some(Object::take(object))
}

/// Whether a statement's error means the session is gone: the connection
/// closed, or the server sent `FATAL` or `PANIC`.
fn ends_session(e: &tokio_postgres::Error) -> bool {
    e.is_closed() || e.as_db_error().is_some_and(is_fatal)
}

/// The error for a statement that failed while a hold set a connection up:
/// `ConnectionLost` when the session is gone, otherwise mapped as
/// [`Held`]'s statements' errors are, morm's own or the server's.
fn setup_error(e: tokio_postgres::Error, watch: &Watch) -> Error {
    if ends_session(&e) {
        Error::ConnectionLost {
            recovery_conflict: ended_by_conflict(Some(&e), watch),
        }
    } else {
        crate::__private::pg_error(e)
    }
}

/// Whether a recovery conflict ended the connection, by the statement's
/// error or the one its socket task kept.
fn ended_by_conflict(e: Option<&tokio_postgres::Error>, watch: &Watch) -> bool {
    e.and_then(tokio_postgres::Error::as_db_error)
        .is_some_and(is_recovery_conflict)
        || watch
            .closed_by
            .get()
            .and_then(tokio_postgres::Error::as_db_error)
            .is_some_and(is_recovery_conflict)
}

impl Drop for Held {
    /// Drop is the safety net: forgetting to release, an early return, a `?`
    /// error, a panic or a cancelled task all close the connection here
    /// (R-0693, R-0694).
    fn drop(&mut self) {
        if let Some(warning) = &self.warning {
            warning.abort();
        }
        if let Some(id) = self.id {
            self.shared.end_hold(id);
        }
        let inner = self.inner.get_mut();
        let in_flight = inner.in_flight;
        if let Some(object) = inner.object.take() {
            // Dropping the slot drops the client, which closes the connection.
            drop(close(&self.core, &self.share, object, in_flight));
        }
    }
}

impl Conn for Held {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    /// Runs one statement on the held connection, through its statement
    /// caches as on `db`. A stale session on it is row A4's: `SchemaChanged`
    /// on an old connection, which is replaced when it's released, as every
    /// held connection is closed then (R-0981).
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        let mut inner = self.ready(By::Statement).await?;
        let mut hand = HeldHand {
            held: self,
            inner: &mut inner,
        };
        crate::exec::run(&mut hand, query, sink).await
    }
}

/// A held connection as the statement runner sees it.
struct HeldHand<'h, 'i> {
    held: &'h Held,
    inner: &'i mut Inner,
}

impl crate::exec::Hand for HeldHand<'_, '_> {
    fn slot(&mut self) -> &mut Slot {
        self.inner.object.as_mut().expect("ready")
    }

    fn object(&mut self) -> &mut Object<Manager> {
        self.inner.object.as_mut().expect("ready")
    }

    fn core(&self) -> &managed::Pool<Manager> {
        &self.held.core
    }

    fn held(&self) -> bool {
        true
    }

    fn take_extra(&self) -> bool {
        false
    }

    fn give_extra(&self) {}

    fn in_flight(&mut self, on: bool) {
        self.inner.in_flight = on;
    }

    fn finished(&mut self, _: Option<&tokio_postgres::Error>) {}

    async fn checkout_again(&mut self) -> Result<()> {
        // Behind PgBouncer there's no db.hold(): row C2 never reaches here.
        Err(Error::PoolerMode {
            feature: "db.hold()",
        })
    }

    async fn error(&mut self, e: tokio_postgres::Error) -> Error {
        self.held.failed(self.inner, e, By::Statement).await
    }
}

/// Whether the server ended the session: an error sent as `FATAL` or
/// `PANIC`, by its untranslated severity.
fn is_fatal(db: &DbError) -> bool {
    matches!(
        db.parsed_severity(),
        Some(Severity::Fatal | Severity::Panic)
    )
}

/// Whether `transaction_timeout` ended the session: `FATAL` with SQLSTATE
/// `25P04`, Postgres 17 and later.
fn ended_by_timeout(e: &tokio_postgres::Error) -> bool {
    e.as_db_error()
        .is_some_and(|db| is_fatal(db) && db.code().code() == "25P04")
}

/// Whether a hot standby's replay ended the session over a recovery
/// conflict: `FATAL` with SQLSTATE `40001` (proof 17, SG).
pub(crate) fn is_recovery_conflict(db: &DbError) -> bool {
    is_fatal(db) && *db.code() == SqlState::T_R_SERIALIZATION_FAILURE
}

/// `name` as a quoted SQL identifier.
fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Starts the `hold_warn_after` warning: one warning when a hold is still
/// held after that long. It only warns, because long-running holds are
/// allowed (R-0700).
fn warn_after(
    shared: std::sync::Weak<Shared>,
    id: u64,
    after: Duration,
    created_at: &'static Location<'static>,
) -> Option<tokio::task::AbortHandle> {
    let runtime = tokio::runtime::Handle::try_current().ok()?;
    Some(
        runtime
            .spawn(async move {
                tokio::time::sleep(after).await;
                if shared.upgrade().is_some_and(|s| s.holding(id)) {
                    morm_core::warn::warn(format_args!(
                        "the db.hold() connection taken at {created_at} has been held for over \
                         {after:?} (hold_warn_after); that's allowed, but a hold nobody \
                         releases keeps a connection out of the pool: release it with \
                         db.release(held) when its session state is no longer needed"
                    ));
                }
            })
            .abort_handle(),
    )
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Held").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_is_quoted_as_an_identifier() {
        assert_eq!(quote_ident("orders"), "\"orders\"");
        assert_eq!(quote_ident("a\"b; DROP"), "\"a\"\"b; DROP\"");
    }
}
