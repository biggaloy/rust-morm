//! What the public query entry points take and return: the argument traits
//! (`KeyArg`, `AsSql`, `SetColumns`, `UpdateOnly`) and one builder per entry
//! point that returns one.
//!
//! Step 03 froze each builder's name and type parameters, and stores what its
//! entry point was given. The step named on each builder adds its methods, how
//! it runs, and any typestate, as type parameters with defaults after these, so
//! the entry point's signature stays as frozen.
//!
//! No builder is awaited directly, and none implements `IntoFuture`: each ends
//! in an inherent method returning `impl Future<Output = Result<..>> + Send`,
//! so nothing is boxed and a repeated call allocates nothing (owner decision,
//! "Step 03's API questions"). The builder's step writes that method, where its
//! typestate allows it (after `.limit(n)` on a list, a filter on a delete,
//! `.version(v)` on a versioned model), with what it returns. The names, by
//! kind of call:
//!
//! - `.run()` ends a write or a statement: `insert`, `insert_many`,
//!   `insert_stream`, `upsert`, `upsert_many`, every `update` and `delete`
//!   form, a statement through `sql`, and `tx.lock`.
//! - A read ends in one of the list and single-result calls: `.fetch()`,
//!   `.fetch_ref()`, `.fetch_json()`, `.fetch_raw()`, `.stream()`,
//!   `.stream_json()`, `.fetch_one()`, `.fetch_opt()`, `.fetch_val()`,
//!   `.exists()`, `.count()` or `.fetch_page()`, on `select`, `raw`, `sql` and
//!   `get_all_by`; `.one()` on `get_q`; `.fetch()` on `load_related`.
//!
//! An entry point with no options returns its future at once: `get`,
//! `get_by`, `get_where`, `tx.get_for_update`, `tx.advisory_lock`, `tx.emit`.
//!
//! A [`List`](crate::List) belongs only in `get_where`'s and `delete_where`'s
//! comp (owner decision, "Step 03's question 13"). Where one value is bound
//! and a list still compiles, the call checks the value's `is_list()` first
//! and returns [`Error::ListOutsideComp`] naming itself before anything is
//! sent: `get`, `get_by` and `tx.get_for_update` now; the ending of
//! `get_all_by`, `get_q`'s and `select`'s `.by` and `.qc` (step 15), of
//! `load_related` for each key and of `raw` and `sql` for `sql!`'s
//! `${v: M::F.field}` through [`Params`]' hidden `has_list` (step 16), of
//! `delete_by`, `.version(v)` and `update_q`'s and `delete_q`'s `.by` (step
//! 18), and of `tx.lock` (step 22); and every statement that renders a
//! [`Condition`](crate::Condition) calls its hidden `check()`. A write by key
//! (`update`, `delete`, `delete_ids`) and `.set` take a value that converts
//! with `Into` ([`IntoKey`], and `impl Into<T>` for `.set`), so a list doesn't
//! compile there.

use std::marker::PhantomData;

use crate::column::{Column, cap};
use crate::error::{Error, Result};
use crate::model::PkValue;
use crate::param::{Fits, Params, Sql, SqlType};

/// A value for a primary key of type `K`: one value that fits the key's field
/// for a one-column key, or a tuple of them, element by element, for a
/// composite key, so `db.get::<Line>((1, 2))` binds each through its column.
///
/// morm implements it for every value that fits; it isn't meant to be
/// implemented by hand. Step 15 adds how a key value binds.
pub trait KeyArg<K: PkValue>: Send + Sync {
    /// Whether the value, or one element of a tuple, is a
    /// [`List`](crate::List), which a key refuses with
    /// [`Error::ListOutsideComp`] before anything is sent (owner decision,
    /// "Step 03's question 13"). Not public API.
    #[doc(hidden)]
    fn is_list(&self) -> bool;
}

impl<K: SqlType + PkValue, V: Fits<K> + Send> KeyArg<K> for V {
    fn is_list(&self) -> bool {
        Fits::is_list(self)
    }
}

macro_rules! key_tuples {
    ($($key:ident $value:ident)+) => {
        impl<$($key: PkValue, $value: KeyArg<$key>),+> KeyArg<($($key,)+)> for ($($value,)+) {
            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn is_list(&self) -> bool {
                let ($($value,)+) = self;
                $($value.is_list())||+
            }
        }

        impl<$($key: PkValue, $value: IntoKey<$key>),+> IntoKey<($($key,)+)> for ($($value,)+) {
            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn into_key(self) -> ($($key,)+) {
                let ($($value,)+) = self;
                ($($value.into_key(),)+)
            }

            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn to_key(&self) -> ($($key,)+) {
                let ($($value,)+) = self;
                ($($value.to_key(),)+)
            }
        }
    };
}

/// A key value that converts to the key type `K` without loss, with Rust's
/// standard `Into`, element by element for a composite key: what a write by
/// key (`update`, `delete`, `delete_ids`) takes beside [`KeyArg`], so the
/// update and delete hooks always get the model's own key type in their
/// [`Target`](crate::Target). An `i32` becomes an `i64`; an `i64` doesn't
/// become an `i32`, and a [`List`](crate::List) doesn't convert, so it doesn't
/// compile there (owner decision, "Step 03's S3-2"). A key newtype implements
/// `From` for what it accepts.
///
/// morm implements it for every `Into<K> + Clone` value; not public API.
/// Step 18 converts with it.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a write by key takes a value that converts into the key type `{K}`",
    label = "`{Self}` doesn't convert into `{K}` with `Into`",
    note = "the update and delete hooks get the model's own key type, so the key must convert \
            without loss: pass a `{K}`, or implement `From` on the key type"
)]
pub trait IntoKey<K: PkValue>: Send + Sync + Sized {
    /// The value as the model's key type.
    fn into_key(self) -> K;
    /// The same, for a key in a slice, as `delete_ids` takes them.
    fn to_key(&self) -> K;
}

impl<K: SqlType + PkValue, V: Into<K> + Clone + Send + Sync> IntoKey<K> for V {
    fn into_key(self) -> K {
        self.into()
    }

    fn to_key(&self) -> K {
        self.clone().into()
    }
}

/// Refuses a [`List`](crate::List) where one value is bound: every such call
/// checks the value's `is_list()` first and returns
/// [`Error::ListOutsideComp`] naming itself, before anything is sent (owner
/// decision, "Step 03's question 13"). Not public API.
#[doc(hidden)]
pub fn one_value(call: &'static str, is_list: bool) -> Result<()> {
    if is_list {
        Err(Error::ListOutsideComp { call })
    } else {
        Ok(())
    }
}

key_tuples!(A VA B VB);
key_tuples!(A VA B VB C VC);
key_tuples!(A VA B VB C VC D VD);
key_tuples!(A VA B VB C VC D VD E VE);
key_tuples!(A VA B VB C VC D VD E VE F VF);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG H VH);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG H VH I VI);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG H VH I VI J VJ);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG H VH I VI J VJ K VK);
key_tuples!(A VA B VB C VC D VD E VE F VF G VG H VH I VI J VJ K VK L VL);

/// What `db.sql()` and `db.raw()` take: an `sql!` query, by value or by
/// reference (owner decision DH2, choice B).
pub trait AsSql: Send + Sync {
    /// The query's values.
    type Params: Params;
    /// The query.
    fn as_sql(&self) -> &Sql<'_, Self::Params>;
}

impl<P: Params> AsSql for Sql<'_, P> {
    type Params = P;

    fn as_sql(&self) -> &Sql<'_, P> {
        self
    }
}

impl<P: Params> AsSql for &Sql<'_, P> {
    type Params = P;

    fn as_sql(&self) -> &Sql<'_, P> {
        self
    }
}

/// The columns of `M` `update_each` writes, each of which takes `.set()`: one
/// column (`F.price`) or a tuple of up to 12 (`(F.price, F.stock)`), never an
/// array, as `.update_only` takes them (owner decision, "Step 03's questions
/// 10 to 12"). Every column is its own type, so two columns can't share an
/// array, and an array of one is refused with the tuple message, so the array
/// form never seems to work.
///
/// morm implements it; it isn't meant to be implemented by hand. Step 18 adds
/// how the columns are read.
#[diagnostic::on_unimplemented(
    message = "`update_each` takes one of `{M}`'s columns or a tuple of them",
    label = "write a tuple, such as `(F.price, F.stock)` or `(F.price,)`",
    note = "each column must take `.set()`"
)]
pub trait SetColumns<M>: Send + Sync {}

impl<M, T, C: cap::Set> SetColumns<M> for Column<M, T, C> {}

macro_rules! column_tuples {
    ($($field:ident $cap:ident)+) => {
        impl<M, $($field, $cap: cap::Set),+> SetColumns<M> for ($(Column<M, $field, $cap>,)+) {}
    };
}

column_tuples!(T1 C1);
column_tuples!(T1 C1 T2 C2);
column_tuples!(T1 C1 T2 C2 T3 C3);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10 T11 C11);
column_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10 T11 C11 T12 C12);

/// The columns `.update_only` narrows an upsert's `DO UPDATE SET` list to: a
/// tuple of 1 to 12 columns of `M`, each of which takes `.set()`, as
/// `(F.price, F.stock)` or `(F.price,)` (owner decision, "Step 03's API
/// questions"). Every column is its own type, so they can't share an array.
///
/// morm implements it; it isn't meant to be implemented by hand. Step 19 adds
/// how the columns are read.
#[diagnostic::on_unimplemented(
    message = "`.update_only` takes a tuple of `{M}`'s columns",
    label = "write a tuple, such as `(F.price, F.stock)` or `(F.price,)`",
    note = "each column must take `.set()`"
)]
pub trait UpdateOnly<M>: Send + Sync {}

macro_rules! update_only_tuples {
    ($($field:ident $cap:ident)+) => {
        impl<M, $($field, $cap: cap::Set),+> UpdateOnly<M> for ($(Column<M, $field, $cap>,)+) {}
    };
}

update_only_tuples!(T1 C1);
update_only_tuples!(T1 C1 T2 C2);
update_only_tuples!(T1 C1 T2 C2 T3 C3);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10 T11 C11);
update_only_tuples!(T1 C1 T2 C2 T3 C3 T4 C4 T5 C5 T6 C6 T7 C7 T8 C8 T9 C9 T10 C10 T11 C11 T12 C12);

// Covariant in M, and Send and Sync whatever M is.
type Of<M> = PhantomData<fn() -> M>;

macro_rules! builder {
    (
        $(#[$doc:meta])*
        $name:ident<$life:lifetime, C $(, $param:ident $(: ?$sized:ident)?)*>, step $step:literal {
            $($field:ident: $ty:ty),* $(,)?
        }
    ) => {
        $(#[$doc])*
        #[expect(dead_code, reason = $step)]
        pub struct $name<$life, C: ?Sized $(, $param $(: ?$sized)?)*> {
            pub(crate) conn: &$life C,
            $(pub(crate) $field: $ty,)*
        }
    };
}

builder! {
    /// `conn.get_q::<M>()`: the `by`/`any` builder for one row.
    GetQ<'c, C, M>, step "step 15 builds it" { model: Of<M> }
}

builder! {
    /// `conn.get_all_by(M::F.col, &value)`: the rows whose column equals a
    /// value, a list.
    GetAllBy<'a, C, M, T, Cap, V: ?Sized>, step "step 15 builds it" {
        column: Column<M, T, Cap>,
        value: &'a V,
    }
}

builder! {
    /// `conn.select::<M>()`: a list or single result from `M`'s table.
    Select<'c, C, M>, step "step 15 builds it" { model: Of<M> }
}

builder! {
    /// `conn.raw::<M>(query)`: an `sql!` query read into `M`.
    Raw<'c, C, M, Q>, step "step 16 builds it" { query: Q, model: Of<M> }
}

builder! {
    /// `conn.load_related(M::F.col, &parents, |p| p.key)`: the rows of `M`
    /// whose column holds one of the parents' keys, in one query.
    LoadRelated<'a, C, M, T, Cap, P, F>, step "step 16 builds it" {
        column: Column<M, T, Cap>,
        parents: &'a [P],
        key: F,
    }
}

builder! {
    /// `conn.sql(query)`: an `sql!` query with no model.
    SqlQuery<'c, C, Q>, step "step 16 builds it" { query: Q }
}

builder! {
    /// `conn.insert(&mut row)`.
    Insert<'a, C, M>, step "step 17 builds it" { row: &'a mut M }
}

builder! {
    /// `conn.insert_many(&mut rows)`.
    InsertMany<'a, C, M>, step "step 17 builds it" { rows: &'a mut [M] }
}

builder! {
    /// `conn.insert_stream::<M>(rows)`.
    InsertStream<'c, C, M, S>, step "step 17 builds it" { rows: S, model: Of<M> }
}

/// `conn.upsert(&mut row, target)`. `L` is what `.update_only` was given, or
/// `()` for every column the row supplies.
#[expect(dead_code, reason = "step 19 builds it")]
pub struct Upsert<'a, C: ?Sized, M, U, L = ()> {
    pub(crate) conn: &'a C,
    pub(crate) row: &'a mut M,
    pub(crate) target: U,
    pub(crate) update_only: L,
}

/// `conn.upsert_many(&mut rows, target)`. `L` is as on [`Upsert`].
#[expect(dead_code, reason = "step 19 builds it")]
pub struct UpsertMany<'a, C: ?Sized, M, U, L = ()> {
    pub(crate) conn: &'a C,
    pub(crate) rows: &'a mut [M],
    pub(crate) target: U,
    pub(crate) update_only: L,
}

impl<'a, C: ?Sized, M, U> Upsert<'a, C, M, U> {
    /// Narrows the `DO UPDATE SET` list to these columns, a tuple:
    /// `.update_only((F.price, F.stock))` (R-0378).
    pub fn update_only<L: UpdateOnly<M>>(self, columns: L) -> Upsert<'a, C, M, U, L> {
        Upsert {
            conn: self.conn,
            row: self.row,
            target: self.target,
            update_only: columns,
        }
    }
}

impl<'a, C: ?Sized, M, U> UpsertMany<'a, C, M, U> {
    /// As [`Upsert::update_only`].
    pub fn update_only<L: UpdateOnly<M>>(self, columns: L) -> UpsertMany<'a, C, M, U, L> {
        UpsertMany {
            conn: self.conn,
            rows: self.rows,
            target: self.target,
            update_only: columns,
        }
    }
}

builder! {
    /// `conn.update::<M>(id)`: one row by primary key.
    Update<'c, C, M, K>, step "step 18 builds it" { id: K, model: Of<M> }
}

builder! {
    /// `conn.update_q::<M>()`: rows by the `by`/`any` builder.
    UpdateQ<'c, C, M>, step "step 18 builds it" { model: Of<M> }
}

builder! {
    /// `conn.update_each::<M>(&rows, columns)`: each row's own values, one
    /// statement.
    UpdateEach<'a, C, M, L>, step "step 18 builds it" { rows: &'a [M], columns: L }
}

builder! {
    /// `conn.update_all::<M>()`: every row, explicitly.
    UpdateAll<'c, C, M>, step "step 18 builds it" { model: Of<M> }
}

builder! {
    /// `conn.delete::<M>(id)`: one row by primary key.
    Delete<'c, C, M, K>, step "step 18 builds it" { id: K, model: Of<M> }
}

builder! {
    /// `conn.delete_ids::<M>(&ids)`: rows by primary key, `= ANY($1)`.
    DeleteIds<'a, C, M, K>, step "step 18 builds it" { ids: &'a [K], model: Of<M> }
}

builder! {
    /// `conn.delete_by(M::F.col, &value)`: the rows whose column equals a
    /// value.
    DeleteBy<'a, C, M, T, Cap, V: ?Sized>, step "step 18 builds it" {
        column: Column<M, T, Cap>,
        value: &'a V,
    }
}

builder! {
    /// `conn.delete_where(M::F.col, comp, values)`: the rows whose column
    /// meets `comp`, its values bound through the column.
    DeleteWhere<'a, C, M, T, Cap>, step "step 18 builds it" {
        column: Column<M, T, Cap>,
        comp: &'static str,
        values: &'a [&'a dyn Fits<T>],
    }
}

builder! {
    /// `conn.delete_q::<M>()`: rows by the `by`/`any` builder.
    DeleteQ<'c, C, M>, step "step 18 builds it" { model: Of<M> }
}

builder! {
    /// `conn.delete_all::<M>()`: every row, explicitly.
    DeleteAll<'c, C, M>, step "step 18 builds it" { model: Of<M> }
}

/// `tx.lock::<M>(&ids)`: locks rows in key order. Only on `tx`.
#[expect(dead_code, reason = "step 22 builds it")]
pub struct Lock<'a, M, K> {
    pub(crate) tx: &'a crate::conn::Tx,
    pub(crate) ids: &'a [K],
    pub(crate) model: Of<M>,
}
