//! Field wrappers for input, patches and secrets, and what the views
//! `#[model]` generates use to print, write and parse them (step 07).

use std::fmt;
use std::marker::PhantomData;

/// A field of a patch: left as it is, or set (R-0247, R-0248).
///
/// A `patch` view's field for a `NOT NULL` column is `Patch<T>`, and for a
/// nullable one `Patch<Option<T>>`, so a JSON body's three states are kept
/// apart: a missing key is `Missing`, a value `Set(v)` (or `Set(Some(v))`),
/// and `null` is `Set(None)` on a nullable column and refused while parsing
/// on a `NOT NULL` one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Patch<T> {
    /// Not changed.
    #[default]
    Missing,
    /// Set to this value.
    Set(T),
}

/// A field of an insert: the column's default, or this value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OrDefault<T> {
    /// The column's default.
    #[default]
    Default,
    /// This value.
    Set(T),
}

/// A value that's written but never read back, such as a password hash: a
/// view's field for a column its `read_hide` hides and its `write_hide`
/// doesn't, or a `secret` field of an `input` or `patch` view (R-0230,
/// R-0244).
///
/// It has no reader, no `Debug` and no `Serialize`, so it can't be read,
/// logged or sent back by accident. A view read from the database holds it
/// unread, since its column isn't selected.
pub struct WriteOnly<T>(Option<T>);

impl<T> WriteOnly<T> {
    /// A value to write.
    pub const fn new(value: T) -> Self {
        WriteOnly(Some(value))
    }

    /// What a view read from the database holds: its column isn't read, so
    /// there's nothing to write. Not public API.
    #[doc(hidden)]
    pub const fn __unread() -> Self {
        WriteOnly(None)
    }

    /// The value, for the statement that writes it, or `None` when the view
    /// was read from the database and the field holds nothing. Not public
    /// API.
    #[doc(hidden)]
    pub fn for_write(&self) -> Option<&T> {
        self.0.as_ref()
    }
}

/// What `Debug` prints for a `secret` or write-only field: `***` (R-0260).
#[doc(hidden)]
pub struct Redacted;

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// What `Debug` prints for a `patch` view's `secret` field: `Missing`, or
/// `Set(***)`, so whether it was sent shows and its value never does.
#[doc(hidden)]
pub struct RedactedPatch<'a, T>(pub &'a Patch<T>);

impl<T> fmt::Debug for RedactedPatch<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Patch::Missing => f.write_str("Missing"),
            Patch::Set(_) => f.debug_tuple("Set").field(&Redacted).finish(),
        }
    }
}

/// Reads a struct's field name as its position among `fields`, refusing a
/// name the struct doesn't have, so an unknown JSON field is an error naming
/// it and every field the struct takes (R-0242).
#[doc(hidden)]
pub struct FieldSeed(pub &'static [&'static str]);

impl<'de> serde::de::DeserializeSeed<'de> for FieldSeed {
    type Value = usize;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl serde::de::Visitor<'_> for FieldSeed {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a field name")
    }

    fn visit_str<E: serde::de::Error>(self, name: &str) -> Result<usize, E> {
        self.0
            .iter()
            .position(|f| *f == name)
            .ok_or_else(|| E::unknown_field(name, self.0))
    }

    fn visit_bytes<E: serde::de::Error>(self, name: &[u8]) -> Result<usize, E> {
        match std::str::from_utf8(name) {
            Ok(name) => self.visit_str(name),
            Err(_) => Err(E::unknown_field(&String::from_utf8_lossy(name), self.0)),
        }
    }

    fn visit_u64<E: serde::de::Error>(self, i: u64) -> Result<usize, E> {
        usize::try_from(i)
            .ok()
            .filter(|i| *i < self.0.len())
            .ok_or_else(|| {
                E::invalid_value(serde::de::Unexpected::Unsigned(i), &"a field's position")
            })
    }
}

/// Whether `T` implements `Deserialize`, as a constant: `#[model]` asserts
/// a model without `deserialize`, and a view without `input` or `patch`,
/// has none, so a derive written above `#[model]`, where the macro can't
/// see it, or a hand-written impl is a compile error too (R-0754). The
/// inherent constant applies when the bound holds, and the trait's default
/// otherwise.
#[doc(hidden)]
pub struct DeserializeProbe<T>(PhantomData<T>);

/// [`DeserializeProbe`]'s answer when `T` has no `Deserialize`.
#[doc(hidden)]
pub trait NoDeserialize {
    /// `T` implements `Deserialize`.
    const DESERIALIZE: bool = false;
}

impl<T> NoDeserialize for DeserializeProbe<T> {}

// `Deserialize<'static>`, not `for<'de> Deserialize<'de>`: every impl
// general over `'de` meets it, and so does one written for `'static` only,
// which the higher-ranked bound would miss (S7-5).
impl<T: serde::Deserialize<'static>> DeserializeProbe<T> {
    /// `T` implements `Deserialize`.
    pub const DESERIALIZE: bool = true;
}

/// Parses a secret field's value: the error, for any wrong shape, names
/// the field and never echoes what was sent, so a secret sent in the wrong
/// shape can't reach a log or a response (R-0175, R-0244).
#[doc(hidden)]
pub struct SecretSeed<S>(pub &'static str, pub S);

impl<'de, S: serde::de::DeserializeSeed<'de>> serde::de::DeserializeSeed<'de> for SecretSeed<S> {
    type Value = S::Value;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<S::Value, D::Error> {
        let name = self.0;
        self.1.deserialize(d).map_err(|_| {
            <D::Error as serde::de::Error>::custom(format_args!(
                "invalid value for the secret field `{name}`: its value isn't shown"
            ))
        })
    }
}

/// How `#[model]`'s `Deserialize` parses a field of type `T`:
/// `Body::<T>::SEED`. A type whose own `Deserialize` would change a value,
/// `Decimal` in any nesting of `Option`, `Vec` and `Range` (an
/// [`ExactShape`]), has an inherent `SEED` that parses it strictly; any
/// other takes [`PlainBody`]'s, its own `Deserialize`. The inherent constant wins where it exists, so a type
/// alias resolves to its real type.
#[doc(hidden)]
pub struct Body<T>(PhantomData<T>);

/// Parses `T` through its own `Deserialize`.
#[doc(hidden)]
pub struct PlainSeed<T>(PhantomData<T>);

impl<'de, T: serde::Deserialize<'de>> serde::de::DeserializeSeed<'de> for PlainSeed<T> {
    type Value = T;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        #[cfg(feature = "decimal")]
        if bypasses_exact(core::any::type_name::<T>()) {
            return Err(<D::Error as serde::de::Error>::custom(format_args!(
                "morm can't parse a `{}` exactly: it holds a Decimal that morm's strict \
                 parsing doesn't cover, so it's refused rather than rounded; this is a morm \
                 bug, please report it",
                core::any::type_name::<T>()
            )));
        }
        T::deserialize(d)
    }
}

/// The guard behind [`PlainSeed`] (S7-11): whether a type, by its name,
/// is built only from the standard library's, morm's and rust_decimal's
/// types and holds a `Decimal`. Such a type should have taken
/// [`ExactSeed`]; reaching rust_decimal's own `Deserialize` would take a
/// JSON float and round it, so it's refused instead. A type of the
/// application's own, such as `Money(Decimal)`, has its own `Deserialize`
/// and is left to it.
#[cfg(feature = "decimal")]
#[doc(hidden)]
pub fn bypasses_exact(name: &str) -> bool {
    let mut holds = false;
    for path in name
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
        .filter(|p| p.contains("::"))
    {
        let root = path.split("::").next().unwrap_or("");
        if !matches!(
            root,
            "core" | "alloc" | "std" | "morm" | "morm_core" | "rust_decimal"
        ) {
            return false;
        }
        holds |= root == "rust_decimal" && path.ends_with("::Decimal");
    }
    holds
}

/// [`Body`]'s `SEED` for a type with nothing to parse strictly.
#[doc(hidden)]
pub trait PlainBody<T> {
    /// Parses `T` through its own `Deserialize`.
    const SEED: PlainSeed<T> = PlainSeed(PhantomData);
}

impl<T> PlainBody<T> for Body<T> {}

/// A `Decimal` parsed strictly: from a string, exactly, as `Serialize`
/// writes it, or from a JSON integer, and never from a JSON float, which
/// may already have been rounded on the way in, as `Numeric` is.
#[cfg(feature = "decimal")]
#[doc(hidden)]
pub struct ExactDecimal(pub rust_decimal::Decimal);

#[cfg(feature = "decimal")]
impl<'de> serde::Deserialize<'de> for ExactDecimal {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use rust_decimal::Decimal;
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = ExactDecimal;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a decimal as a string, such as \"12.50\", or an integer")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<ExactDecimal, E> {
                Decimal::from_str_exact(s)
                    .map(ExactDecimal)
                    .map_err(|_| E::invalid_value(serde::de::Unexpected::Str(s), &self))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<ExactDecimal, E> {
                Ok(ExactDecimal(Decimal::from(v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<ExactDecimal, E> {
                Ok(ExactDecimal(Decimal::from(v)))
            }
            fn visit_i128<E: serde::de::Error>(self, v: i128) -> Result<ExactDecimal, E> {
                Decimal::try_from_i128_with_scale(v, 0)
                    .map(ExactDecimal)
                    .map_err(|_| E::custom("an integer past what a Decimal holds"))
            }
            fn visit_u128<E: serde::de::Error>(self, v: u128) -> Result<ExactDecimal, E> {
                i128::try_from(v)
                    .map_err(|_| E::custom("an integer past what a Decimal holds"))
                    .and_then(|v| self.visit_i128(v))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<ExactDecimal, E> {
                Err(E::custom(
                    "a decimal is sent as a string, such as \"12.50\", or an integer: a JSON \
                     number with a fraction or an exponent may already have been rounded",
                ))
            }
        }
        d.deserialize_any(V)
    }
}

/// A shape of `Decimal` that [`Body`] parses strictly: what it's parsed
/// as, and back.
#[cfg(feature = "decimal")]
#[doc(hidden)]
pub trait ExactShape: Sized {
    /// The same shape over [`ExactDecimal`].
    type Via;
    /// Back to the field's own type.
    fn from_via(v: Self::Via) -> Self;
}

#[cfg(feature = "decimal")]
impl ExactShape for rust_decimal::Decimal {
    type Via = ExactDecimal;
    fn from_via(v: ExactDecimal) -> Self {
        v.0
    }
}

#[cfg(feature = "decimal")]
impl<T: ExactShape> ExactShape for Option<T> {
    type Via = Option<T::Via>;
    fn from_via(v: Self::Via) -> Self {
        v.map(T::from_via)
    }
}

#[cfg(feature = "decimal")]
impl<T: ExactShape> ExactShape for Vec<T> {
    type Via = Vec<T::Via>;
    fn from_via(v: Self::Via) -> Self {
        v.into_iter().map(T::from_via).collect()
    }
}

#[cfg(feature = "decimal")]
impl<T: ExactShape> ExactShape for crate::types::Range<T> {
    type Via = crate::types::Range<T::Via>;
    fn from_via(v: Self::Via) -> Self {
        use crate::types::Range;
        match v {
            Range::Empty => Range::Empty,
            Range::Bounds { lower, upper } => Range::Bounds {
                lower: lower.map(T::from_via),
                upper: upper.map(T::from_via),
            },
        }
    }
}

/// Parses an [`ExactShape`] strictly.
#[cfg(feature = "decimal")]
#[doc(hidden)]
pub struct ExactSeed<T>(PhantomData<T>);

#[cfg(feature = "decimal")]
impl<'de, T: ExactShape> serde::de::DeserializeSeed<'de> for ExactSeed<T>
where
    T::Via: serde::Deserialize<'de>,
{
    type Value = T;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        <T::Via as serde::Deserialize<'de>>::deserialize(d).map(T::from_via)
    }
}

// Every `ExactShape`, whatever its depth of `Option`, `Vec` and `Range`,
// takes the strict `SEED`, by this one generic impl rather than a list of
// shapes, so no shape that holds a `Decimal` falls back to rust_decimal's
// own `Deserialize` (S7-11). A type that isn't an `ExactShape` doesn't meet
// the bound, so `Body::<T>::SEED` resolves to `PlainBody`'s.
#[cfg(feature = "decimal")]
impl<T: ExactShape> Body<T> {
    /// Parses the value strictly: no JSON float.
    pub const SEED: ExactSeed<T> = ExactSeed(PhantomData);
}

/// A `#[morm::columns]` set as a `patch` view parses it: whole, and on a
/// `not_null` `Option` field, whose column can't hold NULL, `null` and a
/// missing key are refused (R-0251, R-0247).
#[doc(hidden)]
pub trait SetPatch<'de>: Sized {
    /// Parses the set for a patch.
    fn __morm_patch<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
}

/// Parses a [`SetPatch`].
#[doc(hidden)]
pub struct SetPatchSeed<T>(PhantomData<T>);

impl<T> SetPatchSeed<T> {
    /// The seed.
    pub const SEED: Self = SetPatchSeed(PhantomData);
}

impl<'de, T: SetPatch<'de>> serde::de::DeserializeSeed<'de> for SetPatchSeed<T> {
    type Value = T;

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
        T::__morm_patch(d)
    }
}

/// A `#[col(not_null)] Option<T>` field: `None` is the column's default,
/// not yet written, so a `patch` view holds it as `Patch<T>`, with `None` as
/// `Missing` (R-0251).
#[doc(hidden)]
pub trait NotNullOption {
    /// `T`.
    type Inner;
    /// `None` as `Missing`, `Some(v)` as `Set(v)`.
    fn into_patch(self) -> Patch<Self::Inner>;
}

impl<T> NotNullOption for Option<T> {
    type Inner = T;
    fn into_patch(self) -> Patch<T> {
        match self {
            Some(v) => Patch::Set(v),
            None => Patch::Missing,
        }
    }
}

/// A field missing from the body: `None` for an `Option` field, however its
/// type is spelled, and an error naming the field for any other, as serde's
/// own derive does.
#[doc(hidden)]
pub fn missing_field<'de, T: serde::Deserialize<'de>, E: serde::de::Error>(
    name: &'static str,
) -> Result<T, E> {
    T::deserialize(Missing {
        name,
        error: PhantomData,
    })
}

/// The deserializer [`missing_field`] reads a missing field from.
struct Missing<E> {
    name: &'static str,
    error: PhantomData<E>,
}

impl<'de, E: serde::de::Error> serde::Deserializer<'de> for Missing<E> {
    type Error = E;

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, E> {
        Err(E::missing_field(self.name))
    }

    fn deserialize_option<V: serde::de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        visitor.visit_none()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use serde::de::value::{Error, StrDeserializer};
    use serde::de::{DeserializeSeed, IntoDeserializer};

    use super::*;

    // covers: R-0230, R-0244
    #[test]
    fn write_only_holds_a_value_for_the_write_only() {
        let w = WriteOnly::new("hash".to_owned());
        assert_eq!(w.for_write().map(String::as_str), Some("hash"));
        let unread = WriteOnly::<String>::__unread();
        assert_eq!(unread.for_write(), None);
    }

    // covers: R-0260
    #[test]
    fn redacted_values_print_as_stars() {
        assert_eq!(format!("{:?}", Redacted), "***");
        assert_eq!(
            format!("{:?}", RedactedPatch(&Patch::Set(WriteOnly::new(1)))),
            "Set(***)"
        );
        assert_eq!(
            format!("{:?}", RedactedPatch::<WriteOnly<i32>>(&Patch::Missing)),
            "Missing"
        );
    }

    // covers: R-0242
    #[test]
    fn a_field_name_is_its_position_and_an_unknown_one_is_refused() {
        const FIELDS: &[&str] = &["name", "email"];
        let d: StrDeserializer<'_, Error> = "email".into_deserializer();
        assert_eq!(FieldSeed(FIELDS).deserialize(d).unwrap(), 1);
        let d: StrDeserializer<'_, Error> = "is_admin".into_deserializer();
        let e = FieldSeed(FIELDS).deserialize(d).unwrap_err();
        assert_eq!(
            e.to_string(),
            "unknown field `is_admin`, expected `name` or `email`"
        );
    }

    // covers: R-0249
    #[test]
    fn a_missing_option_is_none_and_anything_else_an_error() {
        let none: Option<String> = missing_field::<_, Error>("bio").unwrap();
        assert_eq!(none, None);
        let e = missing_field::<String, Error>("name").unwrap_err();
        assert_eq!(e.to_string(), "missing field `name`");
    }
}
