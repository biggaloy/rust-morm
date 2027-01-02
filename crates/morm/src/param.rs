//! Parameters: a Rust type's own SQL type, values that fit a field, and what
//! `sql!` returns.

use std::borrow::Cow;
use std::error::Error as StdError;
use std::fmt;
use std::marker::PhantomData;

use bytes::BytesMut;
use tokio_postgres::types::{IsNull, ToSql, Type};

use crate::convert::Arg;

/// A Rust type's own SQL type (DH2, DH3).
///
/// It gives the cast morm writes for a free parameter of this type and the
/// built-in carrier it's declared and encoded as. Every type with no fixed OID
/// (an enum, a domain, a composite, and lists of them) travels as `text`, or a
/// domain as its base type's carrier, and is cast to its name, so no OID is
/// ever looked up or sent. Every other type uses its own built-in type.
///
/// It's also the column-type check: `CARRIES` lists the column types a field
/// of this type can sit on without loss, which `#[model]` checks a field's
/// `sql` against in a const assertion. A user type implements it to be a field
/// or a free parameter.
///
/// `Option<T>` and `&T` take `T`'s constants, and `Vec<T>` and `[T]` take
/// `T`'s list constants; a list of lists is refused at compile time.
pub trait SqlType {
    /// The cast for a free value, such as `int4`, or an enum's quoted name.
    const CAST: &'static str;
    /// The cast for a list of this type: `CAST` with `[]`.
    const CAST_LIST: &'static str;
    /// The built-in type a value is declared and encoded as.
    const CARRIER: Type;
    /// The built-in type a list is declared and encoded as.
    const LIST_CARRIER: Type;
    /// The column types (cast names) a field of this type can sit on without
    /// loss, each encoded as that column's carrier.
    const CARRIES: &'static [&'static str];
    /// The column types a list of this type can sit on: each of `CARRIES` with
    /// `[]`.
    const CARRIES_LIST: &'static [&'static str];
    /// Whether the type has a text form, so a field of it may also sit on an
    /// SQL type morm doesn't know, carried and read as text: one that isn't a
    /// Postgres built-in, or `xml`, `bit`, `varbit`, `macaddr` or `pg_lsn`.
    const TEXT_FORM: bool;
    /// The cast written after a result column of this type in every column
    /// list morm writes, such as `text` for an enum, or `""` for none (EA).
    const READ_AS: &'static str;
    /// The same for a list of this type (EG4): `text[]` for an enum or
    /// composite, the base type's array for a domain over a built-in type, and
    /// `""` for every other type.
    const READ_AS_LIST: &'static str;
    /// An enum's labels, in its order; empty for every other type, and a
    /// list's or an `Option`'s are its element's.
    const LABELS: &'static [&'static str] = &[];

    /// Whether this value is `NULL`: `false` but for an `Option` that's
    /// `None`.
    fn is_null(&self) -> bool {
        false
    }
}

impl<T: SqlType + ?Sized> SqlType for &T {
    const CAST: &'static str = T::CAST;
    const CAST_LIST: &'static str = T::CAST_LIST;
    const CARRIER: Type = T::CARRIER;
    const LIST_CARRIER: Type = T::LIST_CARRIER;
    const CARRIES: &'static [&'static str] = T::CARRIES;
    const CARRIES_LIST: &'static [&'static str] = T::CARRIES_LIST;
    const TEXT_FORM: bool = T::TEXT_FORM;
    const READ_AS: &'static str = T::READ_AS;
    const READ_AS_LIST: &'static str = T::READ_AS_LIST;
    const LABELS: &'static [&'static str] = T::LABELS;

    fn is_null(&self) -> bool {
        T::is_null(self)
    }
}

impl<T: SqlType> SqlType for Option<T> {
    const CAST: &'static str = T::CAST;
    const CAST_LIST: &'static str = T::CAST_LIST;
    const CARRIER: Type = T::CARRIER;
    const LIST_CARRIER: Type = T::LIST_CARRIER;
    const CARRIES: &'static [&'static str] = T::CARRIES;
    const CARRIES_LIST: &'static [&'static str] = T::CARRIES_LIST;
    const TEXT_FORM: bool = T::TEXT_FORM;
    const READ_AS: &'static str = T::READ_AS;
    const READ_AS_LIST: &'static str = T::READ_AS_LIST;
    const LABELS: &'static [&'static str] = T::LABELS;

    fn is_null(&self) -> bool {
        self.is_none()
    }
}

const NO_NESTED_LISTS: &str = "a list of lists isn't a parameter or field type: bind one flat list";

/// R-1241: `T::CAST_LIST`, or a compile error with its message when it's
/// the message refusing a list of `T`, as a `PgDomain` over a list writes.
const fn list_cast_of(cast_list: &'static str) -> &'static str {
    if crate::pg_types::list_refused(cast_list) {
        panic!("{}", cast_list)
    }
    cast_list
}

macro_rules! list_sql_type {
    ($ty:ty) => {
        impl<T: SqlType> SqlType for $ty {
            const CAST: &'static str = list_cast_of(T::CAST_LIST);
            const CAST_LIST: &'static str = panic!("{}", NO_NESTED_LISTS);
            const CARRIER: Type = {
                list_cast_of(T::CAST_LIST);
                T::LIST_CARRIER
            };
            const LIST_CARRIER: Type = panic!("{}", NO_NESTED_LISTS);
            const CARRIES: &'static [&'static str] = {
                list_cast_of(T::CAST_LIST);
                T::CARRIES_LIST
            };
            const CARRIES_LIST: &'static [&'static str] = panic!("{}", NO_NESTED_LISTS);
            const TEXT_FORM: bool = T::TEXT_FORM;
            const READ_AS: &'static str = {
                list_cast_of(T::CAST_LIST);
                T::READ_AS_LIST
            };
            const READ_AS_LIST: &'static str = panic!("{}", NO_NESTED_LISTS);
            const LABELS: &'static [&'static str] = T::LABELS;
        }
    };
}

list_sql_type!(Vec<T>);
list_sql_type!([T]);

/// A parameter: a value with its cast and carrier, encoded by the conversion
/// layer. Object safe, so runtime fragments take `&[&dyn Param]`.
///
/// Every type that implements [`SqlType`] and [`Fits<Self>`](Fits) is a
/// `Param`, with `SqlType`'s cast and carrier, encoded as that carrier through
/// `Fits<Self>` (owner decision, "Step 13's question"), so every type morm
/// maps is a free parameter, `u8`, `u16`, `u32`, `u64`, `i8`, `i128`, `u128`
/// and `NonZero*` among them, each as its own `SqlType`'s carrier. `str` and
/// `[T]` are `Param`s too, through `Fits<&str>` and `Fits<&[T]>`; `&T` is one
/// when `T` has a `Fits<&T>`, as every type morm maps has; `Option<T>` is
/// `NULL` when it's `None`. A type that isn't an `SqlType` may implement it by
/// hand, writing `encode`.
pub trait Param: Sync {
    /// The cast written after the parameter, as `($n::cast)`.
    fn cast(&self) -> &'static str;
    /// The built-in type the parameter is declared and encoded as.
    fn carrier(&self) -> Type;
    /// Whether the value is `NULL`.
    fn is_null(&self) -> bool;
    /// Writes the value as `carrier`, its own carrier.
    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>>;
}

impl<T: SqlType + Fits<T> + Sync> Param for T {
    fn cast(&self) -> &'static str {
        T::CAST
    }

    fn carrier(&self) -> Type {
        T::CARRIER
    }

    fn is_null(&self) -> bool {
        SqlType::is_null(self)
    }

    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>> {
        Fits::<T>::encode(self, carrier, out)
    }
}

impl Param for str {
    fn cast(&self) -> &'static str {
        <str as SqlType>::CAST
    }

    fn carrier(&self) -> Type {
        <str as SqlType>::CARRIER
    }

    fn is_null(&self) -> bool {
        false
    }

    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>> {
        Fits::<&str>::encode(self, carrier, out)
    }
}

impl<T: SqlType + Fits<T> + Sync> Param for [T] {
    fn cast(&self) -> &'static str {
        <[T] as SqlType>::CAST
    }

    fn carrier(&self) -> Type {
        <[T] as SqlType>::CARRIER
    }

    fn is_null(&self) -> bool {
        false
    }

    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>> {
        Fits::<&[T]>::encode(self, carrier, out)
    }
}

/// A value that fits a field of type `T` without loss, encoded as that
/// column's carrier.
///
/// An `Option` value fits only an `Option` field, so `NULL` is bound only
/// through a nullable field, and a non-`Option` value fits an `Option` field.
/// Object safe and `Sync`, so `&[&dyn Fits<T>]` can be held across an `.await`
/// in a future that must be `Send`.
pub trait Fits<T>: Sync {
    /// Writes the value as `carrier`, the column's carrier, or for a [`List`]
    /// its list carrier.
    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>>;

    /// Whether this value is a list, bound with the column's list cast and
    /// list carrier: `true` only for [`List`]. Not public API.
    #[doc(hidden)]
    fn is_list(&self) -> bool {
        false
    }

    /// Whether this value is `NULL`: `true` only for an `Option` that's
    /// `None`, so an equality read by key can refuse it (S15-3). Not public
    /// API.
    #[doc(hidden)]
    fn is_null(&self) -> bool {
        false
    }

    /// A list of these values as `bytea`'s bytes in one copy: `Some` only
    /// for `u8` (S13-8). Not public API.
    #[doc(hidden)]
    fn bytes(list: &[Self]) -> Option<&[u8]>
    where
        Self: Sized,
    {
        let _ = list;
        None
    }
}

/// A reference fits wherever its value does, so reads by key and by a column
/// take `&v` as they take `v` (owner decision, "Step 03's question 16", which
/// brings it forward from step 13). It forwards `is_list()`, so `&List(..)`
/// is still a list.
impl<T, V: Fits<T> + ?Sized> Fits<T> for &V {
    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>> {
        (**self).encode(carrier, out)
    }

    fn is_list(&self) -> bool {
        (**self).is_list()
    }

    fn is_null(&self) -> bool {
        (**self).is_null()
    }
}

/// A list inside `get_where`'s or `delete_where`'s condition, bound through
/// the condition's column element by element, with the column's list cast and
/// list carrier: `db.get_where(F.id, "<> ALL($1)", &[&morm::List(&ids)])`
/// (owner decision, "Step 03's questions 10 to 12").
///
/// A bare list in the condition doesn't compile, since a list fits a field
/// only element by element ([`FitsList`]); so a list of values and an array
/// value, which fits an array field, can't be confused.
pub struct List<'a, L: ?Sized>(pub &'a L);

impl<L: ?Sized> Clone for List<'_, L> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<L: ?Sized> Copy for List<'_, L> {}

impl<L: ?Sized> fmt::Debug for List<'_, L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // No Debug prints a value.
        f.write_str("List(..)")
    }
}

impl<T, L: FitsList<T> + ?Sized> Fits<T> for List<'_, L> {
    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>> {
        self.0.encode(carrier, out)
    }

    fn is_list(&self) -> bool {
        true
    }
}

/// A list that fits a field of type `T` element by element, bound with `[]`
/// (`sql!`'s `${v: M::F.field[]}`, `.any`), encoded as the column's list
/// carrier. Object safe and `Sync`, like [`Fits`].
pub trait FitsList<T>: Sync {
    /// Writes the list as `carrier`, the column's list carrier.
    fn encode(
        &self,
        carrier: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn StdError + Sync + Send>>;
}

/// Where an `sql!` query is written, recorded for the manifest and the
/// statement cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SqlSite {
    /// The source file.
    pub file: &'static str,
    /// The line.
    pub line: u32,
    /// The column.
    pub column: u32,
}

/// What `sql!` returns: the SQL text with every cast written in, where it's
/// written, and `P`, that query's own values, each a borrow tagged with its
/// carrier, so nothing is boxed or allocated.
///
/// `sql!` writes it as nested struct literals, hence the hidden public
/// fields, so `let q = sql!(..)` keeps any temporary a value makes alive as
/// long as `q`. A query can be stored, passed around and run elsewhere, or run
/// several times; a function returning one writes `-> Sql<'a, impl Params>`.
pub struct Sql<'a, P> {
    /// The text, with each parameter written `($n::cast)`.
    #[doc(hidden)]
    pub text: Cow<'static, str>,
    /// Where `sql!` was written; `None` for SQL built at run time.
    #[doc(hidden)]
    pub site: Option<&'static SqlSite>,
    /// The values.
    #[doc(hidden)]
    pub params: P,
    #[doc(hidden)]
    pub borrows: PhantomData<&'a ()>,
}

impl<P: Params> Sql<'_, P> {
    /// The SQL text, with every cast written in.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where `sql!` was written, or `None` for SQL built at run time.
    pub fn site(&self) -> Option<&'static SqlSite> {
        self.site
    }

    /// The values.
    pub fn params(&self) -> &P {
        &self.params
    }
}

/// One query's values: a flat tuple of carrier-tagged borrows, from 0 to 64
/// values ([`convert::Free`](crate::convert::Free) and
/// [`convert::Field`](crate::convert::Field)). `Send + Sync`, so a query taken
/// by value or held by reference across an `.await` keeps the future `Send`.
pub trait Params: Send + Sync {
    /// Each value with its carrier, for `query_typed_raw` or a prepared
    /// statement, from an array iterator, with nothing collected.
    fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn ToSql + Sync), Type)> + Send;

    /// Whether a value bound as one value through a field is a [`List`], which
    /// `db.sql()` and `db.raw()` refuse with
    /// [`Error::ListOutsideComp`](crate::Error::ListOutsideComp) naming `sql!`
    /// before anything is sent (owner decision, "Step 03's question 13").
    /// `false` for values set by hand. Not public API.
    #[doc(hidden)]
    fn has_list(&self) -> bool {
        false
    }
}

macro_rules! params_tuple {
    ($($name:ident)*) => {
        impl<$($name: Arg),*> Params for ($($name,)*) {
            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn ToSql + Sync), Type)> + Send {
                let ($($name,)*) = self;
                let values: [(&(dyn ToSql + Sync), Type); _] = [$($name.arg()),*];
                values.into_iter()
            }

            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn has_list(&self) -> bool {
                let ($($name,)*) = self;
                false $(|| $name.is_list())*
            }
        }
    };
}

macro_rules! params_tuples {
    () => {
        params_tuple!();
    };
    ($head:ident $($tail:ident)*) => {
        params_tuple!($head $($tail)*);
        params_tuples!($($tail)*);
    };
}

params_tuples!(
    A01 A02 A03 A04 A05 A06 A07 A08 A09 A10 A11 A12 A13 A14 A15 A16
    A17 A18 A19 A20 A21 A22 A23 A24 A25 A26 A27 A28 A29 A30 A31 A32
    A33 A34 A35 A36 A37 A38 A39 A40 A41 A42 A43 A44 A45 A46 A47 A48
    A49 A50 A51 A52 A53 A54 A55 A56 A57 A58 A59 A60 A61 A62 A63 A64
);
