//! `Db`, `Tx` and `Conn`: where queries run (proof 4, DA, DF2, DH5).

use std::fmt;
use std::future::Future;
use std::time::Duration;

use tokio_postgres::Row;

use crate::Result;
use crate::param::{Param, Params};

/// Something queries run on: `db`, a held connection, or `tx`.
///
/// Every public query entry point is built on [`Conn::run`], the internal
/// query entry point, so generic code such as a hook's `db: &impl Conn` runs
/// on whichever it's given.
pub trait Conn: Send + Sync {
    /// The transaction this runs in, or `None` outside one.
    fn tx(&self) -> Option<&Tx>;

    /// The internal query entry point: runs one statement through the
    /// connection's statement caches and hands each row to `sink`. Not public
    /// API.
    #[doc(hidden)]
    fn run<P, S>(
        &self,
        query: Query<'_, P>,
        sink: S,
    ) -> impl Future<Output = Result<S::Output>> + Send
    where
        P: Params + ?Sized,
        S: RowSink;
}

/// One statement for [`Conn::run`]. Not public API.
#[doc(hidden)]
pub struct Query<'q, P: ?Sized> {
    /// The SQL text, each parameter written `($n::cast)`. Behind a pooler with
    /// the caches on, the text a cached statement is prepared with also carries
    /// the statement generation's marker, which `run` writes in.
    pub text: &'q str,
    /// The values.
    pub params: &'q P,
    /// Which cache keeps the prepared statement.
    pub cache: Cache,
    /// `true` keeps the loop detector from counting this statement (R-0785).
    pub uncounted: bool,
}

/// Which statement cache a statement is kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cache {
    /// `statement_cache`: SQL fixed at compile time.
    Statement,
    /// `shape_cache`: SQL built at run time, such as a client's choice of
    /// fields.
    Shape,
    /// None: sent unnamed with `query_typed`, for dynamic SQL and overflow.
    None,
}

/// Takes the rows [`Conn::run`] returns, one at a time, while the connection
/// is held. Not public API.
#[doc(hidden)]
pub trait RowSink: Send {
    /// What the statement produces.
    type Output: Send;
    /// Takes one row.
    fn row(&mut self, row: Row) -> Result<()>;
    /// Finishes, with the number of rows the statement affected or returned.
    fn finish(self, rows: u64) -> Result<Self::Output>;
}

/// The database: a pool of connections, each query on one checked out for it.
pub struct Db {
    // Step 11 gives it the pool.
    _private: (),
}

/// A transaction. Every query entry point of [`Conn`] runs inside it.
pub struct Tx {
    // Step 17 gives it its connection.
    _private: (),
}

/// A transaction's isolation level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Isolation {
    /// `READ COMMITTED`, Postgres's default.
    ReadCommitted,
    /// `REPEATABLE READ`.
    RepeatableRead,
    /// `SERIALIZABLE`.
    Serializable,
}

/// A transaction's options, set before its closure: `db.isolation(..)`,
/// `db.retry(n)` and each per-transaction setting start one, they chain in
/// any order, and `.transaction(async |tx| ..)` ends it.
pub struct TxOptions<'d, R> {
    db: &'d Db,
    isolation: Option<Isolation>,
    statement_timeout: Option<Duration>,
    lock_timeout: Option<Duration>,
    transaction_timeout: Option<Duration>,
    retry: R,
}

/// No retry: the closure runs once, and may move or mutate what it captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Once;

/// Retry up to `n` more times on a serialization failure, a deadlock or
/// `SchemaChanged`. The closure must be `Clone`: an attempt that could still be
/// retried runs a clone, and the last allowed runs the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry(u32);

impl Db {
    /// Runs `f` in a transaction, committing when it returns `Ok` and rolling
    /// back when it returns an error.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn transaction<F, T>(&self, f: F) -> Result<T>
    where
        F: AsyncFnOnce(&Tx) -> Result<T>,
    {
        unimplemented!("step 20")
    }

    /// Starts a transaction's options with its isolation level.
    pub fn isolation(&self, i: Isolation) -> TxOptions<'_, Once> {
        TxOptions::new(self, Once).isolation(i)
    }

    /// Starts a transaction's options with up to `n` retries.
    pub fn retry(&self, n: u32) -> TxOptions<'_, Retry> {
        TxOptions::new(self, Retry(n))
    }

    /// Starts a transaction's options with its `statement_timeout`.
    pub fn statement_timeout(&self, d: Duration) -> TxOptions<'_, Once> {
        TxOptions::new(self, Once).statement_timeout(d)
    }

    /// Starts a transaction's options with its `lock_timeout`.
    pub fn lock_timeout(&self, d: Duration) -> TxOptions<'_, Once> {
        TxOptions::new(self, Once).lock_timeout(d)
    }

    /// Starts a transaction's options with its `transaction_timeout`.
    pub fn transaction_timeout(&self, d: Duration) -> TxOptions<'_, Once> {
        TxOptions::new(self, Once).transaction_timeout(d)
    }

    /// The internal transaction with confirmed commit, which `insert_many`
    /// and the chunked paths use. Not public API.
    #[doc(hidden)]
    #[expect(unused_variables, reason = "step 17 implements it")]
    pub async fn confirmed_transaction<F, T>(&self, f: F) -> Result<T>
    where
        F: AsyncFnOnce(&Tx) -> Result<T>,
    {
        unimplemented!("step 17")
    }
}

impl Conn for Db {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    #[expect(unused_variables, reason = "step 14 implements it")]
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        unimplemented!("step 14")
    }
}

impl fmt::Debug for Db {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Db").finish_non_exhaustive()
    }
}

impl<'d, R> TxOptions<'d, R> {
    fn new(db: &'d Db, retry: R) -> Self {
        TxOptions {
            db,
            isolation: None,
            statement_timeout: None,
            lock_timeout: None,
            transaction_timeout: None,
            retry,
        }
    }

    /// Sets the isolation level.
    pub fn isolation(mut self, i: Isolation) -> Self {
        self.isolation = Some(i);
        self
    }

    /// Sets the transaction's `statement_timeout`.
    pub fn statement_timeout(mut self, d: Duration) -> Self {
        self.statement_timeout = Some(d);
        self
    }

    /// Sets the transaction's `lock_timeout`.
    pub fn lock_timeout(mut self, d: Duration) -> Self {
        self.lock_timeout = Some(d);
        self
    }

    /// Sets the transaction's `transaction_timeout`.
    pub fn transaction_timeout(mut self, d: Duration) -> Self {
        self.transaction_timeout = Some(d);
        self
    }
}

impl<'d> TxOptions<'d, Once> {
    /// Retries up to `n` more times; the closure must then be `Clone`.
    pub fn retry(self, n: u32) -> TxOptions<'d, Retry> {
        TxOptions {
            db: self.db,
            isolation: self.isolation,
            statement_timeout: self.statement_timeout,
            lock_timeout: self.lock_timeout,
            transaction_timeout: self.transaction_timeout,
            retry: Retry(n),
        }
    }

    /// Runs `f` once in a transaction with these options.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn transaction<F, T>(self, f: F) -> Result<T>
    where
        F: AsyncFnOnce(&Tx) -> Result<T>,
    {
        unimplemented!("step 20")
    }
}

impl TxOptions<'_, Retry> {
    /// Runs `f` in a transaction with these options, retrying as set. An
    /// attempt that could still be retried runs a clone of `f`, and the last
    /// allowed runs the original. A closure mutating a capture holds a `&mut`,
    /// which isn't `Clone`, so it doesn't compile.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn transaction<F, T>(self, f: F) -> Result<T>
    where
        F: AsyncFnOnce(&Tx) -> Result<T> + Clone,
    {
        unimplemented!("step 20")
    }
}

impl<R: fmt::Debug> fmt::Debug for TxOptions<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TxOptions")
            .field("db", self.db)
            .field("isolation", &self.isolation)
            .field("statement_timeout", &self.statement_timeout)
            .field("lock_timeout", &self.lock_timeout)
            .field("transaction_timeout", &self.transaction_timeout)
            .field("retry", &self.retry)
            .finish()
    }
}

impl Tx {
    /// Runs `f` in a savepoint: released when it returns `Ok`, rolled back to
    /// when it returns an error. There's no `tx.isolation(..)` or
    /// `tx.retry(n)`: the isolation level is fixed before a transaction's first
    /// query, and a savepoint can't recover from `40001` or `40P01`. An
    /// `Error::SchemaChanged` inside it fails the whole transaction.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn transaction<F, T>(&self, f: F) -> Result<T>
    where
        F: AsyncFnOnce(&Tx) -> Result<T>,
    {
        unimplemented!("step 20")
    }

    /// Sets `statement_timeout` for the rest of the transaction, at once, with
    /// one `SET LOCAL`. Rolling back to a savepoint opened before it undoes it.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn statement_timeout(&self, d: Duration) -> Result<()> {
        unimplemented!("step 20")
    }

    /// Sets `lock_timeout` for the rest of the transaction, as
    /// [`statement_timeout`](Tx::statement_timeout) does.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn lock_timeout(&self, d: Duration) -> Result<()> {
        unimplemented!("step 20")
    }

    /// Sets `transaction_timeout` for the rest of the transaction; on
    /// PostgreSQL 15 and 16 it moves morm's client-side timer instead.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn transaction_timeout(&self, d: Duration) -> Result<()> {
        unimplemented!("step 20")
    }

    /// `set_config(name, (value cast to its own type)::text, true)`, for
    /// row-level security.
    #[expect(unused_variables, reason = "step 20 implements it")]
    pub async fn set_local(&self, name: &'static str, value: &dyn Param) -> Result<()> {
        unimplemented!("step 20")
    }
}

impl Conn for Tx {
    fn tx(&self) -> Option<&Tx> {
        Some(self)
    }

    #[expect(unused_variables, reason = "step 17 implements it")]
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        unimplemented!("step 17")
    }
}

impl fmt::Debug for Tx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tx").finish_non_exhaustive()
    }
}
