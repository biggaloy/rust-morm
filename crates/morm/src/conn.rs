//! `Db`, `Tx` and `Conn`: where queries run (proof 4, DA, DF2, DH5).

use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::panic::Location;
use std::sync::Arc;
use std::time::Duration;

use futures_core::Stream;
use morm_core::config::{AutoCount, Config, Opened};
use tokio_postgres::Row;

use crate::Result;
use crate::column::{Column, UniqueKey, cap};
use crate::groups::{GroupMask, Sudo};
use crate::hooks::Hooks;
use crate::model::{HasPk, Model};
use crate::param::{Fits, Param, Params};
use crate::pool::{ConnInfo, Pool, Pooled, Rule};
use crate::query::{
    AsSql, Delete, DeleteAll, DeleteBy, DeleteIds, DeleteQ, DeleteWhere, GetAllBy, GetQ, Insert,
    InsertMany, InsertStream, IntoKey, KeyArg, LoadRelated, Lock, Raw, Select, SetColumns,
    SqlQuery, Update, UpdateAll, UpdateEach, UpdateQ, Upsert, UpsertMany, one_value,
};
use crate::stats::PoolStats;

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

    /// One row of `M` by primary key: `db.get::<User>(5)` or
    /// `db.get::<User>(&id)`, or a tuple for a composite key. Each value binds
    /// through its key column. A
    /// [`List`](crate::List) as the key is refused with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent.
    fn get<M: HasPk>(
        &self,
        id: impl KeyArg<M::Pk>,
    ) -> impl Future<Output = Result<Option<M>>> + Send {
        async move {
            one_value("get", id.is_list())?;
            unimplemented!("step 15")
        }
    }

    /// One row of `M` by any column, `M` taken from the column:
    /// `db.get_by(User::F.email, &email)`. The value binds through the column;
    /// a [`List`](crate::List) is refused with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent.
    #[expect(unused_variables, reason = "step 15 implements it")]
    fn get_by<M: Model, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        &self,
        column: Column<M, T, Cap>,
        value: &V,
    ) -> impl Future<Output = Result<Option<M>>> + Send {
        async move {
            one_value("get_by", value.is_list())?;
            unimplemented!("step 15")
        }
    }

    /// One row of `M` by any comparison on a column, `M` taken from the
    /// column: `db.get_where(Product::F.price, "BETWEEN $1 AND $2", &[&lo, &hi])`.
    /// `comp` is `&'static str`, and each value binds through the column; a
    /// list is passed as [`List`](crate::List), as in
    /// `db.get_where(User::F.id, "<> ALL($1)", &[&morm::List(&ids)])`, and
    /// gets the column's list cast. A bare list doesn't compile.
    #[expect(unused_variables, reason = "step 15 implements it")]
    fn get_where<'v, M: Model, T, Cap: cap::By>(
        &self,
        column: Column<M, T, Cap>,
        comp: &'static str,
        values: &'v [&'v dyn Fits<T>],
    ) -> impl Future<Output = Result<Option<M>>> + Send {
        async { unimplemented!("step 15") }
    }

    /// The rows of `M` whose column equals a value, a list, `M` taken from the
    /// column: `db.get_all_by(Order::F.user_id, &7).limit(50).fetch()`. The
    /// value is one value: its ending refuses a [`List`](crate::List) with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent (step 15).
    fn get_all_by<'a, M: Model, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        &'a self,
        column: Column<M, T, Cap>,
        value: &'a V,
    ) -> GetAllBy<'a, Self, M, T, Cap, V> {
        GetAllBy {
            conn: self,
            column,
            value,
        }
    }

    /// One row of `M` by the `by`/`any` builder:
    /// `db.get_q::<Hist>().by(F.owner_id, &1)`.
    fn get_q<M: Model>(&self) -> GetQ<'_, Self, M> {
        GetQ {
            conn: self,
            model: PhantomData,
        }
    }

    /// Rows of `M`: `db.select::<Product>().filter()..`.
    fn select<M: Model>(&self) -> Select<'_, Self, M> {
        Select {
            conn: self,
            model: PhantomData,
        }
    }

    /// An `sql!` query whose rows are read into `M`, a model or view:
    /// `db.raw::<Product>(sql!(..))`. Its ending refuses a
    /// [`List`](crate::List) bound as one value through a field, as `sql!`'s
    /// `${v: M::F.field}`, with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) naming `sql!`
    /// before anything is sent (step 16), as [`sql`](Conn::sql)'s does.
    fn raw<M: Model>(&self, query: impl AsSql) -> Raw<'_, Self, M, impl AsSql> {
        Raw {
            conn: self,
            query,
            model: PhantomData,
        }
    }

    /// The rows of `M` related to a list of parents, in one query, `M` taken
    /// from the column: `db.load_related(OrderItem::F.order_id, &orders, |o| o.id)`.
    /// Each parent's key binds through the column; its ending refuses a key
    /// that's a [`List`](crate::List) with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent (step 16).
    fn load_related<'a, M, T, Cap, P, K, F>(
        &'a self,
        column: Column<M, T, Cap>,
        parents: &'a [P],
        key: F,
    ) -> LoadRelated<'a, Self, M, T, Cap, P, F>
    where
        M: Model,
        Cap: cap::By,
        P: Sync,
        K: Fits<T>,
        F: Fn(&P) -> K + Send + Sync,
    {
        LoadRelated {
            conn: self,
            column,
            parents,
            key,
        }
    }

    /// Any statement, from `sql!`, with no model, hooks or validation:
    /// `db.sql(&q)` or `db.sql(q)`. Its ending refuses a
    /// [`List`](crate::List) bound as one value through a field, as `sql!`'s
    /// `${v: M::F.field}`, with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) naming `sql!`
    /// before anything is sent (step 16).
    fn sql<Q: AsSql>(&self, query: Q) -> SqlQuery<'_, Self, Q> {
        SqlQuery { conn: self, query }
    }

    /// Inserts `row` and fills it in place from `RETURNING`.
    fn insert<'a, M: Hooks>(&'a self, row: &'a mut M) -> Insert<'a, Self, M> {
        Insert { conn: self, row }
    }

    /// Inserts `rows`, atomically, by the path their number picks.
    fn insert_many<'a, M: Hooks>(&'a self, rows: &'a mut [M]) -> InsertMany<'a, Self, M> {
        InsertMany { conn: self, rows }
    }

    /// Inserts rows from a stream, through `COPY`:
    /// `db.insert_stream::<T>(stream)`.
    fn insert_stream<M: Hooks>(
        &self,
        rows: impl Stream<Item = M> + Send,
    ) -> InsertStream<'_, Self, M, impl Stream<Item = M> + Send> {
        InsertStream {
            conn: self,
            rows,
            model: PhantomData,
        }
    }

    /// Inserts `row`, or updates the row it conflicts with on `target`, a
    /// unique key of `M`.
    fn upsert<'a, M: Hooks, U: UniqueKey<M>>(
        &'a self,
        row: &'a mut M,
        target: U,
    ) -> Upsert<'a, Self, M, U> {
        Upsert {
            conn: self,
            row,
            target,
            update_only: (),
        }
    }

    /// The batch form of [`upsert`](Conn::upsert).
    fn upsert_many<'a, M: Hooks, U: UniqueKey<M>>(
        &'a self,
        rows: &'a mut [M],
        target: U,
    ) -> UpsertMany<'a, Self, M, U> {
        UpsertMany {
            conn: self,
            rows,
            target,
            update_only: (),
        }
    }

    /// Updates one row of `M` by primary key: `db.update::<Product>(42)`. The
    /// key must fit the key's field and convert to `M::Pk` through
    /// [`IntoKey`], a value or a reference to one, so the update hooks get the
    /// model's own key type: an `i32` or an `&i32` on an `int8` key becomes an
    /// `i64`, and a [`List`](crate::List) doesn't compile.
    fn update<M: Hooks + HasPk>(
        &self,
        id: impl KeyArg<M::Pk> + IntoKey<M::Pk>,
    ) -> Update<'_, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>> {
        Update {
            conn: self,
            id,
            model: PhantomData,
        }
    }

    /// Updates the rows the `by`/`any` builder picks.
    fn update_q<M: Hooks>(&self) -> UpdateQ<'_, Self, M> {
        UpdateQ {
            conn: self,
            model: PhantomData,
        }
    }

    /// Writes each row's own values of `columns`, in one statement:
    /// `db.update_each::<Product>(&rows, F.price)`, or a tuple of columns.
    fn update_each<'a, M: Hooks + HasPk>(
        &'a self,
        rows: &'a [M],
        columns: impl SetColumns<M>,
    ) -> UpdateEach<'a, Self, M, impl SetColumns<M>> {
        UpdateEach {
            conn: self,
            rows,
            columns,
        }
    }

    /// Updates every row of `M`: the explicit form, since an update with no
    /// filter doesn't compile.
    fn update_all<M: Hooks>(&self) -> UpdateAll<'_, Self, M> {
        UpdateAll {
            conn: self,
            model: PhantomData,
        }
    }

    /// Deletes one row of `M` by primary key: `db.delete::<Product>(42)`. The
    /// key converts to `M::Pk` as [`update`](Conn::update)'s does.
    fn delete<M: Hooks + HasPk>(
        &self,
        id: impl KeyArg<M::Pk> + IntoKey<M::Pk>,
    ) -> Delete<'_, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>> {
        Delete {
            conn: self,
            id,
            model: PhantomData,
        }
    }

    /// Deletes rows of `M` by primary key: `db.delete_ids::<Product>(&[1, 2])`.
    /// Each key converts to `M::Pk` as [`update`](Conn::update)'s does.
    fn delete_ids<'a, M: Hooks + HasPk>(
        &'a self,
        ids: &'a [impl KeyArg<M::Pk> + IntoKey<M::Pk>],
    ) -> DeleteIds<'a, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>> {
        DeleteIds {
            conn: self,
            ids,
            model: PhantomData,
        }
    }

    /// Deletes the rows of `M` whose column equals a value, `M` taken from the
    /// column: `db.delete_by(Product::F.vendor_id, &7)`. The value is one
    /// value: its ending refuses a [`List`](crate::List) with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent (step 18).
    fn delete_by<'a, M: Hooks, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        &'a self,
        column: Column<M, T, Cap>,
        value: &'a V,
    ) -> DeleteBy<'a, Self, M, T, Cap, V> {
        DeleteBy {
            conn: self,
            column,
            value,
        }
    }

    /// Deletes the rows of `M` whose column meets `comp`, `M` taken from the
    /// column: `db.delete_where(Log::F.created_at, "< $1", &[&cutoff])`. Each
    /// value binds through the column, a list passed as
    /// [`List`](crate::List), as for [`get_where`](Conn::get_where).
    fn delete_where<'a, M: Hooks, T, Cap: cap::By>(
        &'a self,
        column: Column<M, T, Cap>,
        comp: &'static str,
        values: &'a [&'a dyn Fits<T>],
    ) -> DeleteWhere<'a, Self, M, T, Cap> {
        DeleteWhere {
            conn: self,
            column,
            comp,
            values,
        }
    }

    /// Deletes the rows the `by`/`any` builder picks.
    fn delete_q<M: Hooks>(&self) -> DeleteQ<'_, Self, M> {
        DeleteQ {
            conn: self,
            model: PhantomData,
        }
    }

    /// Deletes every row of `M`: the explicit form, since a delete with no
    /// filter doesn't compile.
    fn delete_all<M: Hooks>(&self) -> DeleteAll<'_, Self, M> {
        DeleteAll {
            conn: self,
            model: PhantomData,
        }
    }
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

/// Which statement cache a statement is kept in. Not public API.
#[doc(hidden)]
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
///
/// Everything goes through `db`, so the pool behind it can be replaced later
/// without changing application code (R-0631).
pub struct Db {
    pool: Pool,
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
    /// Opens the pool `morm.toml` describes, `[database]` and `[pool]`, or the
    /// profile `MORM_POOL` names: `let db = morm::Db::connect().await?;`. A
    /// plain `async fn`: with options, [`Db::options`] starts a builder that
    /// ends in the same verb.
    ///
    /// Every invalid setting fails with `Error::Config` naming it, before any
    /// connection opens; a server that can't be reached fails with
    /// `Error::Connect`.
    pub async fn connect() -> Result<Db> {
        Db::options().connect().await
    }

    /// Opens only the named profile, `[pools.<name>]`, which must exist:
    /// `Db::connect_as("jobs").await?`.
    pub async fn connect_as(name: &str) -> Result<Db> {
        Db::options().connect_as(name).await
    }

    /// Opens a pool on `url`, with `morm.toml`'s pool settings:
    /// `Db::connect_to(url).await?`. The connection comes from the URL alone,
    /// `sslmode` among it, apart from `search_path` and `pooler`, which a URL
    /// can't carry and come from `[database]`.
    pub async fn connect_to(url: &str) -> Result<Db> {
        Db::options().connect_to(url).await
    }

    /// Starts a pool's options set in code, such as `.min(n)` and `.max(n)`
    /// (step 10) and `.recycle_when(..)` (step 11), ending in the verb that
    /// opens it:
    /// `Db::options().min(10).max(90).connect_to(url).await?`, or
    /// `.connect()` or `.connect_as(name)`. Nothing is awaited until then.
    pub fn options() -> ConnectOptions {
        ConnectOptions {
            min: None,
            max: None,
            recycle_when: None,
        }
    }

    /// Keeps one pool connection, for session state, until it's released:
    /// `let held = db.hold().await?;`. With options, [`Db::hold_options`]
    /// starts a builder that ends in `.hold()`.
    ///
    /// Not a builder, and nothing is boxed: an ordinary function returning
    /// the future, marked `#[track_caller]`, so each hold records the file and
    /// line that called it, for [`HoldStat::created_at`](crate::HoldStat) in
    /// `pool_stats()` (R-0700), at no run-time cost. It isn't an `async fn`
    /// because `#[track_caller]` does nothing on one (owner decision, "Step
    /// 03's question 14").
    #[track_caller]
    pub fn hold(&self) -> impl Future<Output = Result<Held>> + Send {
        let created_at = Location::caller();
        #[cfg(test)]
        tests::HOLD_CREATED_AT.set(Some(created_at));
        async move {
            let _ = (self, created_at);
            unimplemented!("step 12")
        }
    }

    /// Starts a held connection's options, such as `.on_connect(..)` (step
    /// 12), ending in `.hold()`:
    /// `db.hold_options().on_connect(..).hold().await?`.
    pub fn hold_options(&self) -> HoldOptions<'_> {
        HoldOptions { db: self }
    }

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

    /// Opens the named pool `[pools.<name>]` beside this one, checking its
    /// settings at the call, and returns its handle, which startup code keeps:
    /// `let replica = db.pool("replica").await?;`. A setting that can't be
    /// used, or an unknown name, is `Error::Config`.
    ///
    /// Pools open in one process share the server's connection budget, so
    /// `db.pool("jobs")` beside the default pool can't double it: a pool
    /// whose `min` or `max` exceeds what's left is lowered, with a warning
    /// (R-0650). `MORM_POOL_*` don't apply to it; they set the pool the
    /// process opens.
    pub async fn pool(&self, name: &str) -> Result<Db> {
        let config = self.pool.config();
        let opened = config.profile(name)?;
        Ok(Db {
            pool: Pool::open(opened, Arc::clone(config), None).await?,
        })
    }

    /// A second connection on this task, on purpose: queries on it aren't
    /// refused with `NestedConnection`, as for an audit row that must survive
    /// a rollback.
    pub fn extra_conn(&self) -> ExtraConn<'_> {
        ExtraConn { db: self }
    }

    /// A handle whose queries are checked against `mask`'s groups. Plain `db`
    /// is trusted server code, with no group checks.
    pub fn groups<K: GroupMask>(&self, mask: K) -> Groups<'_, K> {
        Groups { db: self, mask }
    }

    /// A handle that passes every group: the same as `db.groups(G.sudo)`.
    pub fn sudo(&self) -> Groups<'_, Sudo> {
        Groups {
            db: self,
            mask: Sudo,
        }
    }

    /// Stops new checkouts, waits up to `shutdown_timeout` for running
    /// transactions, `after_commit` handlers and holds, then closes every
    /// connection.
    pub async fn close(&self) {
        unimplemented!("step 12")
    }

    /// A snapshot of the pool's counters and settings: plain atomic
    /// counters, always on (R-0647).
    ///
    /// A request waiting for a connection is invisible to Postgres: the
    /// server sees fast queries while users see slow responses. So watch
    /// `wait_time` and `waiting` beside `busy`, `idle` and `size`. If tasks
    /// wait while Postgres CPU isn't maxed out, raise `max`. If Postgres CPU
    /// is maxed out, a bigger pool won't help: fix the queries or add cores.
    pub fn pool_stats(&self) -> PoolStats {
        self.pool.stats()
    }

    /// The pool this `Db` opened: its connection and settings, as config
    /// loading resolved them and the options set them. Not public API: a
    /// hidden accessor for morm's tests, which `contracts.md` records under
    /// `impl Db` with what later steps do with it.
    #[doc(hidden)]
    pub fn __opened(&self) -> &Opened {
        self.pool.opened()
    }

    /// A connection checked out of the pool, through the internal query
    /// entry point, returned when it drops. Not public API: a hidden accessor
    /// for morm's tests to read a session's settings, which `contracts.md`
    /// records under `impl Db` with what later steps do with it.
    #[doc(hidden)]
    pub async fn __client(&self) -> Result<Pooled<'_>> {
        self.pool.checkout().await
    }

    /// `min` and `max` as the pool runs them: `"auto"` worked out, and
    /// lowered to the connection budget. Not public API: for morm's tests.
    #[doc(hidden)]
    pub fn __limits(&self) -> (u32, u32) {
        self.pool.limits()
    }

    /// Raises the pool's statement generation, which step 14's gate does
    /// through its *replace* action (R-0975). Not public API: for morm's
    /// tests.
    #[doc(hidden)]
    pub fn __raise_generation(&self) {
        self.pool.raise_generation();
    }
}

/// `Db::options()`: a pool's options set in code, before it opens.
///
/// Not a future, and it has no `IntoFuture`: it ends in the verb that opens
/// the pool, `.connect()`, `.connect_as(name)` or `.connect_to(url)`, each
/// returning `impl Future<Output = Result<Db>> + Send`, so nothing is boxed
/// (owner decision, "Step 03's questions 10 to 12"). Step 10 writes those
/// three methods and `.min(n)` and `.max(n)`, which set the pool's `min` and
/// `max` as `[pool]` does (R-0333, R-0334), and step 11 applies them; step 11
/// adds `.recycle_when(..)` (R-0640). Each adds the fields it sets.
pub struct ConnectOptions {
    // Set in code, over every other source (R-0062).
    min: Option<u32>,
    max: Option<u32>,
    recycle_when: Option<Rule>,
}

impl ConnectOptions {
    /// Sets the pool's `min`, over `morm.toml` and `MORM_POOL_MIN`.
    pub fn min(mut self, n: u32) -> Self {
        self.min = Some(n);
        self
    }

    /// Sets the pool's `max`, over `morm.toml` and `MORM_POOL_MAX`.
    pub fn max(mut self, n: u32) -> Self {
        self.max = Some(n);
        self
    }

    /// Replaces a connection when `rule` says so, as it returns to the
    /// pool, beside `max_queries` and `max_lifetime`, so it never interrupts
    /// work (R-0640, R-0639):
    /// `Db::options().recycle_when(|c| c.queries > 50_000 || c.age >
    /// Duration::from_hours(6)).connect()`.
    pub fn recycle_when(
        mut self,
        rule: impl Fn(&ConnInfo) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.recycle_when = Some(Arc::new(rule));
        self
    }

    /// Opens the pool `morm.toml` describes, `[database]` and `[pool]`, or
    /// the profile `MORM_POOL` names, with these options, as
    /// [`Db::connect`] does.
    pub async fn connect(self) -> Result<Db> {
        let config = Config::load()?;
        let opened = config.open(None)?;
        self.open(opened, config).await
    }

    /// Opens only `[pools.<name>]`, which must exist, with these options, as
    /// [`Db::connect_as`] does.
    pub async fn connect_as(self, name: &str) -> Result<Db> {
        let config = Config::load()?;
        let opened = config.open(Some(name))?;
        self.open(opened, config).await
    }

    /// Opens a pool on `url`, with these options, as [`Db::connect_to`]
    /// does.
    pub async fn connect_to(self, url: &str) -> Result<Db> {
        let config = Config::load()?;
        let opened = config.open_url(url)?;
        self.open(opened, config).await
    }

    /// Applies the options, checks the settings and opens the pool.
    async fn open(self, mut opened: Opened, config: Config) -> Result<Db> {
        // As morm.toml and MORM_POOL_MIN and MORM_POOL_MAX refuse 0, never
        // turned into 1 without a word.
        for (call, n) in [("min", self.min), ("max", self.max)] {
            if n == Some(0) {
                return Err(crate::Error::Config {
                    message: format!(
                        "Db::options().{call}(0): the pool's {call} must be a whole number, 1 \
                         or more"
                    )
                    .into(),
                });
            }
        }
        if let Some(min) = self.min {
            opened.pool.min = AutoCount::Fixed(min);
        }
        if let Some(max) = self.max {
            opened.pool.max = AutoCount::Fixed(max);
        }
        Ok(Db {
            pool: Pool::open(opened, Arc::new(config), self.recycle_when).await?,
        })
    }
}

impl fmt::Debug for ConnectOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectOptions").finish_non_exhaustive()
    }
}

/// `db.hold_options()`: a held connection's options, before it's taken.
///
/// Not a future, and it has no `IntoFuture`: it ends in `.hold()`, returning
/// `impl Future<Output = Result<Held>> + Send`, so nothing is boxed (owner
/// decision, "Step 03's questions 10 to 12"). Step 12 adds `.on_connect(..)`
/// and has `.hold()` apply it.
pub struct HoldOptions<'d> {
    db: &'d Db,
}

impl HoldOptions<'_> {
    /// Takes the held connection with these options:
    /// `db.hold_options().on_connect(..).hold().await?`.
    ///
    /// `#[track_caller]`, as [`Db::hold`] is, so the hold records the file
    /// and line that called `.hold()` (R-0700; owner decision, "Step 03's
    /// question 14"). With no option to apply yet, it is `db.hold()`.
    #[track_caller]
    pub fn hold(self) -> impl Future<Output = Result<Held>> + Send {
        self.db.hold()
    }
}

impl fmt::Debug for HoldOptions<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HoldOptions").finish_non_exhaustive()
    }
}

/// `db.hold()`: one pool connection kept, with its session state, until it's
/// released, and closed then, never reused. Queries run on it as on `db`.
pub struct Held {
    // Step 12 gives it its connection.
    _private: (),
}

impl Conn for Held {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    #[expect(unused_variables, reason = "step 12 implements it")]
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        unimplemented!("step 12")
    }
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Held").finish_non_exhaustive()
    }
}

/// `db.extra_conn()`: a second connection on this task, on purpose.
pub struct ExtraConn<'d> {
    #[expect(dead_code, reason = "step 21 implements it")]
    db: &'d Db,
}

impl Conn for ExtraConn<'_> {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    #[expect(unused_variables, reason = "step 21 implements it")]
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        unimplemented!("step 21")
    }
}

impl fmt::Debug for ExtraConn<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtraConn").finish_non_exhaustive()
    }
}

/// `db.groups(mask)` and `db.sudo()`: a handle whose queries are checked
/// against `K`'s groups. Writes outside the mask return `Forbidden`, and reads
/// fail closed.
pub struct Groups<'d, K> {
    #[expect(dead_code, reason = "step 26 implements it")]
    db: &'d Db,
    #[expect(dead_code, reason = "step 26 implements it")]
    mask: K,
}

impl<K: GroupMask> Conn for Groups<'_, K> {
    fn tx(&self) -> Option<&Tx> {
        None
    }

    #[expect(unused_variables, reason = "step 26 implements it")]
    async fn run<P, S>(&self, query: Query<'_, P>, sink: S) -> Result<S::Output>
    where
        P: Params + ?Sized,
        S: RowSink,
    {
        unimplemented!("step 26")
    }
}

impl<K> fmt::Debug for Groups<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Groups").finish_non_exhaustive()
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

    /// One row of `M` by primary key, locked with `FOR UPDATE` while it's
    /// read, for read-then-write logic. Only on `tx`. A
    /// [`List`](crate::List) as the key is refused with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent.
    pub async fn get_for_update<M: HasPk>(&self, id: impl KeyArg<M::Pk>) -> Result<Option<M>> {
        one_value("get_for_update", id.is_list())?;
        unimplemented!("step 20")
    }

    /// Locks rows of `M` by primary key, in key order: `tx.lock::<Account>(&[from, to])`.
    /// Only on `tx`. Its ending refuses a key that's a [`List`](crate::List)
    /// with [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent (step 22).
    pub fn lock<'a, M: HasPk>(
        &'a self,
        ids: &'a [impl KeyArg<M::Pk>],
    ) -> Lock<'a, M, impl KeyArg<M::Pk>> {
        Lock {
            tx: self,
            ids,
            model: PhantomData,
        }
    }

    /// Takes a transaction-level advisory lock on each key, sorted, keyed by
    /// the first 8 bytes of each string's SHA-256. Only on `tx`.
    #[expect(unused_variables, reason = "step 22 implements it")]
    pub async fn advisory_lock(&self, keys: &[&str]) -> Result<()> {
        unimplemented!("step 22")
    }

    /// Saves `event` to the outbox in this transaction, so it exists exactly
    /// when the data does. Only on `tx`.
    #[cfg(feature = "outbox")]
    #[expect(unused_variables, reason = "step 27 implements it")]
    pub async fn emit<E: serde::Serialize + Sync + ?Sized>(
        &self,
        name: &'static str,
        event: &E,
    ) -> Result<()> {
        unimplemented!("step 27")
    }

    /// As [`emit`](Tx::emit), delivered in order, one at a time, with the
    /// other events of the same `key`. Only on `tx`.
    #[cfg(feature = "outbox")]
    #[expect(unused_variables, reason = "step 27 implements it")]
    pub async fn emit_keyed<E: serde::Serialize + Sync + ?Sized>(
        &self,
        name: &'static str,
        key: &dyn Param,
        event: &E,
    ) -> Result<()> {
        unimplemented!("step 27")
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::Location;

    use super::*;

    thread_local! {
        /// The location the last `db.hold()` on this thread captured. Step 12
        /// keeps it in the hold, for `HoldStat::created_at`, and removes this.
        pub(super) static HOLD_CREATED_AT: Cell<Option<&'static Location<'static>>> =
            const { Cell::new(None) };
    }

    /// The location the hold `make` creates captures, without running it.
    fn created_at<F>(make: impl FnOnce() -> F) -> &'static Location<'static> {
        HOLD_CREATED_AT.set(None);
        drop(make());
        HOLD_CREATED_AT
            .take()
            .expect("db.hold() captures its caller")
    }

    // R-0700, owner decision "Step 03's question 14": db.hold() and the
    // options builder's .hold() are #[track_caller] functions returning the
    // future, so the location each captures is its caller's line, here, and
    // not a line in morm.
    /// A `Db` on a client whose server, in memory, answers its login and
    /// nothing else, for tests that build calls without running them.
    async fn detached() -> Db {
        let config = Config::load_from(
            Some(morm_core::config::File {
                path: "morm.toml",
                text: "[database]\nhost = \"/nonexistent\"\nuser = \"morm\"\nname = \"morm\"\n",
            }),
            &|_| None,
        )
        .unwrap();
        let opened = config.open(None).unwrap();
        Db {
            pool: Pool::build(opened, Arc::new(config), None).unwrap(),
        }
    }

    #[tokio::test]
    async fn a_hold_records_the_callers_file_and_line() {
        let db = detached().await;
        let (plain, line) = (created_at(|| db.hold()), line!());
        assert_eq!((plain.file(), plain.line()), (file!(), line));
        let (options, line) = (created_at(|| db.hold_options().hold()), line!());
        assert_eq!((options.file(), options.line()), (file!(), line));
    }
}
