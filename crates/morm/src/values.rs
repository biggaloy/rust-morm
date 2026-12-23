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

impl<T: for<'de> serde::Deserialize<'de>> DeserializeProbe<T> {
    /// `T` implements `Deserialize`.
    pub const DESERIALIZE: bool = true;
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
