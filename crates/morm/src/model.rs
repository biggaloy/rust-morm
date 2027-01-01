//! `Model`, implemented by `#[model]` and `#[view]`, and what it names.

use std::fmt;
use std::marker::PhantomData;

use tokio_postgres::Row;
use tokio_postgres::types::Type;

use crate::Result;
use crate::groups::MaskBits;

/// A table's row type, or a view's.
pub trait Model: Sized + Send + Sync + 'static {
    /// The primary key: one value, a tuple for a composite key, or `()` for a
    /// model with no primary key.
    type Pk: PkValue;
    /// The app's global group mask, from `morm::groups!`, or `()` when the
    /// model names no global group.
    type Global: MaskBits;
    /// The model's scoped group mask, or `()` when it has none.
    type Scoped: MaskBits;
    /// The table's name, quoted and schema-qualified as morm's SQL writes it.
    const TABLE: &'static str;
    /// The column list `from_row` reads, in field order, with each column's
    /// read cast (`SqlType::READ_AS`) written in.
    const SELECT: &'static str;
    /// Reads a row whose columns are in `SELECT`'s order, by position.
    fn from_row(row: &Row) -> Result<Self>;
    /// Reads a row by column name, whatever the columns' order.
    fn from_row_named(row: &Row) -> Result<Self>;
    /// Reads a row whose column types changed: each field through the decoder
    /// the statement chose once, from the column's real type, when it was
    /// prepared.
    fn from_row_as(row: &Row, decoders: &Decoders<Self>) -> Result<Self>;
    /// Each unique constraint's and unique index's name, the primary key's
    /// included, with its fields, none for an expression: `#[model]` writes
    /// it in every build, and a write maps a `23505` to `Error::Unique`'s
    /// field through it (R-0434). Not public API.
    #[doc(hidden)]
    const __UNIQUES: &'static [(&'static str, &'static [&'static str])] = &[];
    /// Each read column's type that reaches the driver as it is, as a cast:
    /// its column type when it has no read cast, else `""`. Behind a pooler
    /// with the caches off a read is refused when one isn't built in, and
    /// takes one round trip otherwise (R-0716, R-1314). `#[model]` and
    /// `#[view]` write `Some`; `None`, for a model written by hand, has the
    /// read described and run in a transaction there, as raw SQL is. Not
    /// public API.
    #[doc(hidden)]
    const __LOOKUPS: Option<&'static [&'static str]> = None;
    /// The statement's choice of decoders (R-1309), made once from the
    /// columns a statement's row description gives: `None` when every
    /// column has the type this binary was built against, so its rows read
    /// through [`from_row`](Model::from_row), and otherwise one slot per read
    /// field, for [`from_row_as`](Model::from_row_as). `#[model]` and
    /// `#[view]` write it; a model written by hand reads through `from_row`.
    /// Not public API.
    #[doc(hidden)]
    fn __decoders(columns: &[tokio_postgres::Column]) -> Option<Decoders<Self>> {
        let _ = columns;
        None
    }
    /// The same choice for a row read by column name (`SELECT *`, `raw`,
    /// `sql`), whose columns may be in any order or more numerous: each
    /// field's column found by name. `None` when each found column has the
    /// type this binary was built against, or a field's column is missing,
    /// so its rows read through [`from_row_named`](Model::from_row_named),
    /// which names a missing one; otherwise one slot per read field at its
    /// column's position, for [`from_row_as`](Model::from_row_as). `#[model]`
    /// and `#[view]` write it. Not public API.
    #[doc(hidden)]
    fn __decoders_named(columns: &[tokio_postgres::Column]) -> Option<Decoders<Self>> {
        let _ = columns;
        None
    }
}

/// A model with a primary key. Models with none don't implement it, so calls
/// that need a key don't compile for them.
pub trait HasPk: Model {
    /// Reads one row by primary key, each key column bound `($n::cast)` in
    /// key order: what `get` runs. `#[model]` and `#[view]` write it. Not
    /// public API.
    #[doc(hidden)]
    const __GET: &'static str;
    /// Each key column's carrier, in key order, as the key's values are
    /// declared and encoded. Not public API.
    #[doc(hidden)]
    const __KEY: &'static [&'static Type];
}

/// A primary key's value: one parameter type, a tuple of them for a composite
/// key, or `()` for a model with no primary key. Each scalar type that can be a
/// key implements it beside its `SqlType`.
pub trait PkValue: Send + Sync + 'static {}

impl PkValue for () {}

macro_rules! pk_tuples {
    ($($name:ident)+) => {
        impl<$($name: PkValue),+> PkValue for ($($name,)+) {}
    };
}

pk_tuples!(A B);
pk_tuples!(A B C);
pk_tuples!(A B C D);
pk_tuples!(A B C D E);
pk_tuples!(A B C D E F);
pk_tuples!(A B C D E F G);
pk_tuples!(A B C D E F G H);
pk_tuples!(A B C D E F G H I);
pk_tuples!(A B C D E F G H I J);
pk_tuples!(A B C D E F G H I J K);
pk_tuples!(A B C D E F G H I J K L);

/// One statement's choice of decoders: for each field, in field order, its
/// column's position and real type, kept with the statement in its cache entry.
pub struct Decoders<M: Model> {
    slots: Box<[DecodeSlot]>,
    model: PhantomData<fn() -> M>,
}

/// Where one field is read from, and as what type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeSlot {
    /// The column's position in the row.
    pub column: usize,
    /// The column's real type, as the statement's description gave it.
    pub ty: Type,
}

impl<M: Model> Decoders<M> {
    /// The choice for a statement, one slot per field in field order. The
    /// statement cache builds it when it prepares the statement.
    #[doc(hidden)]
    pub fn from_slots(slots: Box<[DecodeSlot]>) -> Self {
        Decoders {
            slots,
            model: PhantomData,
        }
    }

    /// The slot for field number `field`, in field order.
    pub fn slot(&self, field: usize) -> &DecodeSlot {
        &self.slots[field]
    }

    /// The slots, one per field in field order.
    pub fn slots(&self) -> &[DecodeSlot] {
        &self.slots
    }
}

impl<M: Model> fmt::Debug for Decoders<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoders")
            .field("model", &std::any::type_name::<M>())
            .field("slots", &self.slots)
            .finish()
    }
}
