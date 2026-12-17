//! `db.hold()`: one pool connection kept for session state, closed when it's
//! released or dropped, never reused (R-0689 to R-0700).

use std::fmt;
use std::future::Future;
use std::panic::Location;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::time::Duration;

use deadpool::managed::{self, Object};
use futures_core::Stream;
use morm_core::config::Pooler;
use tokio::sync::Mutex;
use tokio_postgres::Client;
use tokio_postgres::error::{DbError, Severity, SqlState};

use crate::conn::{Conn, Db, Query, RowSink, Tx};
use crate::connect::{KEEPALIVE_IDLE, KEEPALIVE_INTERVAL, KEEPALIVE_RETRIES};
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
    /// ```ignore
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
    /// `on_connect` function sets up, which isn't a hold of its own yet.
    id: Option<u64>,
    on_connect: Option<OnConnect>,
    /// The `hold_warn_after` warning, stopped when the hold ends.
    warning: Option<tokio::task::AbortHandle>,
}

struct Inner {
    /// The connection, or `None` before it opens and after it's lost.
    object: Option<Object<Manager>>,
    /// A statement was started and not finished, as when its future was
    /// dropped: the connection is busy on the server.
    in_flight: bool,
    /// The channels `listen` subscribed to, subscribed again on a new
    /// connection (R-0699).
    channels: Vec<String>,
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
        };
        let object = held.open().await?;
        held.inner.lock().await.object = Some(object);
        Ok(held)
    }

    /// Takes a connection from the pool and sets it up: the server's TCP
    /// keepalives, the `on_connect` function, then the channels this hold
    /// listens on.
    async fn open(&self) -> Result<Object<Manager>> {
        let object = take(&self.core, &self.shared).await?;
        let client = object.client();
        // R-0696: the server ends a dead client's session within about a
        // minute, releasing its locks, as the client side notices a dead
        // server. Postgres ignores them over a Unix socket.
        if object.tcp {
            client
                .simple_query(&format!(
                    "SET tcp_keepalives_idle = {}; SET tcp_keepalives_interval = {}; \
                     SET tcp_keepalives_count = {KEEPALIVE_RETRIES}",
                    KEEPALIVE_IDLE.as_secs(),
                    KEEPALIVE_INTERVAL.as_secs(),
                ))
                .await
                .map_err(|e| Error::Postgres(Box::new(e)))?;
        }
        let Some(on_connect) = &self.on_connect else {
            return Ok(object);
        };
        // The function runs on a connection of its own, not yet this hold's,
        // so its queries don't wait for the lock a reconnect holds.
        let setup = Held {
            inner: Mutex::new(Inner {
                object: Some(object),
                in_flight: false,
                channels: Vec::new(),
            }),
            core: self.core.clone(),
            shared: Arc::clone(&self.shared),
            share: self.share.clone(),
            id: None,
            on_connect: None,
            warning: None,
        };
        on_connect(&setup).await?;
        let mut inner = setup.inner.lock().await;
        let object = inner.object.take().ok_or(Error::ConnectionLost {
            recovery_conflict: false,
        })?;
        let channels = std::mem::take(&mut inner.channels);
        drop(inner);
        let mut own = self.inner.lock().await;
        for channel in channels {
            if !own.channels.contains(&channel) {
                own.channels.push(channel);
            }
        }
        Ok(object)
    }

    /// Subscribes this connection to `channel`, with `LISTEN`, and keeps the
    /// name, so a connection opened after a lost one subscribes again by
    /// itself (R-0689, R-0699).
    pub async fn listen(&self, channel: &str) -> Result<()> {
        let statement = format!("LISTEN {}", quote_ident(channel));
        let mut inner = self.ready().await?;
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
            Err(e) => Err(self.failed(&mut inner, e).await),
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
        if let Some(slot) = self.close(object, in_flight) {
            let mut slot = slot;
            // Dropping the client sends Terminate; the socket task ends once
            // it's out, so the session is gone when this returns, or about to
            // be.
            drop(slot.client.take());
            let _ = tokio::time::timeout(LOST_WAIT, &mut slot.task).await;
        }
    }

    /// The connection, opened first when this hold has none: after a lost
    /// one, a new connection from the pool, set up as the first was (R-0699).
    /// A connection found closed is lost: `ConnectionLost`, and its slot is
    /// freed (R-0697).
    async fn ready(&self) -> Result<tokio::sync::MutexGuard<'_, Inner>> {
        let mut inner = self.inner.lock().await;
        if inner.object.is_none() {
            // Not under the lock: on_connect's queries take it.
            drop(inner);
            let object = self.open().await?;
            inner = self.inner.lock().await;
            if let Some(old) = inner.object.replace(object) {
                // Another use reconnected meanwhile: keep the first.
                let new = inner.object.replace(old).expect("just put");
                drop(Object::take(new));
            } else {
                // The channels this hold listens on, on the new session.
                let channels = inner.channels.clone();
                for channel in channels {
                    let client = inner.object.as_ref().expect("just put").client();
                    let statement = format!("LISTEN {}", quote_ident(&channel));
                    if let Err(e) = client.simple_query(&statement).await {
                        return Err(self.failed(&mut inner, e).await);
                    }
                }
            }
        }
        if inner.object.as_ref().expect("open").client().is_closed() {
            return Err(self.lost(&mut inner, None).await);
        }
        Ok(inner)
    }

    /// The error for a failed statement: `ConnectionLost` when the session is
    /// gone, freeing its slot; otherwise the server's error.
    async fn failed(&self, inner: &mut Inner, e: tokio_postgres::Error) -> Error {
        if e.is_closed() || e.as_db_error().is_some_and(is_fatal) {
            self.lost(inner, Some(&e)).await
        } else {
            Error::Postgres(Box::new(e))
        }
    }

    /// The connection is gone: its slot is freed, and the next use opens a
    /// new one. `ConnectionLost` names a recovery conflict when one ended it,
    /// read from the statement's error or from the error the socket task kept
    /// (R-0697, SG).
    async fn lost(&self, inner: &mut Inner, e: Option<&tokio_postgres::Error>) -> Error {
        let object = inner.object.take().expect("lost only once");
        inner.in_flight = false;
        let mut slot = Object::take(object);
        drop(slot.client.take());
        let _ = tokio::time::timeout(LOST_WAIT, &mut slot.task).await;
        let recovery_conflict = e
            .and_then(tokio_postgres::Error::as_db_error)
            .is_some_and(is_recovery_conflict)
            || slot
                .closed_by
                .get()
                .and_then(tokio_postgres::Error::as_db_error)
                .is_some_and(is_recovery_conflict);
        Error::ConnectionLost { recovery_conflict }
    }

    /// Takes a connection out of the pool for good: at once, freeing its
    /// slot, or, with a statement still running on it, once a cancel request
    /// has stopped it and it has closed (R-0629). `Some` when it's out at
    /// once, for the caller to finish closing.
    fn close(&self, object: Object<Manager>, in_flight: bool) -> Option<Slot> {
        if in_flight
            && !object.client().is_closed()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(cancel_and_close(
                self.core.clone(),
                self.share.clone(),
                object,
            ));
            return None;
        }
        Some(Object::take(object))
    }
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
            drop(self.close(object, in_flight));
        }
    }
}

impl Conn for Held {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    /// Runs one statement on the held connection, sent unnamed with
    /// `query_typed`; step 14 adds the statement caches.
    async fn run<P, S>(&self, query: Query<'_, P>, mut sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        let mut inner = self.ready().await?;
        inner.in_flight = true;
        let client: &Client = inner.object.as_ref().expect("ready").client();
        let result = rows(client, &query, &mut sink).await;
        inner.in_flight = false;
        match result {
            Ok(rows) => sink.finish(rows),
            Err(Failure::Sink(e)) => Err(e),
            Err(Failure::Postgres(e)) => Err(self.failed(&mut inner, e).await),
        }
    }
}

/// Why a statement stopped.
enum Failure {
    Postgres(tokio_postgres::Error),
    Sink(Error),
}

/// Runs `query` and hands each row to `sink`: the rows it affected or
/// returned.
async fn rows<P, S>(client: &Client, query: &Query<'_, P>, sink: &mut S) -> Result<u64, Failure>
where
    P: Params + ?Sized,
    S: RowSink,
{
    let stream = client
        .query_typed_raw(query.text, query.params.bind())
        .await
        .map_err(Failure::Postgres)?;
    let mut stream = pin!(stream);
    let mut count = 0_u64;
    while let Some(row) = std::future::poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        sink.row(row.map_err(Failure::Postgres)?)
            .map_err(Failure::Sink)?;
        count += 1;
    }
    Ok(stream.rows_affected().unwrap_or(count))
}

/// Whether the server ended the session: an error sent as `FATAL` or
/// `PANIC`, by its untranslated severity.
fn is_fatal(db: &DbError) -> bool {
    matches!(
        db.parsed_severity(),
        Some(Severity::Fatal | Severity::Panic)
    )
}

/// Whether a hot standby's replay ended the session over a recovery
/// conflict: `FATAL` with SQLSTATE `40001` (proof 17, SG).
fn is_recovery_conflict(db: &DbError) -> bool {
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
