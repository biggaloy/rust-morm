//! The conversion layer between a field and its column.
//!
//! A value bound through a field is encoded as that column's carrier by the
//! value's [`Fits`] impl, where the value's own encoder wouldn't take it (DG1):
//! a narrower integer as the wider column's, `f32` as `float8`, an instant on
//! `timestamp` as its UTC wall time, a `NaiveDateTime` on `timestamptz` as UTC,
//! `IpAddr` on `cidr`, `String` on `json` or `jsonb` as a text carrier cast to
//! the column's type, and each element alike for a list. Sessions always run
//! with `TimeZone = 'UTC'`. A free value is encoded by its own `ToSql`, as its
//! own [`SqlType`]'s carrier.
//!
//! This module freezes the layer's shape: [`Field`], [`FieldList`] and [`Free`]
//! are the carrier-tagged borrows `sql!` and the builders put in a query's
//! [`Params`](crate::Params), and [`Owned`] is a field-bound value kept past
//! the statement, by [`Changes`](crate::Changes) and
//! [`Condition`](crate::Condition). Step 13 builds the conversions, as `Fits`
//! and `FitsList` impls, and the refusal of a `sql` morm can't convert to.

use std::any::Any;
use std::error::Error as StdError;
use std::fmt;
use std::marker::PhantomData;

use bytes::BytesMut;
use tokio_postgres::types::{Format, IsNull, ToSql, Type};

#[cfg(doc)]
use crate::param::SqlType;
use crate::param::{Fits, FitsList, Param};

type EncodeResult = std::result::Result<IsNull, Box<dyn StdError + Sync + Send>>;

/// An `Option` value fits an `Option` field when its value fits the field's:
/// `None` is `NULL`. Only `morm` can write this impl, as the orphan rule keeps
/// it from the crate that defines `T`, which writes the rest of rule K, a plain
/// value fitting an `Option` field, for its own types.
impl<T, V: Fits<T>> Fits<Option<T>> for Option<V> {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match self {
            Some(v) => v.encode(carrier, out),
            None => Ok(IsNull::Yes),
        }
    }

    // A list stays a list when it's wrapped: Some(List(..)) is bound, or
    // refused, as List(..) is; None is NULL, one value.
    fn is_list(&self) -> bool {
        self.as_ref().is_some_and(Fits::is_list)
    }
}

/// One value of a query, with the carrier it's declared and encoded as.
pub trait Arg: Send + Sync {
    /// The value, as the driver takes it, and its carrier.
    fn arg(&self) -> (&(dyn ToSql + Sync), Type);

    /// Whether the value is a [`List`](crate::List) bound as one value
    /// through a field, as `sql!`'s `${v: M::F.field}` can't refuse at compile
    /// time: `true` only for a [`Field`] holding one. Not public API.
    #[doc(hidden)]
    fn is_list(&self) -> bool {
        false
    }
}

/// A free value: encoded by its own `ToSql`, as its own carrier.
pub struct Free<'a, V: ?Sized>(pub &'a V);

impl<V: Param + ?Sized> Arg for Free<'_, V> {
    fn arg(&self) -> (&(dyn ToSql + Sync), Type) {
        (self, self.0.carrier())
    }
}

impl<V: Param + ?Sized> ToSql for Free<'_, V> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.0.to_sql_checked(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        // The carrier comes from the value itself, and the value checks it.
        true
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.0.to_sql_checked(ty, out)
    }

    fn encode_format(&self, ty: &Type) -> Format {
        self.0.encode_format(ty)
    }
}

/// A free value of a type with an [`SqlType`](crate::SqlType), encoded by the
/// conversion layer as its own carrier, through `Fits<Self>`, where [`Free`]
/// encodes through the value's `ToSql`. Every type morm maps has a `Fits<Self>`
/// (step 13), so `u8`, `u16`, `u64`, `i128`, `u128` and `NonZero*`, which have
/// no `ToSql`, and `u32` and `i8`, whose `ToSql` writes `oid` and `"char"`,
/// bind free as their own types, `int2` to `numeric`. Not public API.
#[doc(hidden)]
pub struct Own<'a, V: ?Sized>(pub &'a V);

impl<V: crate::param::SqlType + Fits<V> + Sync> Arg for Own<'_, V> {
    fn arg(&self) -> (&(dyn ToSql + Sync), Type) {
        (self, V::CARRIER)
    }
}

impl<V: Fits<V> + Sync> ToSql for Own<'_, V> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.0.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        // Declared as the value's own carrier, which Fits encodes.
        true
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.0.encode(ty, out)
    }
}

impl<V: ?Sized> fmt::Debug for Own<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Own(..)")
    }
}

/// A value bound through a field of type `T`: encoded by `Fits<T>` as the
/// column's carrier.
pub struct Field<'a, T, V: ?Sized> {
    value: &'a V,
    carrier: &'static Type,
    field: PhantomData<fn() -> T>,
}

impl<'a, T, V: Fits<T> + ?Sized> Field<'a, T, V> {
    /// `value`, bound through a column whose carrier is `carrier`.
    pub const fn new(value: &'a V, carrier: &'static Type) -> Self {
        Field {
            value,
            carrier,
            field: PhantomData,
        }
    }
}

impl<T, V: Fits<T> + ?Sized> Arg for Field<'_, T, V> {
    fn arg(&self) -> (&(dyn ToSql + Sync), Type) {
        (self, self.carrier.clone())
    }

    fn is_list(&self) -> bool {
        self.value.is_list()
    }
}

impl<T, V: Fits<T> + ?Sized> ToSql for Field<'_, T, V> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        // Declared as the column's carrier, which Fits encodes.
        true
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(ty, out)
    }
}

/// A list bound through a field of type `T`: encoded by `FitsList<T>` as the
/// column's list carrier.
pub struct FieldList<'a, T, V: ?Sized> {
    value: &'a V,
    carrier: &'static Type,
    field: PhantomData<fn() -> T>,
}

impl<'a, T, V: FitsList<T> + ?Sized> FieldList<'a, T, V> {
    /// `value`, bound through a column whose list carrier is `carrier`.
    pub const fn new(value: &'a V, carrier: &'static Type) -> Self {
        FieldList {
            value,
            carrier,
            field: PhantomData,
        }
    }
}

impl<T, V: FitsList<T> + ?Sized> Arg for FieldList<'_, T, V> {
    fn arg(&self) -> (&(dyn ToSql + Sync), Type) {
        (self, self.carrier.clone())
    }
}

impl<T, V: FitsList<T> + ?Sized> ToSql for FieldList<'_, T, V> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        // Declared as the column's list carrier, which FitsList encodes.
        true
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(ty, out)
    }
}

/// A field-bound value kept past the statement that bound it, as
/// [`Changes`](crate::Changes) and [`Condition`](crate::Condition) keep them.
/// `Owned<T, V>` is one, for a value `V` that fits a field of type `T`.
pub trait OwnedArg: Any + Send + Sync {
    /// Writes the value as `carrier`, the column's carrier.
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult;
    /// The value, to downcast to its own type.
    fn value(&self) -> &dyn Any;
}

/// A value `V` kept for a field of type `T`.
pub struct Owned<T, V> {
    value: V,
    field: PhantomData<fn() -> T>,
}

impl<T, V> Owned<T, V> {
    /// Keeps `value` for a field of type `T`.
    pub const fn new(value: V) -> Self {
        Owned {
            value,
            field: PhantomData,
        }
    }
}

impl<T: 'static, V: Fits<T> + Send + 'static> OwnedArg for Owned<T, V> {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(carrier, out)
    }

    fn value(&self) -> &dyn Any {
        &self.value
    }
}

/// A list `V` kept for a field of type `T`, bound with `[]`.
pub struct OwnedList<T, V> {
    value: V,
    field: PhantomData<fn() -> T>,
}

impl<T, V> OwnedList<T, V> {
    /// Keeps `value` for a field of type `T`.
    pub const fn new(value: V) -> Self {
        OwnedList {
            value,
            field: PhantomData,
        }
    }
}

impl<T: 'static, V: FitsList<T> + Send + 'static> OwnedArg for OwnedList<T, V> {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        self.value.encode(carrier, out)
    }

    fn value(&self) -> &dyn Any {
        &self.value
    }
}

// Values are parameters, which may be secrets: Debug never prints them.

impl<V: ?Sized> fmt::Debug for Free<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Free(..)")
    }
}

impl<T, V: ?Sized> fmt::Debug for Field<'_, T, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Field")
            .field("carrier", self.carrier)
            .finish_non_exhaustive()
    }
}

impl<T, V: ?Sized> fmt::Debug for FieldList<'_, T, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FieldList")
            .field("carrier", self.carrier)
            .finish_non_exhaustive()
    }
}

impl<T, V> fmt::Debug for Owned<T, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Owned(..)")
    }
}

impl<T, V> fmt::Debug for OwnedList<T, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OwnedList(..)")
    }
}
