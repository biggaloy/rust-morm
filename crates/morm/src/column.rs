//! `Product::F.<field>`: one typed column, and the unique keys upserts target.

use std::fmt;
use std::marker::PhantomData;

use tokio_postgres::types::Type;

// Covariant, and Send and Sync whatever M, T and Cap are.
type Marker<M, T, Cap> = PhantomData<fn() -> (M, T, Cap)>;

/// One column of model `M`, whose field has type `T`.
///
/// `Cap` is a zero-sized marker type `#[model]` generates for this one column,
/// so every column is its own type. The capability traits in [`cap`],
/// implemented on the marker, say which builder calls the column takes, and a
/// column that refuses `.set()`, `.by()` or `set_expr` simply lacks the trait.
///
/// The column's typing is constants with `const fn` accessors, so `sql!` can
/// join them into its text at compile time: `cast` and `cast_list`, the
/// column's type with no length, precision or scale and then with `[]`; and
/// `carrier` and `list_carrier`, the built-in types a parameter bound through
/// the column is declared and encoded as.
pub struct Column<M, T, Cap> {
    name: &'static str,
    cast: &'static str,
    cast_list: &'static str,
    carrier: &'static Type,
    list_carrier: &'static Type,
    marker: Marker<M, T, Cap>,
}

impl<M, T, Cap> Column<M, T, Cap> {
    /// The column `#[model]` writes into `M::F`. In a `const` initializer,
    /// `&Type::INT4` and the like live for `'static`.
    #[doc(hidden)]
    pub const fn new(
        name: &'static str,
        cast: &'static str,
        cast_list: &'static str,
        carrier: &'static Type,
        list_carrier: &'static Type,
    ) -> Self {
        Column {
            name,
            cast,
            cast_list,
            carrier,
            list_carrier,
            marker: PhantomData,
        }
    }

    /// The column's name, unquoted.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The cast a value bound through this column gets, such as `bpchar` for
    /// `char(5)`, quoted as morm's DDL quotes it.
    pub const fn cast(&self) -> &'static str {
        self.cast
    }

    /// The cast a list bound through this column gets: `cast` with `[]`.
    pub const fn cast_list(&self) -> &'static str {
        self.cast_list
    }

    /// The built-in type a value bound through this column is declared and
    /// encoded as.
    pub const fn carrier(&self) -> &'static Type {
        self.carrier
    }

    /// The built-in type a list bound through this column is declared and
    /// encoded as.
    pub const fn list_carrier(&self) -> &'static Type {
        self.list_carrier
    }
}

impl<M, T, Cap> Clone for Column<M, T, Cap> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M, T, Cap> Copy for Column<M, T, Cap> {}

impl<M, T, Cap> fmt::Debug for Column<M, T, Cap> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Column")
            .field("name", &self.name)
            .field("cast", &self.cast)
            .field("cast_list", &self.cast_list)
            .field("carrier", self.carrier)
            .field("list_carrier", self.list_carrier)
            .finish()
    }
}

/// The capability traits a column's marker type implements. A column whose
/// marker lacks one is refused at compile time by the call that needs it.
pub mod cap {
    /// The column can be written by `.set()`.
    #[diagnostic::on_unimplemented(
        message = "this column can't be written with `.set()`",
        label = "`{Self}` doesn't allow `.set()`"
    )]
    pub trait Set {}

    /// The column can be filtered on by `.by()` and `.any()`.
    #[diagnostic::on_unimplemented(
        message = "this column can't be filtered on with `.by()` or `.any()`",
        label = "`{Self}` doesn't allow `.by()`"
    )]
    pub trait By {}

    /// The column can be written from an SQL expression by `set_expr`.
    #[diagnostic::on_unimplemented(
        message = "this column can't be written with `set_expr`",
        label = "`{Self}` doesn't allow `set_expr`"
    )]
    pub trait SetExpr {}
}

/// A unique key of `M`, which an upsert can name as its conflict target.
/// Implemented for a unique column's [`Column`] type, and for [`Key`]`<M, K>`,
/// one per expression, partial or composite key (`M::UK.<name>`).
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a unique key of `{M}`",
    note = "declare the column unique on the model, or name a key from `{M}::UK`"
)]
pub trait UniqueKey<M> {
    /// The conflict target as SQL, such as `("code")`,
    /// `("tenant", "code")` or `("code") WHERE "deleted" = false`.
    const CONFLICT: &'static str;
}

/// One unique key of `M` that isn't a single column, with `K` a marker type
/// `#[model]` generates for it.
pub struct Key<M, K>(PhantomData<fn() -> (M, K)>);

impl<M, K> Key<M, K> {
    /// The key `#[model]` writes into `M::UK`.
    #[doc(hidden)]
    pub const fn new() -> Self {
        Key(PhantomData)
    }
}

impl<M, K> Default for Key<M, K> {
    fn default() -> Self {
        Key::new()
    }
}

impl<M, K> Clone for Key<M, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M, K> Copy for Key<M, K> {}

impl<M, K> fmt::Debug for Key<M, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key")
    }
}
