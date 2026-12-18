//! Hooks, and what they're given: the changes an update carries, the rows it
//! targets, and what committed (proof 5, DB, DF3).

use std::any::TypeId;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;

use tokio_postgres::types::Type;

use crate::Result;
use crate::column::{Column, cap};
use crate::conn::Conn;
use crate::convert::{Owned, OwnedArg, OwnedList};
use crate::model::Model;
use crate::param::{Fits, FitsList};
use crate::query::IntoField;

/// Which hooks a model's `impl Hooks` overrides, so generic code calls only
/// those. It has no public constructor or constant and is typed by its model:
/// `#[morm::hooks]` and `#[model]` build it, and another model's can't be
/// copied in.
pub struct Overrides<M: ?Sized> {
    hooks: u16,
    model: PhantomData<fn(&M)>,
}

impl<M: ?Sized> Overrides<M> {
    /// Whether the impl overrides `hook`.
    pub const fn has(&self, hook: Hook) -> bool {
        self.hooks & (1 << hook as u16) != 0
    }
}

impl<M: ?Sized> Clone for Overrides<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: ?Sized> Copy for Overrides<M> {}

impl<M: ?Sized> fmt::Debug for Overrides<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = f.debug_set();
        for hook in Hook::ALL {
            if self.has(hook) {
                list.entry(&hook);
            }
        }
        list.finish()
    }
}

/// `morm::__private::overrides(&[Hook::PreInsert, ..])`: how the macros build
/// [`Overrides`]. Not public API.
pub const fn overrides<M: ?Sized>(hooks: &[Hook]) -> Overrides<M> {
    let mut bits = 0u16;
    let mut i = 0;
    while i < hooks.len() {
        bits |= 1 << hooks[i] as u16;
        i += 1;
    }
    Overrides {
        hooks: bits,
        model: PhantomData,
    }
}

/// One hook of [`Hooks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hook {
    /// [`Hooks::validate`].
    Validate,
    /// [`Hooks::pre_insert`].
    PreInsert,
    /// [`Hooks::post_insert`].
    PostInsert,
    /// [`Hooks::validate_changes`].
    ValidateChanges,
    /// [`Hooks::pre_update`].
    PreUpdate,
    /// [`Hooks::post_update`].
    PostUpdate,
    /// [`Hooks::pre_delete`].
    PreDelete,
    /// [`Hooks::post_delete`].
    PostDelete,
    /// [`Hooks::after_commit`].
    AfterCommit,
}

impl Hook {
    /// Every hook, in declaration order.
    pub const ALL: [Hook; 9] = [
        Hook::Validate,
        Hook::PreInsert,
        Hook::PostInsert,
        Hook::ValidateChanges,
        Hook::PreUpdate,
        Hook::PostUpdate,
        Hook::PreDelete,
        Hook::PostDelete,
        Hook::AfterCommit,
    ];
}

/// A model's hooks. Every hook has an empty default body, so an empty
/// `impl Hooks` compiles away.
///
/// `#[model]` emits an empty impl for every model, unless the model says
/// `#[model(hooks)]`; then `#[morm::hooks]` on your impl writes `OVERRIDES`,
/// which has no default, so an impl without the attribute doesn't compile.
/// Write each hook as an `fn` (or `async fn`) in that impl, not through a
/// macro. Update and delete hooks get only what the statement contains.
///
/// The model's rules and `clean` (`morm::__private::Rules`, which `#[model]`
/// implements for every model) are a supertrait, so generic code reaches
/// them through `M: Hooks`.
pub trait Hooks: Model + crate::rules::Rules {
    /// Which hooks this impl overrides.
    const OVERRIDES: Overrides<Self>;

    /// Checks a row before it's inserted.
    fn validate(&self) -> Result<()> {
        Ok(())
    }

    /// Runs before rows are inserted, and may change them.
    fn pre_insert(rows: &mut [Self], db: &impl Conn) -> impl Future<Output = Result<()>> + Send {
        let _ = (rows, db);
        async { Ok(()) }
    }

    /// Runs after rows are inserted.
    fn post_insert(rows: &[Self], db: &impl Conn) -> impl Future<Output = Result<()>> + Send {
        let _ = (rows, db);
        async { Ok(()) }
    }

    /// Checks an update's changes.
    fn validate_changes(changes: &Changes<Self>) -> Result<()> {
        let _ = changes;
        Ok(())
    }

    /// Runs before an update, and may change what it sets.
    fn pre_update(
        changes: &mut Changes<Self>,
        target: &Target<Self>,
        db: &impl Conn,
    ) -> impl Future<Output = Result<()>> + Send {
        let _ = (changes, target, db);
        async { Ok(()) }
    }

    /// Runs after an update, with the number of rows it changed.
    fn post_update(
        changes: &Changes<Self>,
        target: &Target<Self>,
        affected: u64,
        db: &impl Conn,
    ) -> impl Future<Output = Result<()>> + Send {
        let _ = (changes, target, affected, db);
        async { Ok(()) }
    }

    /// Runs before a delete.
    fn pre_delete(
        target: &Target<Self>,
        db: &impl Conn,
    ) -> impl Future<Output = Result<()>> + Send {
        let _ = (target, db);
        async { Ok(()) }
    }

    /// Runs after a delete, with the number of rows it removed.
    fn post_delete(
        target: &Target<Self>,
        affected: u64,
        db: &impl Conn,
    ) -> impl Future<Output = Result<()>> + Send {
        let _ = (target, affected, db);
        async { Ok(()) }
    }

    /// Runs after the transaction holding the write commits.
    fn after_commit(event: Committed<Self>) -> impl Future<Output = Result<()>> + Send {
        let _ = event;
        async { Ok(()) }
    }
}

/// The rows an update or delete targets.
pub enum Target<M: Model> {
    /// The row with this key.
    Id(M::Pk),
    /// The rows with these keys.
    Ids(Vec<M::Pk>),
    /// The rows a condition matches.
    Filter(Condition<M>),
    /// Every row.
    All,
}

impl<M: Model> fmt::Debug for Target<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Keys and values are parameters, which may be secrets.
        match self {
            Target::Id(_) => f.write_str("Id(..)"),
            Target::Ids(ids) => write!(f, "Ids({} keys)", ids.len()),
            Target::Filter(c) => f.debug_tuple("Filter").field(c).finish(),
            Target::All => f.write_str("All"),
        }
    }
}

/// How an update sets one field.
#[derive(Debug)]
pub enum Change<'a, T> {
    /// To this value.
    Value(&'a T),
    /// From an SQL expression.
    Expr,
}

/// The changes an update carries: each field it sets, to a value or from an
/// SQL expression, in the order they were set.
pub struct Changes<M: Model> {
    items: Vec<ChangeItem>,
    model: PhantomData<fn() -> M>,
}

struct ChangeItem {
    column: &'static str,
    cast: &'static str,
    carrier: &'static Type,
    // None: set from an SQL expression.
    value: Option<Box<dyn OwnedArg>>,
}

impl<M: Model> Changes<M> {
    /// No changes.
    pub const fn new() -> Self {
        Changes {
            items: Vec::new(),
            model: PhantomData,
        }
    }

    /// Sets `column` to `value`, replacing an earlier change to it. The value
    /// must fit the field and be a registered value type that converts to the
    /// field's type with `Into`, or a reference to one, copied or cloned: an
    /// `i32` or an `&i32` for an `i64` field, and `None`, `Some(v)`, `v` or
    /// `&v` for an `Option` field. It's kept as the field's own type, which
    /// [`get`](Changes::get) returns (owner decisions, "Step 03's S3-2",
    /// "Step 03's question 15" and "Step 03's question 16"; see
    /// [`field_value!`](crate::field_value)).
    pub fn set<T, C, V>(&mut self, column: Column<M, T, C>, value: V)
    where
        T: Fits<T> + Send + 'static,
        C: cap::Set,
        V: Fits<T> + IntoField<T>,
    {
        self.put(
            column.name(),
            column.cast(),
            column.carrier(),
            Some(Box::new(Owned::<T, T>::new(value.into_field()))),
        );
    }

    /// Records that `column` is set from an SQL expression, replacing an
    /// earlier change to it. The expression itself stays with the statement.
    pub fn set_expr<T, C: cap::SetExpr>(&mut self, column: Column<M, T, C>) {
        self.put(column.name(), column.cast(), column.carrier(), None);
    }

    /// How `column` is changed, or `None` when it isn't.
    pub fn get<T: 'static, C>(&self, column: Column<M, T, C>) -> Option<Change<'_, T>> {
        let item = self.items.iter().find(|i| i.column == column.name())?;
        Some(match &item.value {
            None => Change::Expr,
            Some(v) => {
                let v = v.value();
                debug_assert_eq!(v.type_id(), TypeId::of::<T>());
                Change::Value(v.downcast_ref::<T>()?)
            }
        })
    }

    /// Whether `column` is changed.
    pub fn contains<T, C>(&self, column: Column<M, T, C>) -> bool {
        self.items.iter().any(|i| i.column == column.name())
    }

    /// Stops changing `column`, returning whether it was changed.
    pub fn remove<T, C>(&mut self, column: Column<M, T, C>) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.column != column.name());
        self.items.len() != before
    }

    /// The names of the columns changed, in the order they were set.
    pub fn columns(&self) -> impl ExactSizeIterator<Item = &'static str> + '_ {
        self.items.iter().map(|i| i.column)
    }

    /// How many columns are changed.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether no column is changed.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Each change as the update statement binds it: the column, its cast and
    /// carrier, and the value, or `None` for an expression.
    #[doc(hidden)]
    pub fn items(
        &self,
    ) -> impl ExactSizeIterator<
        Item = (
            &'static str,
            &'static str,
            &'static Type,
            Option<&dyn OwnedArg>,
        ),
    > + '_ {
        self.items
            .iter()
            .map(|i| (i.column, i.cast, i.carrier, i.value.as_deref()))
    }

    fn put(
        &mut self,
        column: &'static str,
        cast: &'static str,
        carrier: &'static Type,
        value: Option<Box<dyn OwnedArg>>,
    ) {
        let item = ChangeItem {
            column,
            cast,
            carrier,
            value,
        };
        match self.items.iter_mut().find(|i| i.column == column) {
            Some(old) => *old = item,
            None => self.items.push(item),
        }
    }
}

impl<M: Model> Default for Changes<M> {
    fn default() -> Self {
        Changes::new()
    }
}

impl<M: Model> fmt::Debug for Changes<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Values are parameters, which may be secrets: only columns show.
        f.debug_list()
            .entries(self.items.iter().map(|i| {
                (
                    i.column,
                    if i.value.is_some() {
                        "value"
                    } else {
                        "expression"
                    },
                )
            }))
            .finish()
    }
}

/// The `by`/`any` filter builder: a condition on model `M`'s columns, each
/// clause bound through its field, all of them joined by `AND`. Reads,
/// updates and deletes take it, and a [`Target::Filter`] holds it.
pub struct Condition<M: Model> {
    clauses: Vec<Clause>,
    // A `.by` value was a List, which `check` refuses.
    list: bool,
    model: PhantomData<fn() -> M>,
}

struct Clause {
    column: &'static str,
    cast: &'static str,
    carrier: &'static Type,
    any: bool,
    value: Box<dyn OwnedArg>,
}

impl<M: Model> Condition<M> {
    /// A condition every row matches.
    pub const fn new() -> Self {
        Condition {
            clauses: Vec::new(),
            list: false,
            model: PhantomData,
        }
    }

    /// Adds `column = value`. `value` is one value: a
    /// [`List`](crate::List) compiles here, but the statement that runs the
    /// condition refuses it with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) before
    /// anything is sent; [`any`](Condition::any) takes a list.
    pub fn by<T, C, V>(mut self, column: Column<M, T, C>, value: V) -> Self
    where
        T: 'static,
        C: cap::By,
        V: Fits<T> + Send + 'static,
    {
        self.list |= value.is_list();
        self.clauses.push(Clause {
            column: column.name(),
            cast: column.cast(),
            carrier: column.carrier(),
            any: false,
            value: Box::new(Owned::<T, V>::new(value)),
        });
        self
    }

    /// Adds `column = ANY(values)`.
    pub fn any<T, C, V>(mut self, column: Column<M, T, C>, values: V) -> Self
    where
        T: 'static,
        C: cap::By,
        V: FitsList<T> + Send + 'static,
    {
        self.clauses.push(Clause {
            column: column.name(),
            cast: column.cast_list(),
            carrier: column.list_carrier(),
            any: true,
            value: Box::new(OwnedList::<T, V>::new(values)),
        });
        self
    }

    /// Whether the condition has no clause, so every row matches.
    pub fn is_empty(&self) -> bool {
        self.clauses.is_empty()
    }

    /// What every statement that renders a condition calls first: refuses a
    /// [`List`](crate::List) given to [`by`](Condition::by) with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) naming `by`
    /// (owner decision, "Step 03's question 13"). Not public API.
    #[doc(hidden)]
    pub fn check(&self) -> Result<()> {
        crate::query::one_value("by", self.list)
    }

    /// Each clause as a statement binds it: the column, its cast and carrier,
    /// whether it's an `ANY` over a list, and the value.
    #[doc(hidden)]
    pub fn clauses(
        &self,
    ) -> impl ExactSizeIterator<
        Item = (
            &'static str,
            &'static str,
            &'static Type,
            bool,
            &dyn OwnedArg,
        ),
    > + '_ {
        self.clauses
            .iter()
            .map(|c| (c.column, c.cast, c.carrier, c.any, &*c.value))
    }
}

impl<M: Model> Default for Condition<M> {
    fn default() -> Self {
        Condition::new()
    }
}

impl<M: Model> fmt::Debug for Condition<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Values are parameters, which may be secrets: only columns show.
        f.debug_list()
            .entries(
                self.clauses
                    .iter()
                    .map(|c| (c.column, if c.any { "any" } else { "=" })),
            )
            .finish()
    }
}

/// What committed, given to [`Hooks::after_commit`].
pub enum Committed<M: Model> {
    /// These rows were inserted.
    Inserted(Vec<M>),
    /// Rows were copied in.
    Copied {
        /// How many.
        count: u64,
    },
    /// An update.
    Updated {
        /// What it set.
        changes: Changes<M>,
        /// The rows it targeted.
        target: Target<M>,
    },
    /// An upsert of many rows.
    Upserted {
        /// How many were inserted.
        inserted: u64,
        /// How many were updated.
        updated: u64,
    },
    /// A delete.
    Deleted {
        /// The rows it targeted.
        target: Target<M>,
    },
}

/// What `db.upsert` did to its row; `db.upsert_many` returns counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Upserted {
    /// The row was inserted.
    Inserted,
    /// The existing row was updated.
    Updated,
    /// The existing row was left as it was.
    Unchanged,
}
