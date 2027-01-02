//! Step 15: every way of reading (R-0335 to R-0401, R-1222, R-1309).
//!
//! A read's SQL is put together once per shape and kept in a small
//! process-wide map ([`TEXTS`]), keyed by what decides its text: the model,
//! each column's and fragment's `&'static str`, each value's cast, the
//! ending and the sort. The key is a handful of words on the stack, so a
//! repeated shape allocates nothing to find its text (R-0338, R-0391). The
//! values stay where the caller put them: each builder call adds one typed
//! part to a chain ([`Then`]), and the ending borrows each value from it into
//! [`Args`], an array on the stack, so nothing is boxed.
//!
//! The rows go through [`Conn::run`], whose sinks here read each row through
//! the statement's choice of decoders, made once when the statement is
//! prepared or, unnamed, from its first row's description (R-1309).

// Each ending returns `impl Future + Send`, as contracts.md's builders do,
// so a caller's future is Send by the signature, not by inference.
#![allow(clippy::manual_async_fn)]

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bytes::BytesMut;
use tokio_postgres::Row;
use tokio_postgres::types::{IsNull, ToSql, Type};

use crate::column::{Column, cap};
use crate::conn::{Cache, Conn, Query, RowSink};
use crate::convert::{Arg, Field, FieldList};
use crate::model::{Decoders, Model};
use crate::param::{Fits, FitsList, Param, Params};
use crate::query::one_value;
use crate::{Error, Result};

type EncodeResult = std::result::Result<IsNull, Box<dyn std::error::Error + Sync + Send>>;

// ---------------------------------------------------------------------------
// The statement's choice of decoders (R-1309).

/// A statement's choice of decoders, kept with it in its cache entry: which
/// model chose it, and `None` when every column has the type the binary was
/// built against. Cloning it clones an `Arc`. Not public API.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct Choice {
    model: Option<TypeId>,
    decoders: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Choice")
            .field("chosen", &self.model.is_some())
            .field("from_row_as", &self.decoders.is_some())
            .finish()
    }
}

/// How many choices were made, and how many statement runs read their rows
/// through `from_row` and through `from_row_as`, for morm's tests (T-0347).
pub(crate) static CHOICES: AtomicU64 = AtomicU64::new(0);
pub(crate) static NATIVE_RUNS: AtomicU64 = AtomicU64::new(0);
pub(crate) static AS_RUNS: AtomicU64 = AtomicU64::new(0);

/// One slot per column, at its position, with its real type: the choice when
/// some column's type changed. Not public API: `#[model]` calls it.
#[doc(hidden)]
pub fn decoders_of<M: Model>(columns: &[tokio_postgres::Column]) -> Decoders<M> {
    Decoders::from_slots(
        columns
            .iter()
            .enumerate()
            .map(|(column, c)| crate::model::DecodeSlot {
                column,
                ty: c.type_().clone(),
            })
            .collect(),
    )
}

/// What reads one row into one value: a model through its choice of
/// decoders, or a set of columns. Not public API.
#[doc(hidden)]
pub trait Reader: Send + Sync + Sized {
    /// What a row becomes.
    type Out: Send;
    /// A reader before its statement's choice is known.
    fn new() -> Self;
    /// The choice for a statement with these result columns.
    fn choose(columns: &[tokio_postgres::Column]) -> Choice {
        let _ = columns;
        Choice::default()
    }
    /// Takes the statement's choice; `false` when it's another reader's.
    fn chosen(&mut self, choice: &Choice) -> bool {
        let _ = choice;
        true
    }
    /// Reads one row.
    fn read(&mut self, row: &Row) -> Result<Self::Out>;
}

/// Reads rows into `M` (R-1309): through `from_row` when the statement's
/// columns have the types the binary was built against, else through
/// `from_row_as` with the statement's choice, decided once before the first
/// row.
#[doc(hidden)]
pub struct ModelRead<M: Model> {
    pub(crate) decoders: Option<Arc<Decoders<M>>>,
    // Whether this run's first row was counted, for morm's tests.
    counted: bool,
}

impl<M: Model> Reader for ModelRead<M> {
    type Out = M;

    fn new() -> Self {
        ModelRead {
            decoders: None,
            counted: false,
        }
    }

    fn choose(columns: &[tokio_postgres::Column]) -> Choice {
        CHOICES.fetch_add(1, Ordering::Relaxed);
        Choice {
            model: Some(TypeId::of::<M>()),
            decoders: M::__decoders(columns).map(|d| Arc::new(d) as Arc<dyn Any + Send + Sync>),
        }
    }

    fn chosen(&mut self, choice: &Choice) -> bool {
        if choice.model != Some(TypeId::of::<M>()) {
            return false;
        }
        self.decoders = choice
            .decoders
            .clone()
            .and_then(|d| d.downcast::<Decoders<M>>().ok());
        self.counted = false;
        true
    }

    #[inline]
    fn read(&mut self, row: &Row) -> Result<M> {
        if !self.counted {
            self.counted = true;
            let runs = if self.decoders.is_some() {
                &AS_RUNS
            } else {
                &NATIVE_RUNS
            };
            runs.fetch_add(1, Ordering::Relaxed);
        }
        match &self.decoders {
            None => M::from_row(row),
            Some(d) => M::from_row_as(row, d),
        }
    }
}

/// Reads rows into `M` by column name (R-1309, S15-5): for a row whose
/// columns may be in any order or more numerous than `M::SELECT`'s, such as
/// `SELECT *` through step 16's `raw::<M>`. Through `from_row_named` when
/// each field's column has the type the binary was built against, else
/// through `from_row_as` with each field's column found by name, decided
/// once before the first row. [`ModelRead`] serves rows in `M::SELECT`'s
/// order only.
#[doc(hidden)]
pub struct ModelReadNamed<M: Model> {
    decoders: Option<Arc<Named<M>>>,
    counted: bool,
}

/// What a [`ModelReadNamed`]'s choice is kept as, so it isn't taken for a
/// [`ModelRead`]'s.
struct Named<M: Model>(Decoders<M>);

impl<M: Model> Reader for ModelReadNamed<M> {
    type Out = M;

    fn new() -> Self {
        ModelReadNamed {
            decoders: None,
            counted: false,
        }
    }

    fn choose(columns: &[tokio_postgres::Column]) -> Choice {
        CHOICES.fetch_add(1, Ordering::Relaxed);
        Choice {
            model: Some(TypeId::of::<Self>()),
            decoders: M::__decoders_named(columns)
                .map(|d| Arc::new(Named(d)) as Arc<dyn Any + Send + Sync>),
        }
    }

    fn chosen(&mut self, choice: &Choice) -> bool {
        if choice.model != Some(TypeId::of::<Self>()) {
            return false;
        }
        self.decoders = choice
            .decoders
            .clone()
            .and_then(|d| d.downcast::<Named<M>>().ok());
        self.counted = false;
        true
    }

    #[inline]
    fn read(&mut self, row: &Row) -> Result<M> {
        if !self.counted {
            self.counted = true;
            let runs = if self.decoders.is_some() {
                &AS_RUNS
            } else {
                &NATIVE_RUNS
            };
            runs.fetch_add(1, Ordering::Relaxed);
        }
        match &self.decoders {
            None => M::from_row_named(row),
            Some(d) => M::from_row_as(row, &d.0),
        }
    }
}

/// The choice a [`ColsRead`] keeps when some column's type changed: its rows
/// read through each column's family decoder.
struct ColsAs;

/// Reads rows into a tuple of columns' values (R-0389), and chooses as
/// [`ModelRead`] does (R-1309): each column through its own decoder when the
/// statement's columns have the types the binary was built against, else
/// through its family's, decided once before the first row.
#[doc(hidden)]
pub struct ColsRead<M, S> {
    family: bool,
    counted: bool,
    shape: PhantomData<fn() -> (M, S)>,
}

impl<M: Model, S: ColumnSet<M>> Reader for ColsRead<M, S> {
    type Out = S::Row;

    fn new() -> Self {
        ColsRead {
            family: false,
            counted: false,
            shape: PhantomData,
        }
    }

    fn choose(columns: &[tokio_postgres::Column]) -> Choice {
        CHOICES.fetch_add(1, Ordering::Relaxed);
        Choice {
            model: Some(TypeId::of::<Self>()),
            decoders: (!S::accepts(columns))
                .then(|| Arc::new(ColsAs) as Arc<dyn Any + Send + Sync>),
        }
    }

    fn chosen(&mut self, choice: &Choice) -> bool {
        if choice.model != Some(TypeId::of::<Self>()) {
            return false;
        }
        self.family = choice.decoders.is_some();
        self.counted = false;
        true
    }

    #[inline]
    fn read(&mut self, row: &Row) -> Result<S::Row> {
        if !self.counted {
            self.counted = true;
            let runs = if self.family { &AS_RUNS } else { &NATIVE_RUNS };
            runs.fetch_add(1, Ordering::Relaxed);
        }
        if self.family {
            S::read_as(row)
        } else {
            S::read(row)
        }
    }
}

// ---------------------------------------------------------------------------
// The hidden traits #[model] and #[view] implement.

/// What a model or view gives the select builder, beside `Model`: its
/// default sort, and each read column's name, select-list source and read
/// cast, with a reader at an offset, for `F.alias` (R-0217). Not public API.
#[doc(hidden)]
pub trait Reads: Model {
    /// `ORDER BY ..`, or empty.
    const ORDER_BY: &'static str;
    /// Each read column, in `SELECT`'s order: its name, its source (the
    /// quoted name, or `(expr)::type` for a computed column) and its read
    /// cast (`::text`, or empty).
    const ITEMS: &'static [(&'static str, &'static str, &'static str)];
    /// Reads a row whose columns start at `at`, in `SELECT`'s order.
    fn from_row_at(row: &Row, at: usize) -> Result<Self>;
}

/// A model's borrowed form, `ProductRef<'r>` (R-0398). Not public API.
#[doc(hidden)]
pub trait Borrowed: Model {
    /// The borrowed struct.
    type Ref<'r>;
    /// Reads a row in `SELECT`'s order.
    fn ref_from_row<'r>(row: &'r Row) -> Result<Self::Ref<'r>>;
    /// Reads a row through a statement's choice.
    fn ref_from_row_as<'r>(row: &'r Row, decoders: &Decoders<Self>) -> Result<Self::Ref<'r>>;
}

/// One column's reader, on its `F` marker, for `filter_cols` (R-0389). Not
/// public API.
#[doc(hidden)]
pub trait ColumnRead<T> {
    /// The column in a select list, with its read cast.
    const ITEM: &'static str;
    /// The Rust field's name, `shipping.city` for a flattened one: what a
    /// request names in `order_by_allowed` (R-0392).
    const FIELD: &'static str;
    /// Its borrowed type: `&'r str` for a `String`, `&'r [u8]` for a `bytea`
    /// `Vec<u8>`, else the field's type.
    type Ref<'r>;
    /// Whether a result column of type `ty` is the one the field was built
    /// against, so `read` reads it (R-1309).
    fn accepts(ty: &Type) -> bool;
    /// Reads it at `at`.
    fn read(row: &Row, at: usize) -> Result<T>;
    /// Reads it borrowed at `at`.
    fn read_ref<'r>(row: &'r Row, at: usize) -> Result<Self::Ref<'r>>;
    /// Reads it at `at` from any column type in its family (R-1103).
    fn read_as(row: &Row, at: usize) -> Result<T>;
    /// Reads it borrowed at `at` from any column type in its family.
    fn read_ref_as<'r>(row: &'r Row, at: usize) -> Result<Self::Ref<'r>>;
}

/// The columns `filter_cols` reads: a tuple of 1 to 12 of `M`'s columns,
/// whose row is the tuple of their fields' types (R-0389). Every column is
/// its own type, so they can't share an array.
#[diagnostic::on_unimplemented(
    message = "`filter_cols` takes a tuple of `{M}`'s columns",
    label = "write a tuple, such as `(F.id, F.name)` or `(F.id,)`"
)]
pub trait ColumnSet<M>: Send + Sync + 'static {
    /// The row: each column's field type.
    #[doc(hidden)]
    type Row: Send;
    /// The borrowed row.
    #[doc(hidden)]
    type Ref<'r>;
    /// Each column's select item.
    #[doc(hidden)]
    fn items(&self) -> &'static [&'static str];
    /// Reads a row.
    #[doc(hidden)]
    fn read(row: &Row) -> Result<Self::Row>;
    /// Reads a row borrowed.
    #[doc(hidden)]
    fn read_ref<'r>(row: &'r Row) -> Result<Self::Ref<'r>>;
    /// Whether each of a statement's result columns has the type its field
    /// was built against (R-1309).
    #[doc(hidden)]
    fn accepts(columns: &[tokio_postgres::Column]) -> bool;
    /// Reads a row whose column types changed, each column through its
    /// family's decoder (R-1309, R-1103).
    #[doc(hidden)]
    fn read_as(row: &Row) -> Result<Self::Row>;
    /// Reads a row borrowed, the same way.
    #[doc(hidden)]
    fn read_ref_as<'r>(row: &'r Row) -> Result<Self::Ref<'r>>;
}

/// One column of a tuple, as a trait, so the items slice is a constant of
/// the tuple's type.
#[doc(hidden)]
pub trait ColumnOf<M> {
    type Value: Send;
    type Ref<'r>;
    const ITEM: &'static str;
    fn accepts(ty: &Type) -> bool;
    fn read(row: &Row, at: usize) -> Result<Self::Value>;
    fn read_ref<'r>(row: &'r Row, at: usize) -> Result<Self::Ref<'r>>;
    fn read_as(row: &Row, at: usize) -> Result<Self::Value>;
    fn read_ref_as<'r>(row: &'r Row, at: usize) -> Result<Self::Ref<'r>>;
}

impl<M, T: Send, C: ColumnRead<T>> ColumnOf<M> for Column<M, T, C> {
    type Value = T;
    type Ref<'r> = C::Ref<'r>;
    const ITEM: &'static str = C::ITEM;
    fn accepts(ty: &Type) -> bool {
        C::accepts(ty)
    }
    fn read(row: &Row, at: usize) -> Result<T> {
        C::read(row, at)
    }
    fn read_ref<'r>(row: &'r Row, at: usize) -> Result<C::Ref<'r>> {
        C::read_ref(row, at)
    }
    fn read_as(row: &Row, at: usize) -> Result<T> {
        C::read_as(row, at)
    }
    fn read_ref_as<'r>(row: &'r Row, at: usize) -> Result<C::Ref<'r>> {
        C::read_ref_as(row, at)
    }
}

/// Holds a tuple's items, a constant per tuple type.
struct Items<S>(PhantomData<S>);

macro_rules! column_sets {
    ($($c:ident $i:tt)+) => {
        impl<M: 'static, $($c: ColumnOf<M> + Send + Sync + 'static),+> Items<(M, $($c,)+)> {
            const ITEMS: &'static [&'static str] = &[$($c::ITEM),+];
        }

        impl<M: 'static, $($c: ColumnOf<M> + Send + Sync + 'static),+> ColumnSet<M> for ($($c,)+) {
            type Row = ($($c::Value,)+);
            type Ref<'r> = ($($c::Ref<'r>,)+);
            fn items(&self) -> &'static [&'static str] {
                Items::<(M, $($c,)+)>::ITEMS
            }
            fn read(row: &Row) -> Result<Self::Row> {
                Ok(($($c::read(row, $i)?,)+))
            }
            fn read_ref<'r>(row: &'r Row) -> Result<Self::Ref<'r>> {
                Ok(($($c::read_ref(row, $i)?,)+))
            }
            fn accepts(columns: &[tokio_postgres::Column]) -> bool {
                columns.len() == Items::<(M, $($c,)+)>::ITEMS.len()
                    $(&& $c::accepts(columns[$i].type_()))+
            }
            fn read_as(row: &Row) -> Result<Self::Row> {
                Ok(($($c::read_as(row, $i)?,)+))
            }
            fn read_ref_as<'r>(row: &'r Row) -> Result<Self::Ref<'r>> {
                Ok(($($c::read_ref_as(row, $i)?,)+))
            }
        }
    };
}

column_sets!(A 0);
column_sets!(A 0 B 1);
column_sets!(A 0 B 1 C 2);
column_sets!(A 0 B 1 C 2 D 3);
column_sets!(A 0 B 1 C 2 D 3 E 4);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10);
column_sets!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10 L 11);

/// The columns `order_by_allowed` may sort on: a tuple of 1 to 12 of `M`'s
/// columns (R-0392). Every column is its own type, so they can't share an
/// array.
#[diagnostic::on_unimplemented(
    message = "`order_by_allowed` takes a tuple of `{M}`'s columns",
    label = "write a tuple, such as `(F.name, F.age)` or `(F.name,)`"
)]
pub trait SortColumns<M>: Send + Sync {
    /// The column of the Rust field named `field`, if it's one of these
    /// (R-0392).
    #[doc(hidden)]
    fn find(&self, field: &str) -> Option<&'static str>;
}

macro_rules! sort_columns {
    ($($t:ident $c:ident $i:tt)+) => {
        impl<M, $($t, $c: ColumnRead<$t>),+> SortColumns<M> for ($(Column<M, $t, $c>,)+) {
            fn find(&self, field: &str) -> Option<&'static str> {
                $(if $c::FIELD == field {
                    return Some(self.$i.name());
                })+
                None
            }
        }
    };
}

sort_columns!(T0 C0 0);
sort_columns!(T0 C0 0 T1 C1 1);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6 T7 C7 7);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6 T7 C7 7 T8 C8 8);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6 T7 C7 7 T8 C8 8 T9 C9 9);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6 T7 C7 7 T8 C8 8 T9 C9 9 T10 C10 10);
sort_columns!(T0 C0 0 T1 C1 1 T2 C2 2 T3 C3 3 T4 C4 4 T5 C5 5 T6 C6 6 T7 C7 7 T8 C8 8 T9 C9 9 T10 C10 10 T11 C11 11);

// ---------------------------------------------------------------------------
// Values: borrowed into an array on the stack.

/// How many values a read keeps on the stack before the rest go to a `Vec`.
const ON_STACK: usize = 16;

/// A read's values, each borrowed from the builder that holds it, with its
/// carrier. Not public API.
#[doc(hidden)]
pub struct Args<'s> {
    stack: [Option<(&'s (dyn ToSql + Sync), Type)>; ON_STACK],
    len: usize,
    more: Vec<(&'s (dyn ToSql + Sync), Type)>,
}

impl<'s> Args<'s> {
    fn new() -> Self {
        Args {
            stack: [const { None }; ON_STACK],
            len: 0,
            more: Vec::new(),
        }
    }

    fn push(&mut self, arg: (&'s (dyn ToSql + Sync), Type)) {
        if self.len < ON_STACK {
            self.stack[self.len] = Some(arg);
            self.len += 1;
        } else {
            self.more.push(arg);
        }
    }
}

/// [`Args`]' values in order.
struct ArgsIter<'a, 's> {
    args: &'a Args<'s>,
    at: usize,
}

impl<'a> Iterator for ArgsIter<'a, '_> {
    type Item = (&'a (dyn ToSql + Sync), Type);

    fn next(&mut self) -> Option<Self::Item> {
        let at = self.at;
        let item = if at < self.args.len {
            self.args.stack[at].as_ref()
        } else {
            self.args.more.get(at - self.args.len)
        }?;
        self.at += 1;
        Some((item.0, item.1.clone()))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.args.len + self.args.more.len() - self.at;
        (n, Some(n))
    }
}

impl ExactSizeIterator for ArgsIter<'_, '_> {}

impl Params for Args<'_> {
    fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn ToSql + Sync), Type)> + Send {
        ArgsIter { args: self, at: 0 }
    }
}

/// A `get_where` value, bound through the column: `Fits<T>` encodes it as the
/// carrier it's declared as, the column's or, for a [`List`](crate::List),
/// the column's list carrier.
impl<T> ToSql for &(dyn Fits<T> + '_) {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.encode(ty, out)
    }
}

impl<T> fmt::Debug for dyn Fits<T> + '_ {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // No value: parameters are never printed.
        f.write_str("Fits")
    }
}

// ---------------------------------------------------------------------------
// The key a shape's text is kept under.

/// How many of a key's words are kept on the stack.
const KEY_WORDS: usize = 64;

/// What a [`Key`] does with each word.
enum Mode<'k> {
    /// Keeps the first [`KEY_WORDS`] words on the stack, and hashes all.
    Stack,
    /// Keeps every word, for a long key's entry: only when its text is built.
    All(&'k mut Vec<usize>),
    /// Compares each word with a kept long key's, in order.
    Compare(&'k [usize]),
}

/// What decides a read's text, as words: `&'static str`s by address and
/// length, kinds and flags as numbers. Equal keys always mean equal text. A
/// key of up to [`KEY_WORDS`] words is kept on the stack; a longer one is
/// hashed in full and compared with a kept key's words by making it again,
/// so a repeat of a long shape allocates nothing either (S15-4). Not public
/// API.
#[doc(hidden)]
pub struct Key<'k> {
    words: [usize; KEY_WORDS],
    len: usize,
    hash: u64,
    keep: bool,
    same: bool,
    mode: Mode<'k>,
}

impl<'k> Key<'k> {
    fn with(mode: Mode<'k>) -> Self {
        Key {
            words: [0; KEY_WORDS],
            len: 0,
            // FNV-1a over the words: the map compares the words too.
            hash: 0xcbf2_9ce4_8422_2325,
            keep: true,
            same: true,
            mode,
        }
    }

    fn word(&mut self, w: usize) {
        self.hash ^= w as u64;
        self.hash = self.hash.wrapping_mul(0x0100_0000_01b3);
        match &mut self.mode {
            Mode::Stack => {
                if self.len < KEY_WORDS {
                    self.words[self.len] = w;
                }
            }
            Mode::All(all) => all.push(w),
            Mode::Compare(kept) => self.same &= kept.get(self.len) == Some(&w),
        }
        self.len += 1;
    }

    fn str(&mut self, s: &'static str) {
        self.word(s.as_ptr() as usize);
        self.word(s.len());
    }

    /// Text that isn't `'static` can't be keyed: the shape is built each
    /// time.
    fn unkept(&mut self) {
        self.keep = false;
    }

    /// Whether every word is on the stack.
    fn short(&self) -> bool {
        self.len <= KEY_WORDS
    }
}

/// How many texts [`TEXTS`] keeps. A key is made only of `&'static str`
/// addresses and fixed kinds, so the number of shapes is bounded by the
/// program's code; past this many, the least recently used eighth is
/// dropped, so a working set of shapes larger than the cap still keeps its
/// most used ones (S15-4).
pub(crate) const TEXTS_MAX: usize = 4096;

/// One kept text: its key's words, and when it was last used.
struct Entry {
    words: Box<[usize]>,
    text: Arc<str>,
    used: u64,
}

/// Each key's hash, to the entries with it.
#[derive(Default)]
struct TextMap {
    by_hash: HashMap<u64, Vec<Entry>>,
    len: usize,
    clock: u64,
}

impl TextMap {
    /// Drops the least recently used eighth of the entries.
    fn evict(&mut self) {
        let mut used: Vec<u64> = self
            .by_hash
            .values()
            .flat_map(|v| v.iter().map(|e| e.used))
            .collect();
        let drop = (used.len() / 8).max(1);
        let (_, cut, _) = used.select_nth_unstable(drop - 1);
        let cut = *cut;
        self.by_hash.retain(|_, v| {
            v.retain(|e| e.used > cut);
            !v.is_empty()
        });
        self.len = self.by_hash.values().map(Vec::len).sum();
    }
}

/// Built read texts, by key (R-0338, R-0391): one short lock and an `Arc`
/// clone for a shape seen before.
struct Texts {
    map: Mutex<Option<TextMap>>,
}

static TEXTS: Texts = Texts {
    map: Mutex::new(None),
};

/// How many texts were built, for morm's tests (R-0338, R-0391).
pub(crate) static BUILT: AtomicU64 = AtomicU64::new(0);

impl Texts {
    /// The text for the key `fill` makes, built by `build` the first time.
    /// `fill` must make the same words each time it's called.
    fn get(
        &self,
        fill: impl Fn(&mut Key<'_>),
        build: impl FnOnce(&mut String) -> Result<()>,
    ) -> Result<Arc<str>> {
        let make = |build: &mut dyn FnMut(&mut String) -> Result<()>| -> Result<Arc<str>> {
            BUILT.fetch_add(1, Ordering::Relaxed);
            let mut text = String::new();
            build(&mut text)?;
            Ok(text.into())
        };
        let mut build = Some(build);
        let mut call = |out: &mut String| (build.take().expect("built once"))(out);
        let mut key = Key::with(Mode::Stack);
        fill(&mut key);
        if !key.keep {
            return make(&mut call);
        }
        // Whether a kept key's words are this key's.
        let matches = |kept: &[usize]| {
            if kept.len() != key.len {
                false
            } else if key.short() {
                *kept == key.words[..key.len]
            } else {
                let mut again = Key::with(Mode::Compare(kept));
                fill(&mut again);
                again.same && again.len == kept.len()
            }
        };
        {
            let mut guard = self.map.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(map) = guard.as_mut() {
                map.clock += 1;
                let now = map.clock;
                if let Some(found) = map
                    .by_hash
                    .get_mut(&key.hash)
                    .and_then(|v| v.iter_mut().find(|e| matches(&e.words)))
                {
                    found.used = now;
                    return Ok(Arc::clone(&found.text));
                }
            }
        }
        let text = make(&mut call)?;
        let words: Box<[usize]> = if key.short() {
            key.words[..key.len].into()
        } else {
            let mut all = Vec::with_capacity(key.len);
            fill(&mut Key::with(Mode::All(&mut all)));
            all.into()
        };
        let mut guard = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(TextMap::default);
        map.clock += 1;
        let now = map.clock;
        let entries = map.by_hash.entry(key.hash).or_default();
        // Another task may have built it meanwhile.
        if let Some(found) = entries.iter_mut().find(|e| e.words == words) {
            found.used = now;
            return Ok(Arc::clone(&found.text));
        }
        entries.push(Entry {
            words,
            text: Arc::clone(&text),
            used: now,
        });
        map.len += 1;
        if map.len > TEXTS_MAX {
            map.evict();
        }
        Ok(text)
    }
}

// ---------------------------------------------------------------------------
// Parts: what each builder call adds.

/// Writes a read's text: the next parameter's number, and whether a part was
/// written yet, so `.by` and `.any` join with `AND`.
#[doc(hidden)]
pub struct W<'o> {
    out: &'o mut String,
    next: u32,
    first: bool,
}

impl W<'_> {
    fn param(&mut self, cast: &str) {
        self.out.push_str("($");
        self.out.push_str(&self.next.to_string());
        self.next += 1;
        if !cast.is_empty() {
            self.out.push_str("::");
            self.out.push_str(cast);
        }
        self.out.push(')');
    }

    fn ident(&mut self, name: &str) {
        push_ident(self.out, name);
    }

    fn scan(&mut self, call: &'static str, fragment: &str, casts: &[&str]) -> Result<()> {
        self.next =
            morm_core::scan::scan_fragment(fragment, self.next, casts, self.out).map_err(|e| {
                Error::InvalidQuery {
                    call,
                    message: format!("the fragment can't be read: {e}").into(),
                }
            })?;
        Ok(())
    }
}

/// `name` double-quoted, each `"` in it doubled.
fn push_ident(out: &mut String, name: &str) {
    out.push('"');
    for c in name.chars() {
        if c == '"' {
            out.push('"');
        }
        out.push(c);
    }
    out.push('"');
}

/// Wraps a name known only at run time in double quotes, doubling any quote
/// inside it, so it can't break out: for `q_unchecked` and `sql_unchecked`
/// alone (R-0392). `F`'s columns are already quoted.
pub fn quote_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    push_ident(&mut out, name);
    out
}

/// One builder call's part of a read's `WHERE`. Not public API.
#[doc(hidden)]
pub trait Part: Send + Sync {
    /// Whether the chain holds no part, so the read has no `WHERE`.
    const EMPTY: bool = false;
    /// What decides its text.
    fn key(&self, k: &mut Key<'_>);
    /// Writes its text.
    fn sql(&self, w: &mut W<'_>) -> Result<()>;
    /// Borrows its values.
    fn args<'s>(&'s self, a: &mut Args<'s>);
    /// Refuses a [`List`](crate::List) where one value is bound, before
    /// anything is sent.
    fn check(&self) -> Result<()> {
        Ok(())
    }
}

impl Part for () {
    const EMPTY: bool = true;
    fn key(&self, _: &mut Key<'_>) {}
    fn sql(&self, _: &mut W<'_>) -> Result<()> {
        Ok(())
    }
    fn args<'s>(&'s self, _: &mut Args<'s>) {}
}

/// `A`, then `B`. Not public API.
#[doc(hidden)]
pub struct Then<A, B>(A, B);

impl<A: Part, B: Part> Part for Then<A, B> {
    fn key(&self, k: &mut Key<'_>) {
        self.0.key(k);
        self.1.key(k);
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        self.0.sql(w)?;
        self.1.sql(w)
    }
    fn args<'s>(&'s self, a: &mut Args<'s>) {
        self.0.args(a);
        self.1.args(a);
    }
    fn check(&self) -> Result<()> {
        self.0.check()?;
        self.1.check()
    }
}

/// `.by(column, &value)`: `"column" = ($n::cast)`, joined to a part before it
/// with `AND`. Not public API.
#[doc(hidden)]
pub struct By<'a, T, V: ?Sized> {
    call: &'static str,
    name: &'static str,
    cast: &'static str,
    value: Field<'a, T, V>,
}

impl<T, V: Fits<T> + ?Sized> Part for By<'_, T, V> {
    fn key(&self, k: &mut Key<'_>) {
        k.word(1);
        k.str(self.name);
        k.str(self.cast);
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        if !w.first {
            w.out.push_str(" AND ");
        }
        w.first = false;
        w.ident(self.name);
        w.out.push_str(" = ");
        w.param(self.cast);
        Ok(())
    }
    fn args<'s>(&'s self, a: &mut Args<'s>) {
        a.push(self.value.arg());
    }
    fn check(&self) -> Result<()> {
        one_value(self.call, Arg::is_list(&self.value))?;
        not_null(self.call, self.name, self.value.is_null())
    }
}

/// Refuses `None` given to `.by`, `get_by` or `get_all_by` before anything
/// is sent: `"col" = NULL` matches no row, so it would read nothing, silently
/// (owner decision, S15-3).
fn not_null(call: &'static str, column: &'static str, is_null: bool) -> Result<()> {
    if !is_null {
        return Ok(());
    }
    // The column as the fragment must name it, quoted as Postgres reads a
    // name in upper case or a reserved word, written as a Rust string
    // literal (S15-18).
    let quoted = quote_ident(column).replace('"', "\\\"");
    Err(Error::InvalidQuery {
        call,
        message: format!(
            "column `{column}` was given `None`, and `= NULL` matches no row: \
             read the rows where it's NULL with `select().filter().q(\"{quoted} IS NULL\", &[])`, \
             or one of them with `get_where(column, \"IS NULL\", &[])`"
        )
        .into(),
    })
}

/// `.any(column, &values)`: `"column" = ANY(($n::cast[]))`. Not public API.
#[doc(hidden)]
pub struct Any_<'a, T, V: ?Sized> {
    name: &'static str,
    cast: &'static str,
    value: FieldList<'a, T, V>,
}

impl<T, V: FitsList<T> + ?Sized> Part for Any_<'_, T, V> {
    fn key(&self, k: &mut Key<'_>) {
        k.word(2);
        k.str(self.name);
        k.str(self.cast);
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        if !w.first {
            w.out.push_str(" AND ");
        }
        w.first = false;
        w.ident(self.name);
        w.out.push_str(" = ANY(");
        w.param(self.cast);
        w.out.push(')');
        Ok(())
    }
    fn args<'s>(&'s self, a: &mut Args<'s>) {
        a.push(self.value.arg());
    }
}

/// `.qc(column, op, &value)`: `"column" op ($n::cast)`. Not public API.
#[doc(hidden)]
pub struct Qc<'a, T, V: ?Sized> {
    name: &'static str,
    op: &'static str,
    cast: &'static str,
    value: Field<'a, T, V>,
}

impl<T, V: Fits<T> + ?Sized> Part for Qc<'_, T, V> {
    fn key(&self, k: &mut Key<'_>) {
        k.word(3);
        k.str(self.name);
        k.str(self.op);
        k.str(self.cast);
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        w.first = false;
        w.ident(self.name);
        w.out.push(' ');
        w.out.push_str(self.op);
        w.out.push(' ');
        w.param(self.cast);
        Ok(())
    }
    fn args<'s>(&'s self, a: &mut Args<'s>) {
        a.push(self.value.arg());
    }
    fn check(&self) -> Result<()> {
        one_value("qc", Arg::is_list(&self.value))
    }
}

/// `.q(text, &[&v])`: a fixed fragment, its `$n`
/// renumbered and each cast to its value's own type (R-0433). Not public
/// API.
#[doc(hidden)]
pub struct Q<'a> {
    text: &'static str,
    values: &'a [&'a dyn Param],
}

impl Part for Q<'_> {
    fn key(&self, k: &mut Key<'_>) {
        k.word(4);
        k.str(self.text);
        k.word(self.values.len());
        for v in self.values {
            k.str(v.cast());
        }
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        w.first = false;
        let mut casts: [&str; ON_STACK] = [""; ON_STACK];
        if self.values.len() <= ON_STACK {
            for (c, v) in casts.iter_mut().zip(self.values) {
                *c = v.cast();
            }
            w.scan("q", self.text, &casts[..self.values.len()])
        } else {
            let casts: Vec<&str> = self.values.iter().map(|v| v.cast()).collect();
            w.scan("q", self.text, &casts)
        }
    }
    fn args<'s>(&'s self, a: &mut Args<'s>) {
        for v in self.values {
            a.push((v as &(dyn ToSql + Sync), v.carrier()));
        }
    }
}

/// `.q_unchecked(text)`: text built at run time, the visible escape hatch
/// (R-0432). Its read isn't keyed, so its text is put together each time.
/// Not public API.
#[doc(hidden)]
pub struct QUnchecked(String);

impl Part for QUnchecked {
    fn key(&self, k: &mut Key<'_>) {
        k.unkept();
    }
    fn sql(&self, w: &mut W<'_>) -> Result<()> {
        w.first = false;
        w.scan("q_unchecked", &self.0, &[])
    }
    fn args<'s>(&'s self, _: &mut Args<'s>) {}
}

// ---------------------------------------------------------------------------
// What a read selects.

/// What a list reads: every column the model or view reads (`.filter()`),
/// or a tuple of columns (`.filter_cols(..)`). Not public API.
#[doc(hidden)]
pub trait Shape<M: Model>: Send + Sync {
    /// Reads one row.
    type Reader: Reader;
    /// What decides the select list's text.
    fn key(&self, k: &mut Key<'_>);
    /// Writes the select list.
    fn list(&self, out: &mut String);
}

/// `.filter()`: every down column of `M`, as `M::SELECT` lists them (R-0388).
#[derive(Clone, Copy, Debug)]
pub struct All;

impl<M: Model> Shape<M> for All {
    type Reader = ModelRead<M>;
    fn key(&self, k: &mut Key<'_>) {
        k.str(M::SELECT);
    }
    fn list(&self, out: &mut String) {
        out.push_str(M::SELECT);
    }
}

/// `.filter_cols((..))`: only those columns (R-0389).
#[derive(Clone, Copy, Debug)]
pub struct Cols<S>(S);

impl<M: Model, S: ColumnSet<M>> Shape<M> for Cols<S> {
    type Reader = ColsRead<M, S>;
    fn key(&self, k: &mut Key<'_>) {
        let items = self.0.items();
        k.word(items.as_ptr() as usize);
        k.word(items.len());
    }
    fn list(&self, out: &mut String) {
        for (i, item) in self.0.items().iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(item);
        }
    }
}

/// A shape that has a borrowed form, for `fetch_ref` (R-0398). Not public
/// API.
#[doc(hidden)]
pub trait RefShape<M: Model>: Shape<M> {
    /// The borrowed row.
    type Ref<'r>;
    /// The statement's choice, kept with the rows.
    type Kept: Send + Sync;
    /// Reads a row borrowed, through the statement's choice.
    fn read_ref<'r>(row: &'r Row, kept: &Self::Kept) -> Result<Self::Ref<'r>>;
    /// The statement's choice its reader took.
    fn kept(reader: Self::Reader) -> Self::Kept;
}

impl<M: Borrowed> RefShape<M> for All {
    type Ref<'r> = M::Ref<'r>;
    type Kept = Option<Arc<Decoders<M>>>;
    fn read_ref<'r>(row: &'r Row, kept: &Self::Kept) -> Result<M::Ref<'r>> {
        match kept {
            None => M::ref_from_row(row),
            Some(d) => M::ref_from_row_as(row, d),
        }
    }
    fn kept(reader: ModelRead<M>) -> Self::Kept {
        reader.decoders
    }
}

impl<M: Model, S: ColumnSet<M>> RefShape<M> for Cols<S> {
    type Ref<'r> = S::Ref<'r>;
    // Whether the rows read through each column's family decoder.
    type Kept = bool;
    fn read_ref<'r>(row: &'r Row, family: &bool) -> Result<S::Ref<'r>> {
        if *family {
            S::read_ref_as(row)
        } else {
            S::read_ref(row)
        }
    }
    fn kept(reader: ColsRead<M, S>) -> bool {
        reader.family
    }
}

// ---------------------------------------------------------------------------
// Sinks.

/// Every row, read.
struct Many<R: Reader> {
    reader: R,
    out: Vec<R::Out>,
}

impl<R: Reader> RowSink for Many<R> {
    type Output = Vec<R::Out>;
    fn row(&mut self, row: Row) -> Result<()> {
        self.out.push(self.reader.read(&row)?);
        Ok(())
    }
    fn finish(self, _: u64) -> Result<Vec<R::Out>> {
        Ok(self.out)
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> Choice {
        R::choose(columns)
    }
    fn chosen(&mut self, choice: &Choice) -> bool {
        self.reader.chosen(choice)
    }
}

/// The first row, read; the rest are left unread.
struct First<R: Reader> {
    reader: R,
    out: Option<R::Out>,
}

impl<R: Reader> RowSink for First<R> {
    type Output = Option<R::Out>;
    fn row(&mut self, row: Row) -> Result<()> {
        if self.out.is_none() {
            self.out = Some(self.reader.read(&row)?);
        }
        Ok(())
    }
    fn finish(self, _: u64) -> Result<Option<R::Out>> {
        Ok(self.out)
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> Choice {
        R::choose(columns)
    }
    fn chosen(&mut self, choice: &Choice) -> bool {
        self.reader.chosen(choice)
    }
}

/// Each row, read and handed to `f` as it comes (R-0400).
struct Each<R: Reader, F> {
    reader: R,
    f: F,
}

impl<R: Reader, F: FnMut(R::Out) -> Result<()> + Send> RowSink for Each<R, F> {
    type Output = u64;
    fn row(&mut self, row: Row) -> Result<()> {
        (self.f)(self.reader.read(&row)?)
    }
    fn finish(self, rows: u64) -> Result<u64> {
        Ok(rows)
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> Choice {
        R::choose(columns)
    }
    fn chosen(&mut self, choice: &Choice) -> bool {
        self.reader.chosen(choice)
    }
}

/// Every row as Postgres sent it (R-0397).
struct Raw(Vec<Row>);

impl RowSink for Raw {
    type Output = Vec<Row>;
    fn row(&mut self, row: Row) -> Result<()> {
        self.0.push(row);
        Ok(())
    }
    fn finish(self, _: u64) -> Result<Vec<Row>> {
        Ok(self.0)
    }
}

/// A read through morm's select lists, which says so to the run path, with
/// its model's `__LOOKUPS` and table (S15-14, S15-19).
struct Typed<K> {
    sink: K,
    lookups: Option<&'static [&'static str]>,
    table: &'static str,
}

impl<K> Typed<K> {
    fn of<M: Model>(sink: K) -> Self {
        Typed {
            sink,
            lookups: M::__LOOKUPS,
            table: M::TABLE,
        }
    }
}

impl<K: RowSink> RowSink for Typed<K> {
    type Output = K::Output;
    fn row(&mut self, row: Row) -> Result<()> {
        self.sink.row(row)
    }
    fn finish(self, rows: u64) -> Result<K::Output> {
        self.sink.finish(rows)
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> Choice {
        self.sink.choose(columns)
    }
    fn chosen(&mut self, choice: &Choice) -> bool {
        self.sink.chosen(choice)
    }
    fn lookups(&self) -> Option<&'static [&'static str]> {
        self.lookups
    }
    fn table(&self) -> &'static str {
        self.table
    }
}

/// The first column of the first row, through `read`.
struct Value<T, F> {
    read: F,
    out: Option<T>,
}

impl<T: Send, F: Fn(&Row) -> Result<T> + Send> RowSink for Value<T, F> {
    type Output = Option<T>;
    fn row(&mut self, row: Row) -> Result<()> {
        if self.out.is_none() {
            self.out = Some((self.read)(&row)?);
        }
        Ok(())
    }
    fn finish(self, _: u64) -> Result<Option<T>> {
        Ok(self.out)
    }
}

/// JSON text Postgres built, a row at a time, to `f`.
struct Json<F> {
    f: F,
}

impl<F: FnMut(&[u8]) -> Result<()> + Send> RowSink for Json<F> {
    type Output = ();
    fn row(&mut self, row: Row) -> Result<()> {
        let text: &str = row.try_get(0).map_err(crate::__private::pg_error)?;
        (self.f)(text.as_bytes())
    }
    fn finish(self, _: u64) -> Result<()> {
        Ok(())
    }
}

/// Rows read borrowed: `fetch_ref`'s result (R-0398). Each row decodes as
/// it's read, borrowing its strings and bytes from the row's buffer, so
/// reading allocates nothing per field.
pub struct Refs<M: Model, S: RefShape<M>> {
    rows: Vec<Row>,
    kept: S::Kept,
    shape: PhantomData<fn() -> S>,
}

impl<M: Model, S: RefShape<M>> Refs<M, S> {
    /// How many rows there are.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Row `i`, borrowed.
    pub fn get(&self, i: usize) -> Option<Result<S::Ref<'_>>> {
        let row = self.rows.get(i)?;
        Some(S::read_ref(row, &self.kept))
    }

    /// Each row, borrowed, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Result<S::Ref<'_>>> + '_ {
        self.rows.iter().map(|row| S::read_ref(row, &self.kept))
    }
}

impl<M: Model, S: RefShape<M>> fmt::Debug for Refs<M, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Refs")
            .field("rows", &self.rows.len())
            .finish()
    }
}

// ---------------------------------------------------------------------------
// The list builder.

/// No `.limit(n)` or `.all()` yet: only `stream()` and the single-result
/// calls end the list (R-0394, R-0752).
#[derive(Clone, Copy, Debug)]
pub struct Unlimited;
/// `.limit(n)`: at most `n` rows, bound as a parameter, so every `n` shares
/// one statement (T-0083).
#[derive(Clone, Copy, Debug)]
pub struct Limited(i64);
/// `.all()`: every row, on purpose.
#[derive(Clone, Copy, Debug)]
pub struct Every;

/// A list's limit. Not public API.
#[doc(hidden)]
pub trait Limit: Send + Sync {
    /// The limit, if there is one.
    fn limit(&self) -> Option<&i64>;
    /// What decides the text.
    fn word(&self) -> usize;
}

impl Limit for Unlimited {
    fn limit(&self) -> Option<&i64> {
        None
    }
    fn word(&self) -> usize {
        0
    }
}

impl Limit for Limited {
    fn limit(&self) -> Option<&i64> {
        Some(&self.0)
    }
    fn word(&self) -> usize {
        1
    }
}

impl Limit for Every {
    fn limit(&self) -> Option<&i64> {
        None
    }
    fn word(&self) -> usize {
        2
    }
}

/// A list that may run: after `.limit(n)` or `.all()`. Not public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a list needs `.limit(n)`, `.all()` or `stream()`",
    label = "add `.limit(n)` or `.all()` before this call, or read it with `stream()`"
)]
pub trait Listable: Limit {}
impl Listable for Limited {}
impl Listable for Every {}

/// How a list is sorted.
#[derive(Clone, Copy, Debug)]
enum Order {
    None,
    /// `.order()`: the model's default sort, `ORDER BY ..` or empty.
    Default(&'static str),
    /// `.order_by_allowed(..)`: one allowed column, and whether it's
    /// descending.
    Allowed(&'static str, bool),
    /// `.order_by_allowed(..)` given a name not on its list.
    Refused,
}

/// What a read ends in, as its text differs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Rows,
    One,
    Count,
    Exists,
    Json,
    JsonRows,
}

/// The options every read takes: `.tag()` and `.custom_plan()`.
#[derive(Clone, Copy, Debug, Default)]
struct Opts {
    tag: Option<&'static str>,
    custom: bool,
}

/// `db.select::<M>().filter()` or `.filter_cols(..)`: a list or single
/// result from `M`'s table, its `WHERE` built from `.q()`, `.qc()`, `.by()`
/// and `.any()` in order, ending in one of the list or single-result calls
/// (R-0387 to R-0401).
#[must_use = "a read does nothing until it ends in a call such as `.fetch()`"]
pub struct Filter<'c, C: ?Sized, M, S, P, L> {
    conn: &'c C,
    shape: S,
    parts: P,
    limit: L,
    order: Order,
    opts: Opts,
    model: PhantomData<fn() -> M>,
}

impl<C: ?Sized, M, S: fmt::Debug, P, L: fmt::Debug> fmt::Debug for Filter<'_, C, M, S, P, L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Values are parameters, which may be secrets: none show.
        f.debug_struct("Filter")
            .field("model", &std::any::type_name::<M>())
            .field("shape", &self.shape)
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

impl<'c, C: Conn + ?Sized, M: Model> crate::query::Select<'c, C, M> {
    /// Reads every down column: all the columns this model or view may
    /// read, without hidden, write-only or `deprecated` ones (R-0388). The
    /// `WHERE` follows, from `.q()`, `.qc()`, `.by()` and `.any()`.
    pub fn filter(self) -> Filter<'c, C, M, All, (), Unlimited> {
        Filter::new(self.conn, All)
    }

    /// Reads only `columns`, a tuple of `M`'s columns, such as
    /// `(F.id, F.name)`: the rows are tuples of the columns' Rust types, so a
    /// wrong type is a compile error and a partial row can't pass for a whole
    /// `M` (R-0389).
    pub fn filter_cols<S: ColumnSet<M>>(
        self,
        columns: S,
    ) -> Filter<'c, C, M, Cols<S>, (), Unlimited> {
        Filter::new(self.conn, Cols(columns))
    }
}

impl<'c, C: Conn + ?Sized, M: Model, S> Filter<'c, C, M, S, (), Unlimited> {
    fn new(conn: &'c C, shape: S) -> Self {
        Filter {
            conn,
            shape,
            parts: (),
            limit: Unlimited,
            order: Order::None,
            opts: Opts::default(),
            model: PhantomData,
        }
    }
}

impl<'c, C: Conn + ?Sized, M: Model, S: Shape<M>, P: Part, L: Limit> Filter<'c, C, M, S, P, L> {
    fn then<N: Part>(self, part: N) -> Filter<'c, C, M, S, Then<P, N>, L> {
        Filter {
            conn: self.conn,
            shape: self.shape,
            parts: Then(self.parts, part),
            limit: self.limit,
            order: self.order,
            opts: self.opts,
            model: PhantomData,
        }
    }

    fn limited<N: Limit>(self, limit: N) -> Filter<'c, C, M, S, P, N> {
        Filter {
            conn: self.conn,
            shape: self.shape,
            parts: self.parts,
            limit,
            order: self.order,
            opts: self.opts,
            model: PhantomData,
        }
    }

    /// Appends fixed SQL text to the `WHERE` with its values, an empty slice
    /// when it has none: `.q(" AND ", &[])`. It takes only `&'static str`, so
    /// `format!`-ed input won't compile (R-0432); text built at run time goes
    /// in [`q_unchecked`](Self::q_unchecked). Each `$n` counts from `$1` in
    /// the fragment and is renumbered, and each value is free: cast to its
    /// own Rust type's SQL type (R-1222, R-0433):
    /// `.q(" AND created_at > now() - $1", &[&age])`. A value compared with a
    /// column belongs in [`qc`](Self::qc), bound through the column.
    pub fn q<'v: 'c>(
        self,
        text: &'static str,
        values: &'v [&'v dyn Param],
    ) -> Filter<'c, C, M, S, Then<P, Q<'c>>, L> {
        self.then(Q { text, values })
    }

    /// Appends SQL text built at run time: the visible escape hatch, for a
    /// name known only at run time, quoted with [`quote_ident`] (R-0432,
    /// R-0751). Never put a request's value in it; bind values with
    /// [`qc`](Self::qc) or [`q`](Self::q). Its text is put together
    /// on every call.
    pub fn q_unchecked(self, text: String) -> Filter<'c, C, M, S, Then<P, QUnchecked>, L> {
        self.then(QUnchecked(text))
    }

    /// Appends `"column" op ($n::cast)`, the value bound through the column:
    /// `.qc(F.price, "<", &max_price)` (R-1222). The value must fit the field
    /// at compile time; a [`List`](crate::List) compiles but is refused with
    /// [`Error::ListOutsideComp`] naming `qc` before anything is sent.
    pub fn qc<'v: 'c, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        op: &'static str,
        value: &'v V,
    ) -> Filter<'c, C, M, S, Then<P, Qc<'c, T, V>>, L> {
        self.then(Qc {
            name: column.name(),
            op,
            cast: column.cast(),
            value: Field::new(value, column.carrier()),
        })
    }

    /// Appends `"column" = ($n::cast)`, joined to a `.by` or `.any` before it
    /// with `AND`, the value bound through the column (R-1222). A
    /// [`List`](crate::List) is refused with [`Error::ListOutsideComp`]
    /// naming `by` before anything is sent: [`any`](Self::any) takes a list.
    pub fn by<'v: 'c, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        value: &'v V,
    ) -> Filter<'c, C, M, S, Then<P, By<'c, T, V>>, L> {
        self.then(By {
            call: "by",
            name: column.name(),
            cast: column.cast(),
            value: Field::new(value, column.carrier()),
        })
    }

    /// Appends `"column" = ANY(($n::cast[]))`, joined with `AND`, each element
    /// bound through the column.
    pub fn any<'v: 'c, T, Cap: cap::By, V: FitsList<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        values: &'v V,
    ) -> Filter<'c, C, M, S, Then<P, Any_<'c, T, V>>, L> {
        self.then(Any_ {
            name: column.name(),
            cast: column.cast_list(),
            value: FieldList::new(values, column.list_carrier()),
        })
    }

    /// Sorts by the model's default ordering, or not at all when it has
    /// none.
    pub fn order(mut self) -> Self
    where
        M: Reads,
    {
        self.order = Order::Default(M::ORDER_BY);
        self
    }

    /// Sorts by a column a request names, from `columns` alone: `"name"`
    /// sorts ascending and `"-age"` descending. A sort column can't be a
    /// parameter, so anything not on the list ends the read in
    /// [`Error::InvalidOrder`] before anything is sent (R-0392, R-0760):
    /// `.order_by_allowed(&input, (F.name, F.age))`.
    pub fn order_by_allowed(mut self, input: &str, columns: impl SortColumns<M>) -> Self {
        let (desc, name) = match input.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, input),
        };
        self.order = match columns.find(name) {
            Some(name) => Order::Allowed(name, desc),
            None => Order::Refused,
        };
        self
    }

    /// Reads at most `n` rows. `n` is a parameter, so every limit shares one
    /// statement.
    pub fn limit(self, n: i64) -> Filter<'c, C, M, S, P, Limited> {
        self.limited(Limited(n))
    }

    /// Reads every row, on purpose: a list with no limit doesn't compile
    /// otherwise (R-0394).
    pub fn all(self) -> Filter<'c, C, M, S, P, Every> {
        self.limited(Every)
    }

    /// Plans this query for its actual values, with no `SET`: for skewed
    /// data, where one customer has a million orders and most have ten
    /// (R-0393). Nothing of it is cached, so each run is parsed and planned
    /// again, and takes two round trips where a cached read takes one, or one
    /// behind a pooler with the statement caches off. The `plan_cache_mode`
    /// setting does the same for a whole pool.
    pub fn custom_plan(mut self) -> Self {
        self.opts.custom = true;
        self
    }

    /// Starts the query with the fixed comment `/* tag */`, so server logs,
    /// `auto_explain` and `pg_stat_activity` show which code ran it. A
    /// character outside letters, digits, `.`, `_`, `:` and `-` becomes `_`
    /// (R-0711).
    pub fn tag(mut self, tag: &'static str) -> Self {
        self.opts.tag = Some(tag);
        self
    }

    fn key(&self, ending: Ending, k: &mut Key<'_>) {
        k.word(ending as usize);
        k.str(M::TABLE);
        self.shape.key(k);
        self.parts.key(k);
        k.word(self.limit.word());
        match self.order {
            Order::None | Order::Refused => k.word(0),
            Order::Default(by) => {
                k.word(1);
                k.str(by);
            }
            Order::Allowed(name, desc) => {
                k.word(2 + usize::from(desc));
                k.str(name);
            }
        }
        if let Some(tag) = self.opts.tag {
            k.str(tag);
        } else {
            k.word(0);
        }
    }

    fn write(&self, ending: Ending, out: &mut String) -> Result<()>
    where
        M: Model,
    {
        if let Some(tag) = self.opts.tag {
            crate::shapes::push_tag(out, tag);
        }
        // A count under a limit is the rows the list would read, at most
        // `n` (S15-2), written `least(count(*), $n)` over the plain filtered
        // read so it keeps the uncapped count's plan: a `LIMIT` in a subquery
        // makes the generic plan guess a tenth of the rows and scan the table
        // (S15-13). The limit's parameter number is known once the filter is
        // written, so the head goes in after.
        let limited = self.limit.limit().is_some();
        let head = out.len();
        match ending {
            Ending::Count if limited => out.push_str(" FROM "),
            Ending::Count => out.push_str("SELECT count(*) FROM "),
            Ending::Exists => out.push_str("SELECT EXISTS (SELECT 1 FROM "),
            Ending::Json => out.push_str("SELECT coalesce(json_agg(t), '[]')::text FROM (SELECT "),
            Ending::JsonRows => out.push_str("SELECT row_to_json(t)::text FROM (SELECT "),
            Ending::Rows | Ending::One => out.push_str("SELECT "),
        }
        if !matches!(ending, Ending::Count | Ending::Exists) {
            self.shape.list(out);
            out.push_str(" FROM ");
        }
        out.push_str(M::TABLE);
        let mut w = W {
            out,
            next: 1,
            first: true,
        };
        if !P::EMPTY {
            w.out.push_str(" WHERE ");
            self.parts.sql(&mut w)?;
        }
        let next = w.next;
        if ending == Ending::Count && limited {
            let cap = format!("SELECT least(count(*), (${next}::int8))");
            out.insert_str(head, &cap);
            return Ok(());
        }
        if !matches!(ending, Ending::Count | Ending::Exists) {
            match self.order {
                Order::Default(by) => {
                    if !by.is_empty() {
                        out.push(' ');
                        out.push_str(by);
                    }
                }
                Order::Allowed(name, desc) => {
                    out.push_str(" ORDER BY ");
                    push_ident(out, name);
                    if desc {
                        out.push_str(" DESC");
                    }
                }
                Order::None | Order::Refused => {}
            }
        }
        // One row reads `LIMIT 1` whatever the list's limit; a list's
        // limit is a parameter, under a count and an `EXISTS` too (S15-2).
        if ending == Ending::One {
            out.push_str(" LIMIT 1");
        } else if limited {
            out.push_str(" LIMIT ($");
            out.push_str(&next.to_string());
            out.push_str("::int8)");
        }
        match ending {
            Ending::Exists => out.push(')'),
            Ending::Json | Ending::JsonRows => out.push_str(") t"),
            _ => {}
        }
        Ok(())
    }

    /// Whether the list's limit is `0`, so `fetch_one` and `fetch_opt` find
    /// no row without sending anything.
    fn limit_zero(&self) -> bool {
        self.limit.limit() == Some(&0)
    }
}

impl<'c, C: Conn + ?Sized, M: Model, S: Shape<M>, P: Part, L: Limit> Filter<'c, C, M, S, P, L> {
    /// The text for `ending` and the cache it goes through, after the
    /// checks every read makes before anything is sent.
    fn prepare(&self, ending: Ending) -> Result<(Arc<str>, Cache)> {
        self.parts.check()?;
        if matches!(self.order, Order::Refused) {
            return Err(Error::InvalidOrder);
        }
        if let Some(&n) = self.limit.limit()
            && n < 0
        {
            return Err(Error::InvalidQuery {
                call: "limit",
                message: format!("`.limit({n})`: a limit can't be negative").into(),
            });
        }
        let text = TEXTS.get(|k| self.key(ending, k), |out| self.write(ending, out))?;
        let cache = if self.opts.custom {
            Cache::None
        } else {
            Cache::Shape
        };
        Ok((text, cache))
    }

    fn args(&self, ending: Ending) -> Args<'_> {
        let mut a = Args::new();
        self.parts.args(&mut a);
        if ending != Ending::One
            && let Some(n) = self.limit.limit()
        {
            a.push((n as &(dyn ToSql + Sync), Type::INT8));
        }
        a
    }

    async fn run_with<K: RowSink>(&self, ending: Ending, sink: K) -> Result<K::Output> {
        let (text, cache) = self.prepare(ending)?;
        if ending == Ending::One && self.limit_zero() {
            return sink.finish(0);
        }
        let args = self.args(ending);
        run(self.conn, &text, &args, cache, Typed::of::<M>(sink)).await
    }

    /// Reads each row as it comes, handing it to `f`, with flat memory, for
    /// huge results: it needs no limit (R-0400). Returns how many rows there
    /// were; an error from `f` stops the read.
    pub fn stream<F>(self, f: F) -> impl Future<Output = Result<u64>> + Send
    where
        F: FnMut(<S::Reader as Reader>::Out) -> Result<()> + Send,
    {
        async move {
            let sink = Each {
                reader: S::Reader::new(),
                f,
            };
            self.run_with(Ending::Rows, sink).await
        }
    }

    /// The same JSON as [`fetch_json`](Self::fetch_json), built by Postgres,
    /// handed to `f` a row at a time with the array's brackets and commas, so
    /// memory stays flat for a large response (R-0396). It needs no limit.
    pub fn stream_json<F>(self, f: F) -> impl Future<Output = Result<()>> + Send
    where
        F: FnMut(&[u8]) -> Result<()> + Send,
    {
        async move {
            let mut f = f;
            f(b"[")?;
            let mut first = true;
            let sink = Json {
                f: |row: &[u8]| {
                    if !first {
                        f(b",")?;
                    }
                    first = false;
                    f(row)
                },
            };
            self.run_with(Ending::JsonRows, sink).await?;
            f(b"]")
        }
    }

    /// The first row, or [`Error::NotFound`] when there's none.
    pub fn fetch_one(self) -> impl Future<Output = Result<<S::Reader as Reader>::Out>> + Send {
        async move { self.fetch_opt().await?.ok_or(Error::NotFound) }
    }

    /// The first row, or `None` when there's none.
    pub fn fetch_opt(
        self,
    ) -> impl Future<Output = Result<Option<<S::Reader as Reader>::Out>>> + Send {
        async move {
            let sink = First {
                reader: S::Reader::new(),
                out: None,
            };
            self.run_with(Ending::One, sink).await
        }
    }

    /// Whether any row matches: `SELECT EXISTS (..)`.
    pub fn exists(self) -> impl Future<Output = Result<bool>> + Send {
        async move {
            let sink = Value {
                read: |row: &Row| {
                    row.try_get::<_, bool>(0)
                        .map_err(crate::__private::pg_error)
                },
                out: None,
            };
            Ok(self.run_with(Ending::Exists, sink).await?.unwrap_or(false))
        }
    }

    /// How many rows match: `SELECT count(*) ..`.
    pub fn count(self) -> impl Future<Output = Result<u64>> + Send {
        async move {
            let sink = Value {
                read: |row: &Row| row.try_get::<_, i64>(0).map_err(crate::__private::pg_error),
                out: None,
            };
            let n = self.run_with(Ending::Count, sink).await?.unwrap_or(0);
            Ok(u64::try_from(n).unwrap_or(0))
        }
    }
}

impl<'c, C: Conn + ?Sized, M: Model, S: Shape<M>, P: Part, L: Listable> Filter<'c, C, M, S, P, L> {
    /// Every row, owned: `Vec<M>` from `.filter()`, a `Vec` of tuples from
    /// `.filter_cols(..)` (R-0399).
    pub fn fetch(self) -> impl Future<Output = Result<Vec<<S::Reader as Reader>::Out>>> + Send {
        async move {
            let sink = Many {
                reader: S::Reader::new(),
                out: Vec::new(),
            };
            self.run_with(Ending::Rows, sink).await
        }
    }

    /// Every row as Postgres sent it, each column read on demand with
    /// `row.get(i)` (R-0397).
    pub fn fetch_raw(self) -> impl Future<Output = Result<Vec<Row>>> + Send {
        async move { self.run_with(Ending::Rows, Raw(Vec::new())).await }
    }

    /// The rows as a JSON array Postgres built, with no conversion in the app,
    /// for data that goes straight to a client (R-0395). Each object's keys
    /// are the columns' names.
    pub fn fetch_json(self) -> impl Future<Output = Result<Vec<u8>>> + Send {
        async move {
            let mut out = Vec::new();
            let sink = Json {
                f: |row: &[u8]| {
                    out.extend_from_slice(row);
                    Ok(())
                },
            };
            self.run_with(Ending::Json, sink).await?;
            Ok(out)
        }
    }
}

impl<'c, C: Conn + ?Sized, M: Model, S: RefShape<M>, P: Part, L: Listable>
    Filter<'c, C, M, S, P, L>
{
    /// Every row, borrowed: `ProductRef<'_>` from `.filter()`, borrowed
    /// tuples from `.filter_cols(..)`, their strings and `bytea` borrowed from
    /// the row buffers, so reading allocates nothing per field (R-0398).
    pub fn fetch_ref(self) -> impl Future<Output = Result<Refs<M, S>>> + Send {
        async move {
            let sink = KeptRows {
                rows: Vec::new(),
                reader: S::Reader::new(),
                shape: PhantomData,
            };
            self.run_with(Ending::Rows, sink).await
        }
    }
}

impl<'c, C: Conn + ?Sized, M: Model, A: ColumnOf<M> + Send + Sync + 'static, P: Part, L: Limit>
    Filter<'c, C, M, Cols<(A,)>, P, L>
{
    /// The one column of the first row, or [`Error::NotFound`] when there's
    /// none: `.filter_cols((F.price,)).qc(..).fetch_val()`.
    pub fn fetch_val(self) -> impl Future<Output = Result<A::Value>> + Send {
        async move { Ok(self.fetch_one().await?.0) }
    }
}

/// Rows kept with their reader, for `fetch_ref`.
struct KeptRows<M: Model, S: Shape<M>> {
    rows: Vec<Row>,
    reader: S::Reader,
    shape: PhantomData<fn() -> (M, S)>,
}

impl<M: Model, S: RefShape<M>> RowSink for KeptRows<M, S> {
    type Output = Refs<M, S>;
    fn row(&mut self, row: Row) -> Result<()> {
        self.rows.push(row);
        Ok(())
    }
    fn finish(self, _: u64) -> Result<Refs<M, S>> {
        Ok(Refs {
            rows: self.rows,
            kept: S::kept(self.reader),
            shape: PhantomData,
        })
    }
    fn choose(&self, columns: &[tokio_postgres::Column]) -> Choice {
        <S::Reader as Reader>::choose(columns)
    }
    fn chosen(&mut self, choice: &Choice) -> bool {
        self.reader.chosen(choice)
    }
}

/// Runs one read through the internal query entry point.
async fn run<C: Conn + ?Sized, K: RowSink>(
    conn: &C,
    text: &str,
    args: &Args<'_>,
    cache: Cache,
    sink: K,
) -> Result<K::Output> {
    conn.run(
        Query {
            text,
            params: args,
            cache,
            uncounted: false,
        },
        sink,
    )
    .await
}

// ---------------------------------------------------------------------------
// get_all_by and get_q.

/// What `get_all_by`'s calls return: a list of `M` by one column's value.
pub type ByList<'a, C, M, T, V, L> = Filter<'a, C, M, All, Then<(), By<'a, T, V>>, L>;

impl<'a, C: Conn + ?Sized, M: Model, T, Cap: cap::By, V: Fits<T> + ?Sized>
    crate::query::GetAllBy<'a, C, M, T, Cap, V>
{
    fn start(self) -> ByList<'a, C, M, T, V, Unlimited> {
        let column = self.column;
        Filter::new(self.conn, All).then(By {
            call: "get_all_by",
            name: column.name(),
            cast: column.cast(),
            value: Field::new(self.value, column.carrier()),
        })
    }

    /// Reads at most `n` rows.
    pub fn limit(self, n: i64) -> ByList<'a, C, M, T, V, Limited> {
        self.start().limit(n)
    }

    /// Reads every row, on purpose.
    pub fn all(self) -> ByList<'a, C, M, T, V, Every> {
        self.start().all()
    }

    /// Sorts by the model's default ordering.
    pub fn order(self) -> ByList<'a, C, M, T, V, Unlimited>
    where
        M: Reads,
    {
        self.start().order()
    }

    /// Sorts by a column a request names, from `columns` alone (R-0392).
    pub fn order_by_allowed(
        self,
        input: &str,
        columns: impl SortColumns<M>,
    ) -> ByList<'a, C, M, T, V, Unlimited> {
        self.start().order_by_allowed(input, columns)
    }

    /// Plans the query for its actual values (R-0393).
    pub fn custom_plan(self) -> ByList<'a, C, M, T, V, Unlimited> {
        self.start().custom_plan()
    }

    /// Starts the query with the fixed comment `/* tag */` (R-0711).
    pub fn tag(self, tag: &'static str) -> ByList<'a, C, M, T, V, Unlimited> {
        self.start().tag(tag)
    }

    /// Reads each row as it comes, handing it to `f` (R-0400).
    pub fn stream<F>(self, f: F) -> impl Future<Output = Result<u64>> + Send
    where
        F: FnMut(M) -> Result<()> + Send,
    {
        self.start().stream(f)
    }

    /// How many rows match.
    pub fn count(self) -> impl Future<Output = Result<u64>> + Send {
        self.start().count()
    }

    /// Whether any row matches.
    pub fn exists(self) -> impl Future<Output = Result<bool>> + Send {
        self.start().exists()
    }
}

/// `conn.get_q::<M>().by(..)`: the `by`/`any` builder for one row, its
/// clauses joined with `AND`, each value bound through its column (R-0335,
/// R-1222).
#[must_use = "a read does nothing until it ends in `.one()`, `.exists()` or `.count()`"]
pub struct GetBy<'c, C: ?Sized, M, P> {
    filter: Filter<'c, C, M, All, P, Unlimited>,
}

impl<C: ?Sized, M, P> fmt::Debug for GetBy<'_, C, M, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GetBy")
            .field("model", &std::any::type_name::<M>())
            .finish_non_exhaustive()
    }
}

impl<'c, C: Conn + ?Sized, M: Model> crate::query::GetQ<'c, C, M> {
    /// Adds `"column" = ($n::cast)`: `.by(F.owner_id, &1)`. A
    /// [`List`](crate::List) is refused with [`Error::ListOutsideComp`]
    /// naming `by` before anything is sent.
    pub fn by<'v: 'c, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        value: &'v V,
    ) -> GetBy<'c, C, M, Then<(), By<'c, T, V>>> {
        GetBy {
            filter: Filter::new(self.conn, All).by(column, value),
        }
    }

    /// Adds `"column" = ANY(($n::cast[]))`.
    pub fn any<'v: 'c, T, Cap: cap::By, V: FitsList<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        values: &'v V,
    ) -> GetBy<'c, C, M, Then<(), Any_<'c, T, V>>> {
        GetBy {
            filter: Filter::new(self.conn, All).any(column, values),
        }
    }
}

impl<'c, C: Conn + ?Sized, M: Model, P: Part> GetBy<'c, C, M, P> {
    /// Adds another `"column" = ($n::cast)`, with `AND`.
    pub fn by<'v: 'c, T, Cap: cap::By, V: Fits<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        value: &'v V,
    ) -> GetBy<'c, C, M, Then<P, By<'c, T, V>>> {
        GetBy {
            filter: self.filter.by(column, value),
        }
    }

    /// Adds another `"column" = ANY(($n::cast[]))`, with `AND`.
    pub fn any<'v: 'c, T, Cap: cap::By, V: FitsList<T> + ?Sized>(
        self,
        column: Column<M, T, Cap>,
        values: &'v V,
    ) -> GetBy<'c, C, M, Then<P, Any_<'c, T, V>>> {
        GetBy {
            filter: self.filter.any(column, values),
        }
    }

    /// Plans the query for its actual values (R-0393).
    pub fn custom_plan(self) -> Self {
        GetBy {
            filter: self.filter.custom_plan(),
        }
    }

    /// Starts the query with the fixed comment `/* tag */` (R-0711).
    pub fn tag(self, tag: &'static str) -> Self {
        GetBy {
            filter: self.filter.tag(tag),
        }
    }

    /// The row, or `None`; the first one when more than one matches.
    pub fn one(self) -> impl Future<Output = Result<Option<M>>> + Send {
        self.filter.fetch_opt()
    }

    /// Whether a row matches.
    pub fn exists(self) -> impl Future<Output = Result<bool>> + Send {
        self.filter.exists()
    }

    /// How many rows match.
    pub fn count(self) -> impl Future<Output = Result<u64>> + Send {
        self.filter.count()
    }
}

// ---------------------------------------------------------------------------
// get, get_by and get_where.

/// `db.get::<M>(id)`: `M`'s fixed statement by primary key, each key value
/// bound through its column.
pub(crate) async fn get<C, M, K>(conn: &C, id: K) -> Result<Option<M>>
where
    C: Conn + ?Sized,
    M: crate::model::HasPk,
    K: crate::query::KeyArg<M::Pk>,
{
    one_value("get", id.is_list())?;
    let args = id.args(M::__KEY);
    let sink = Typed::of::<M>(First {
        reader: ModelRead::<M>::new(),
        out: None,
    });
    conn.run(
        Query {
            text: M::__GET,
            params: &args,
            cache: Cache::Statement,
            uncounted: false,
        },
        sink,
    )
    .await
}

/// `db.get_by(column, &value)`: the first row whose column equals the value.
pub(crate) async fn get_by<C: Conn + ?Sized, M: Model, T, Cap, V: Fits<T> + ?Sized>(
    conn: &C,
    column: Column<M, T, Cap>,
    value: &V,
) -> Result<Option<M>> {
    one_value("get_by", value.is_list())?;
    not_null("get_by", column.name(), value.is_null())?;
    let fill = |k: &mut Key<'_>| {
        k.word(10);
        k.str(M::TABLE);
        k.str(M::SELECT);
        k.str(column.name());
        k.str(column.cast());
    };
    let text = TEXTS.get(fill, |out| {
        out.push_str("SELECT ");
        out.push_str(M::SELECT);
        out.push_str(" FROM ");
        out.push_str(M::TABLE);
        out.push_str(" WHERE ");
        push_ident(out, column.name());
        out.push_str(" = ($1::");
        out.push_str(column.cast());
        out.push_str(") LIMIT 1");
        Ok(())
    })?;
    let args = (Field::<T, V>::new(value, column.carrier()),);
    let sink = Typed::of::<M>(First {
        reader: ModelRead::<M>::new(),
        out: None,
    });
    conn.run(
        Query {
            text: &text,
            params: &args,
            cache: Cache::Shape,
            uncounted: false,
        },
        sink,
    )
    .await
}

/// `db.get_where(column, comp, values)`: the first row whose column meets
/// `comp`, each value bound through the column, a [`List`](crate::List) with
/// the column's list cast (R-1222), the text kept by model, column and the
/// comp's address (R-0338).
pub(crate) async fn get_where<C: Conn + ?Sized, M: Model, T, Cap>(
    conn: &C,
    column: Column<M, T, Cap>,
    comp: &'static str,
    values: &[&dyn Fits<T>],
) -> Result<Option<M>> {
    let fill = |k: &mut Key<'_>| {
        k.word(11);
        k.str(M::TABLE);
        k.str(M::SELECT);
        k.str(column.name());
        k.str(column.cast());
        k.str(comp);
        k.word(values.len());
        for v in values {
            k.word(usize::from(v.is_list()));
        }
    };
    let text = TEXTS.get(fill, |out| {
        out.push_str("SELECT ");
        out.push_str(M::SELECT);
        out.push_str(" FROM ");
        out.push_str(M::TABLE);
        out.push_str(" WHERE ");
        push_ident(out, column.name());
        out.push(' ');
        let casts: Vec<&str> = values
            .iter()
            .map(|v| {
                if v.is_list() {
                    column.cast_list()
                } else {
                    column.cast()
                }
            })
            .collect();
        let mut w = W {
            out,
            next: 1,
            first: false,
        };
        w.scan("get_where", comp, &casts)?;
        out.push_str(" LIMIT 1");
        Ok(())
    })?;
    let mut args = Args::new();
    for v in values {
        let carrier = if v.is_list() {
            column.list_carrier()
        } else {
            column.carrier()
        };
        args.push((v as &(dyn ToSql + Sync), carrier.clone()));
    }
    let sink = Typed::of::<M>(First {
        reader: ModelRead::<M>::new(),
        out: None,
    });
    conn.run(
        Query {
            text: &text,
            params: &args,
            cache: Cache::Shape,
            uncounted: false,
        },
        sink,
    )
    .await
}

// ---------------------------------------------------------------------------
// F.alias (R-0217).

/// A model's or view's columns under a table alias, for a JOIN that reads
/// two models in one row: `let p = Product::F.alias("p");`. Its
/// [`columns`](Alias::columns) list each column as `"p"."id" AS "p.id"`, and
/// [`read`](Alias::read) finds the first of them by that prefix and decodes
/// the model from there, so two models in one row each read their own.
pub struct Alias<M> {
    prefix: &'static str,
    model: PhantomData<fn() -> M>,
}

impl<M> Clone for Alias<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for Alias<M> {}

impl<M> fmt::Debug for Alias<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Alias")
            .field("model", &std::any::type_name::<M>())
            .field("prefix", &self.prefix)
            .finish()
    }
}

impl<M> Alias<M> {
    /// What `F.alias(prefix)` returns. Not public API.
    #[doc(hidden)]
    pub const fn new(prefix: &'static str) -> Self {
        Alias {
            prefix,
            model: PhantomData,
        }
    }

    /// The alias.
    pub const fn prefix(&self) -> &'static str {
        self.prefix
    }
}

impl<M: Reads> Alias<M> {
    /// The table under the alias, for `FROM` or `JOIN`:
    /// `"public"."products" AS "p"`.
    pub fn table(&self) -> Arc<str> {
        let fill = |k: &mut Key<'_>| {
            k.word(20);
            k.str(M::TABLE);
            k.str(self.prefix);
        };
        TEXTS
            .get(fill, |out| {
                out.push_str(M::TABLE);
                out.push_str(" AS ");
                push_ident(out, self.prefix);
                Ok(())
            })
            .expect("no fragment to read")
    }

    /// The model's columns under the alias, each named `<prefix>.<column>`:
    /// `"p"."id" AS "p.id", "p"."name" AS "p.name"`. A computed column's
    /// expression is written as the model writes it.
    pub fn columns(&self) -> Arc<str> {
        let fill = |k: &mut Key<'_>| {
            k.word(21);
            k.str(M::TABLE);
            k.word(M::ITEMS.as_ptr() as usize);
            k.str(self.prefix);
        };
        TEXTS
            .get(fill, |out| {
                for (i, (name, source, cast)) in M::ITEMS.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    if source.starts_with('"') {
                        push_ident(out, self.prefix);
                        out.push('.');
                    }
                    out.push_str(source);
                    out.push_str(cast);
                    out.push_str(" AS ");
                    out.push('"');
                    for c in self.prefix.chars().chain(['.']).chain(name.chars()) {
                        if c == '"' {
                            out.push('"');
                        }
                        out.push(c);
                    }
                    out.push('"');
                }
                Ok(())
            })
            .expect("no fragment to read")
    }

    /// Reads the model from `row`, from the first column named
    /// `<prefix>.<first column>` on, as [`columns`](Alias::columns) names
    /// them. A row without that column is `Error::InvalidQuery` naming it.
    pub fn read(&self, row: &Row) -> Result<M> {
        let Some((first, _, _)) = M::ITEMS.first() else {
            return M::from_row_at(row, 0);
        };
        let at = row.columns().iter().position(|c| {
            c.name()
                .strip_prefix(self.prefix)
                .and_then(|rest| rest.strip_prefix('.'))
                == Some(*first)
        });
        match at {
            Some(at) => M::from_row_at(row, at),
            None => Err(Error::InvalidQuery {
                call: "alias.read",
                message: format!(
                    "the row has no column `{}.{first}`: select `{}`'s `alias(\"{}\").columns()`",
                    self.prefix,
                    std::any::type_name::<M>(),
                    self.prefix
                )
                .into(),
            }),
        }
    }
}

/// For morm's tests: how many choices of decoders were made, how many
/// statement runs read their rows through `from_row` and through
/// `from_row_as` (T-0347), and how many read texts were built (R-0338,
/// R-0391).
#[doc(hidden)]
pub fn counters() -> (u64, u64, u64, u64) {
    (
        CHOICES.load(Ordering::Relaxed),
        NATIVE_RUNS.load(Ordering::Relaxed),
        AS_RUNS.load(Ordering::Relaxed),
        BUILT.load(Ordering::Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0392
    #[test]
    fn quote_ident_wraps_a_name_so_it_cant_break_out() {
        assert_eq!(quote_ident("name"), "\"name\"");
        assert_eq!(quote_ident("a\"b"), "\"a\"\"b\"");
        assert_eq!(
            quote_ident("x\"; DROP TABLE t; --"),
            "\"x\"\"; DROP TABLE t; --\""
        );
    }

    /// The text for a key of `words`, and whether it was built.
    fn text_of(words: &[usize]) -> (Arc<str>, bool) {
        let mut built = false;
        let text = TEXTS
            .get(
                |k| {
                    for w in words {
                        k.word(*w);
                    }
                },
                |o| {
                    built = true;
                    o.push('t');
                    Ok(())
                },
            )
            .unwrap();
        (text, built)
    }

    // covers: R-0338, R-0391
    #[test]
    fn a_shape_seen_before_reuses_its_text() {
        let (a, built) = text_of(&[0x5eed_0001, 7]);
        assert!(built);
        let (b, built) = text_of(&[0x5eed_0001, 7]);
        assert!(!built);
        assert!(Arc::ptr_eq(&a, &b));
        // A key that isn't kept is built each time.
        let unkept = || {
            TEXTS
                .get(
                    |k| k.unkept(),
                    |o| {
                        o.push('x');
                        Ok(())
                    },
                )
                .unwrap()
        };
        assert!(!Arc::ptr_eq(&unkept(), &unkept()));
    }

    // A key longer than the stack's words is kept too, hashed in full and
    // compared word by word, so a key that differs only past the stack's
    // words is another shape (S15-4).
    // covers: R-0338, R-0391
    #[test]
    fn a_long_key_is_kept() {
        let long: Vec<usize> = (0..KEY_WORDS * 3).map(|i| 0x10_0000 + i).collect();
        let (a, built) = text_of(&long);
        assert!(built);
        let (b, built) = text_of(&long);
        assert!(!built, "a repeat of a long key built its text again");
        assert!(Arc::ptr_eq(&a, &b));
        let mut other = long.clone();
        *other.last_mut().unwrap() += 1;
        let (c, built) = text_of(&other);
        assert!(built);
        assert!(!Arc::ptr_eq(&a, &c));
        let (_, built) = text_of(&long[..KEY_WORDS + 1]);
        assert!(built, "a shorter key is another shape");
    }

    // More shapes than the cap keep the most recently used ones: a hot set
    // used between batches of shapes seen once is never built again (S15-4).
    // covers: R-0338, R-0391
    #[test]
    fn past_the_cap_the_most_used_shapes_stay() {
        let hot: Vec<[usize; 2]> = (0..64).map(|i| [0x40_7000, i]).collect();
        for h in &hot {
            text_of(h);
        }
        let mut cold = 0x50_0000_usize;
        for _ in 0..(3 * TEXTS_MAX / 128) {
            for _ in 0..128 {
                cold += 1;
                assert!(text_of(&[cold]).1);
            }
            for h in &hot {
                assert!(!text_of(h).1, "a hot shape was built again past the cap");
            }
        }
        let kept = TEXTS.map.lock().unwrap().as_ref().map_or(0, |m| m.len);
        assert!(kept <= TEXTS_MAX, "{kept} texts kept");
    }
}
