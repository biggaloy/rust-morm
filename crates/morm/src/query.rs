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
//! sent: `get`, `get_by` and `tx.get_for_update`; the ending of
//! `get_all_by`, `get_q`'s and `select`'s `.by` and `.qc`, of
//! `load_related` for each key and of `raw` and `sql` for `sql!`'s
//! `${v: M::F.field}` through [`Params`]' hidden `has_list` (step 16), of
//! `delete_by`, `.version(v)` and `update_q`'s and `delete_q`'s `.by` (step
//! 18), and of `tx.lock` (step 22); and every statement that renders a
//! [`Condition`](crate::Condition) calls its hidden `check()`. A write by key
//! (`update`, `delete`, `delete_ids`) and `.set` take a registered value type
//! that converts with `Into`, or a reference to one ([`IntoField`], through
//! [`IntoKey`] for a key), so a list doesn't compile there.

use std::marker::PhantomData;

use tokio_postgres::types::Type;

use crate::column::{Column, cap};
use crate::convert::Field;
use crate::error::{Error, Result};
use crate::model::PkValue;
use crate::param::{Fits, Params, Sql, SqlType};

/// A value for a primary key of type `K`: one value that fits the key's field
/// for a one-column key, or a tuple of them, element by element, for a
/// composite key, so `db.get::<Line>((1, 2))` binds each through its column.
///
/// morm implements it for every value that fits; it isn't meant to be
/// implemented by hand. Each value binds through its key column: declared as
/// the column's carrier, cast to the column's type (R-1222).
pub trait KeyArg<K: PkValue>: Send + Sync {
    /// Whether the value, or one element of a tuple, is a
    /// [`List`](crate::List), which a key refuses with
    /// [`Error::ListOutsideComp`] before anything is sent (owner decision,
    /// "Step 03's question 13"). Not public API.
    #[doc(hidden)]
    fn is_list(&self) -> bool;

    /// The key's values, each bound through its column. Not public API.
    #[doc(hidden)]
    type Args<'s>: Params
    where
        Self: 's;

    /// Each value with its key column's carrier, `carriers` in key order.
    /// Not public API.
    #[doc(hidden)]
    fn args<'s>(&'s self, carriers: &'static [&'static Type]) -> Self::Args<'s>;
}

impl<K: SqlType + PkValue, V: Fits<K> + Send> KeyArg<K> for V {
    fn is_list(&self) -> bool {
        Fits::is_list(self)
    }

    type Args<'s>
        = (Field<'s, K, V>,)
    where
        Self: 's;

    fn args<'s>(&'s self, carriers: &'static [&'static Type]) -> Self::Args<'s> {
        (Field::new(self, carriers[0]),)
    }
}

macro_rules! key_tuples {
    ($($key:ident $value:ident $i:tt)+) => {
        impl<$($key: SqlType + PkValue, $value: Fits<$key> + Send),+> KeyArg<($($key,)+)> for ($($value,)+) {
            #[allow(non_snake_case, reason = "the bindings are the type parameters' names")]
            fn is_list(&self) -> bool {
                let ($($value,)+) = self;
                $(Fits::is_list($value))||+
            }

            type Args<'s>
                = ($(Field<'s, $key, $value>,)+)
            where
                Self: 's;

            fn args<'s>(&'s self, carriers: &'static [&'static Type]) -> Self::Args<'s> {
                ($(Field::new(&self.$i, carriers[$i]),)+)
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

/// A key value that converts to the key type `K` without loss, element by
/// element for a composite key: what a write by key (`update`, `delete`,
/// `delete_ids`) takes beside [`KeyArg`], so the update and delete hooks
/// always get the model's own key type in their [`Target`](crate::Target).
/// Each element converts through [`IntoField`]: a registered value type that
/// converts with Rust's standard `Into`, or a reference to one, copied or
/// cloned (owner decisions, "Step 03's S3-2", "Step 03's question 15" and
/// "Step 03's question 16"). An `i32` or an `&i32` becomes an `i64`; an `i64`
/// doesn't become an `i32`, and a [`List`](crate::List) isn't a value type, so
/// it doesn't compile there. A key newtype implements `From` for what it
/// accepts.
///
/// morm implements it for every [`IntoField<K>`] value and for tuples, element
/// by element; not public API. Step 18 converts with it.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a write by key takes a value that converts into the key type `{K}`",
    label = "`{Self}` doesn't convert into `{K}`",
    note = "the update and delete hooks get the model's own key type, so the key must convert \
            without loss: pass a `{K}`, or a value that converts into it, as itself or by \
            reference (each element of a composite key alike), or implement `From` on the key type; \
            a type with a hand-written `impl morm::SqlType` also needs `morm::field_value!(Type);` \
            beside it"
)]
pub trait IntoKey<K: PkValue>: Send + Sync + Sized {
    /// The value as the model's key type.
    fn into_key(self) -> K;
    /// The same, for a key in a slice, as `delete_ids` takes them.
    fn to_key(&self) -> K;
}

impl<K: SqlType + PkValue, V: IntoField<K> + Clone> IntoKey<K> for V {
    fn into_key(self) -> K {
        self.into_field()
    }

    fn to_key(&self) -> K {
        self.to_field()
    }
}

/// A value that becomes a field's type `T` without loss: what a write by key
/// takes for each key column (through [`IntoKey`]) and what `.set` and
/// [`Changes::set`](crate::Changes::set) take, beside [`Fits<T>`], which keeps
/// the conversion lossless (owner decision, "Step 03's question 16").
///
/// Stable Rust can't have both a blanket impl for every `Into<T>` value and
/// one for a reference to such a value, so the owned impls are written once
/// per value type, by [`field_value!`](crate::field_value), each converting
/// with `Into`. Beside them morm has:
///
/// - `&W` for every registered `W`, which copies or clones the value, so a
///   plain key costs no allocation, and `&&W` alike;
/// - `Option<V>` for whatever `Option<V>` converts into with `Into`, so `None`
///   needs no type named, and `Some(v)` and a plain `v` fit an `Option` field;
/// - `&str` and `&[T]`, for whatever they convert into with `Into`, such as a
///   `String` or a `Vec<T>`.
///
/// morm registers its own types: today `i8` to `i128`, `u8` to `u128`, their `NonZero`
/// forms, `f32`, `f64`, `bool`, `char`, `String`, `Box<str>`, `Cow<str>`,
/// `Vec<T>`, `IpAddr`, [`Uuid`](crate::Uuid), [`Timestamp`](crate::Timestamp),
/// [`Range<T>`](crate::Range), [`OrDefault<T>`](crate::OrDefault) and
/// [`WriteOnly<T>`](crate::WriteOnly); step 13 registers each type it adds
/// (`Decimal`, `Numeric`, the `chrono` types and `serde_json::Value`), and
/// step 56's derives register their types. A type with a hand-written
/// `impl morm::SqlType` adds `morm::field_value!(Type);` beside it; without
/// that line it can't be a key in a write by key or a `.set` value, and the
/// compiler says so.
///
/// Not public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a value morm can convert into a field of type `{T}`",
    label = "not a registered value type, or a reference to one",
    note = "a write by key and `.set` take a registered value type that converts into the \
            field's type with `Into`, or a reference to one: morm registers its own types and \
            each derive its type, and a type with a hand-written `impl morm::SqlType` adds \
            `morm::field_value!(Type);` beside it",
    note = "a reference to a registered type converts by cloning the value, so that type has to \
            be `Clone`",
    note = "a `morm::List` belongs only in `get_where`'s and `delete_where`'s condition"
)]
pub trait IntoField<T>: Send + Sync + Sized {
    /// The value as the field's type.
    fn into_field(self) -> T;

    /// The same, from a borrow, copying or cloning the value.
    fn to_field(&self) -> T
    where
        Self: Clone;
}

/// Registers a value type, so it can be a key in a write by key (`update`,
/// `delete`, `delete_ids`) and a `.set` value, by value or by reference,
/// converting into the field's type with `Into` (owner decision, "Step 03's
/// question 16"):
///
/// ```
/// # use morm::{SqlType, field_value};
/// # use morm::__private::tokio_postgres::types::Type;
/// #[derive(Clone)]
/// pub struct Sku(pub i64);
///
/// impl SqlType for Sku {
///     // ...
/// #   const CAST: &'static str = "int8";
/// #   const CAST_LIST: &'static str = "int8[]";
/// #   const CARRIER: Type = Type::INT8;
/// #   const LIST_CARRIER: Type = Type::INT8_ARRAY;
/// #   const CARRIES: &'static [&'static str] = &["int8"];
/// #   const CARRIES_LIST: &'static [&'static str] = &["int8[]"];
/// #   const TEXT_FORM: bool = false;
/// #   const READ_AS: &'static str = "";
/// #   const READ_AS_LIST: &'static str = "";
/// }
///
/// morm::field_value!(Sku);
/// ```
///
/// A type that isn't `Clone` registers too, and is a `.set` value by value; a
/// reference to it, and a key in a write by key, need `Clone` (owner
/// decision, "Step 03's question 17").
///
/// A generic type names its parameters first, as an `impl` header does:
/// lifetimes, then type parameters, then const parameters. Bounds go in an
/// optional `where` clause at the end, and a bound on the type's declaration
/// has to be repeated there:
///
/// ```
/// #[derive(Clone)]
/// pub struct Wrapper<T>(pub T);
/// morm::field_value!(impl<T> Wrapper<T>);
///
/// #[derive(Clone)]
/// pub struct Json<T: Clone>(pub T);
/// morm::field_value!(impl<T> Json<T> where T: Clone);
///
/// #[derive(Clone)]
/// pub struct Fixed<const N: usize>(pub [u8; N]);
/// morm::field_value!(impl<const N: usize> Fixed<N>);
///
/// #[derive(Clone)]
/// pub struct Tagged<'a, T: Clone, const N: usize>(pub &'a str, pub [T; N]);
/// morm::field_value!(impl<'a, T, const N: usize> Tagged<'a, T, N> where T: Clone);
/// ```
///
/// morm's own types and the derives register themselves; this line is for a
/// type with a hand-written `impl morm::SqlType`. Not public API beyond that
/// use.
#[doc(hidden)]
#[macro_export]
macro_rules! field_value {
    // The generic form takes lifetimes, then type parameters, then const
    // parameters, then the type and an optional `where` clause. One matcher
    // can't tell `const` from a type parameter's name, so the parameters are
    // split a token at a time.
    (impl<$($rest:tt)*) => {
        $crate::field_value!(@lifetimes [] $($rest)*);
    };

    (@lifetimes [$($lt:tt)*] $l:lifetime, $($rest:tt)*) => {
        $crate::field_value!(@lifetimes [$($lt)* $l,] $($rest)*);
    };
    (@lifetimes [$($lt:tt)*] $l:lifetime> $($rest:tt)*) => {
        $crate::field_value!(@impl [$($lt)* $l,] [] [] $($rest)*);
    };
    (@lifetimes [$($lt:tt)*] $($rest:tt)*) => {
        $crate::field_value!(@params [$($lt)*] [] $($rest)*);
    };

    (@params [$($lt:tt)*] [$($p:tt)*] const $($rest:tt)*) => {
        $crate::field_value!(@consts [$($lt)*] [$($p)*] [] const $($rest)*);
    };
    (@params [$($lt:tt)*] [$($p:tt)*] $param:ident, $($rest:tt)*) => {
        $crate::field_value!(@params [$($lt)*] [$($p)* $param,] $($rest)*);
    };
    (@params [$($lt:tt)*] [$($p:tt)*] $param:ident> $($rest:tt)*) => {
        $crate::field_value!(@impl [$($lt)*] [$($p)* $param,] [] $($rest)*);
    };
    (@params [$($lt:tt)*] [$($p:tt)*] > $($rest:tt)*) => {
        $crate::field_value!(@impl [$($lt)*] [$($p)*] [] $($rest)*);
    };

    (@consts [$($lt:tt)*] [$($p:tt)*] [$($c:tt)*] const $name:ident: $ct:ty, $($rest:tt)*) => {
        $crate::field_value!(@consts [$($lt)*] [$($p)*] [$($c)* const $name: $ct,] $($rest)*);
    };
    (@consts [$($lt:tt)*] [$($p:tt)*] [$($c:tt)*] const $name:ident: $ct:ty> $($rest:tt)*) => {
        $crate::field_value!(@impl [$($lt)*] [$($p)*] [$($c)* const $name: $ct,] $($rest)*);
    };
    (@consts [$($lt:tt)*] [$($p:tt)*] [$($c:tt)*] > $($rest:tt)*) => {
        $crate::field_value!(@impl [$($lt)*] [$($p)*] [$($c)*] $($rest)*);
    };

    (@impl [$($lt:tt)*] [$($p:tt)*] [$($c:tt)*] $ty:ty $(where $($bound:tt)*)?) => {
        impl<$($lt)* $($p)* __MormField, $($c)*> $crate::query::IntoField<__MormField> for $ty
        where
            $ty: ::core::convert::Into<__MormField>
                + ::core::marker::Send
                + ::core::marker::Sync,
            $($($bound)*)?
        {
            fn into_field(self) -> __MormField {
                ::core::convert::Into::into(self)
            }

            // `for<'m>` keeps the bound from being trivially false for a
            // concrete type that isn't Clone, so it still registers and
            // converts by value; only this method needs Clone.
            fn to_field(&self) -> __MormField
            where
                for<'m> Self: ::core::clone::Clone,
            {
                ::core::convert::Into::into(::core::clone::Clone::clone(self))
            }
        }

        // A type with a `Fits<Self>` also fits a field of its own reference
        // type, so `&v` is a free parameter as `v` is (`Param` encodes through
        // `Fits<Self>`, owner decision "Step 13's question"). `for<..>` keeps
        // the bound from being trivially false for a type with no `Fits<Self>`,
        // so it still registers.
        impl<'__morm_ref, $($lt)* $($p)* $($c)*> $crate::Fits<&'__morm_ref $ty> for $ty
        where
            for<'__morm_hr> $ty: $crate::Fits<$ty>,
            $($($bound)*)?
        {
            #[inline]
            fn encode(
                &self,
                carrier: &$crate::__private::tokio_postgres::types::Type,
                out: &mut $crate::__private::bytes::BytesMut,
            ) -> ::core::result::Result<
                $crate::__private::tokio_postgres::types::IsNull,
                ::std::boxed::Box<dyn ::std::error::Error + ::core::marker::Sync + ::core::marker::Send>,
            > {
                <$ty as $crate::Fits<$ty>>::encode(self, carrier, out)
            }
        }
    };

    // A type with no parameters.
    ($ty:ty) => {
        $crate::field_value!(@impl [] [] [] $ty);
    };
}

impl<T, W: IntoField<T> + Clone> IntoField<T> for &W {
    fn into_field(self) -> T {
        W::clone(self).into_field()
    }

    fn to_field(&self) -> T {
        W::clone(self).into_field()
    }
}

impl<'s, T> IntoField<T> for &'s str
where
    &'s str: Into<T>,
{
    fn into_field(self) -> T {
        self.into()
    }

    fn to_field(&self) -> T {
        (*self).into()
    }
}

impl<'s, E: Sync, T> IntoField<T> for &'s [E]
where
    &'s [E]: Into<T>,
{
    fn into_field(self) -> T {
        self.into()
    }

    fn to_field(&self) -> T {
        (*self).into()
    }
}

// Every Option, by its own Into: Option<V> into Option<V> and V into
// Option<V> are both the standard library's, so None, Some(v) and v all fit an
// Option field, and None needs no type named.
crate::field_value!(impl<V> Option<V>);

crate::field_value!(i8);
crate::field_value!(i16);
crate::field_value!(i32);
crate::field_value!(i64);
crate::field_value!(i128);
crate::field_value!(u8);
crate::field_value!(u16);
crate::field_value!(u32);
crate::field_value!(u64);
crate::field_value!(u128);
crate::field_value!(std::num::NonZeroI8);
crate::field_value!(std::num::NonZeroI16);
crate::field_value!(std::num::NonZeroI32);
crate::field_value!(std::num::NonZeroI64);
crate::field_value!(std::num::NonZeroI128);
crate::field_value!(std::num::NonZeroU8);
crate::field_value!(std::num::NonZeroU16);
crate::field_value!(std::num::NonZeroU32);
crate::field_value!(std::num::NonZeroU64);
crate::field_value!(std::num::NonZeroU128);
crate::field_value!(f32);
crate::field_value!(f64);
crate::field_value!(bool);
crate::field_value!(char);
crate::field_value!(String);
crate::field_value!(Box<str>);
crate::field_value!(impl<'a> std::borrow::Cow<'a, str>);
crate::field_value!(impl<E> Vec<E>);
crate::field_value!(std::net::IpAddr);
#[cfg(feature = "uuid")]
crate::field_value!(crate::types::Uuid);
crate::field_value!(crate::types::Timestamp);
crate::field_value!(impl<E> crate::types::Range<E>);
crate::field_value!(impl<V> crate::values::OrDefault<V>);
crate::field_value!(impl<V> crate::values::WriteOnly<V>);

// Step 13: each type it adds (contracts.md, T-0334).
crate::field_value!(crate::numeric::Numeric);
crate::field_value!(serde_json::Value);
#[cfg(feature = "decimal")]
crate::field_value!(rust_decimal::Decimal);
#[cfg(feature = "chrono")]
crate::field_value!(chrono::DateTime<chrono::Utc>);
#[cfg(feature = "chrono")]
crate::field_value!(chrono::NaiveDateTime);
#[cfg(feature = "chrono")]
crate::field_value!(chrono::NaiveDate);
#[cfg(feature = "chrono")]
crate::field_value!(chrono::NaiveTime);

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

key_tuples!(A VA 0 B VB 1);
key_tuples!(A VA 0 B VB 1 C VC 2);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6 H VH 7);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6 H VH 7 I VI 8);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6 H VH 7 I VI 8 J VJ 9);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6 H VH 7 I VI 8 J VJ 9 K VK 10);
key_tuples!(A VA 0 B VB 1 C VC 2 D VD 3 E VE 4 F VF 5 G VG 6 H VH 7 I VI 8 J VJ 9 K VK 10 L VL 11);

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

/// `conn.get_q::<M>()`: the `by`/`any` builder for one row, which `.by` and
/// `.any` start.
pub struct GetQ<'c, C: ?Sized, M> {
    pub(crate) conn: &'c C,
    pub(crate) model: Of<M>,
}

/// `conn.get_all_by(M::F.col, &value)`: the rows whose column equals a
/// value, a list, which `.limit(n)`, `.all()` or `.stream(f)` ends.
pub struct GetAllBy<'a, C: ?Sized, M, T, Cap, V: ?Sized> {
    pub(crate) conn: &'a C,
    pub(crate) column: Column<M, T, Cap>,
    pub(crate) value: &'a V,
}

/// `conn.select::<M>()`: a list or single result from `M`'s table, which
/// `.filter()` or `.filter_cols(..)` starts.
pub struct Select<'c, C: ?Sized, M> {
    pub(crate) conn: &'c C,
    pub(crate) model: Of<M>,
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
