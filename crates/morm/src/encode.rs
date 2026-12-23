//! The conversion layer's encodings (step 13, R-1207, R-1214): each value
//! type's [`Fits`] impls, which write the value as the carrier of the column
//! it's bound through, and the list impls, [`FitsList`] and an array value,
//! which write each element alike.
//!
//! A value fits a field without loss (R-1214): a type fits a field of its own
//! type; a narrower integer, or a `NonZero*` whose base is narrower or the
//! same, fits a wider integer field (a `NonZero*` field takes only a
//! `NonZero*`); `f32` fits `f64`; `&str`, `Box<str>`, `Cow<str>` and `String`
//! fit each other's fields; `&[u8]` fits `Vec<u8>`; `Decimal` fits
//! `morm::Numeric`. Each of these also fits an `Option` field of the same
//! type, and an `Option` value fits only an `Option` field (`convert`'s impl).
//! Anything else doesn't compile.
//!
//! The carrier is the column's, an explicit `sql` included, so a value writes
//! itself as that column's type (DG1): an integer as a wider integer column's
//! integer, as `numeric` or, for `u128`, as `uuid`'s 16 bytes, most
//! significant first; `f32` as `float8`; an instant on `timestamp` as its UTC
//! wall time and a naive time on `timestamptz` as UTC, which on the wire are
//! the same microseconds; `IpAddr` on `cidr`; a string as the `text` carrier
//! any text column, `json`, `jsonb` and a type morm doesn't know is cast from;
//! and each element of a list or an array the same way, as the array's
//! element type. No answer depends on the session's `TimeZone`. A carrier a
//! value can't be written as, which the macros never choose, is the driver's
//! error, never a guess.

use std::borrow::Cow;
use std::net::IpAddr;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};

use bytes::{BufMut, BytesMut};
use tokio_postgres::types::{IsNull, Kind, Type};

use crate::numeric::{BoxError, Numeric, encode_int};
use crate::param::{Fits, FitsList};
use crate::types::{Range, RangeElem, Timestamp};

pub(crate) type EncodeResult = Result<IsNull, BoxError>;

/// The error for a carrier a value isn't written as.
#[cold]
pub(crate) fn refused(value: &'static str, carrier: &Type) -> BoxError {
    format!("a {value} can't be sent as {carrier}").into()
}

/// How a value writes itself as a column's carrier. Not public API.
pub(crate) trait Put {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult;
}

/// An integer, as its sign and magnitude.
fn put_int(negative: bool, magnitude: u128, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
    let v = if negative {
        i128::try_from(magnitude).ok().map(|m| -m)
    } else {
        i128::try_from(magnitude).ok()
    };
    let wide = |name| v.ok_or_else(|| refused(name, carrier));
    match *carrier {
        Type::INT2 => {
            out.put_i16(i16::try_from(wide("number")?).map_err(|_| refused("number", carrier))?)
        }
        Type::INT4 => {
            out.put_i32(i32::try_from(wide("number")?).map_err(|_| refused("number", carrier))?)
        }
        Type::INT8 => {
            out.put_i64(i64::try_from(wide("number")?).map_err(|_| refused("number", carrier))?)
        }
        Type::NUMERIC => encode_int(negative, magnitude, out),
        // R-1207: a u128 on uuid is its 16 bytes, most significant first.
        Type::UUID if !negative => out.put_u128(magnitude),
        _ => return Err(refused("number", carrier)),
    }
    Ok(IsNull::No)
}

macro_rules! put_signed {
    ($($ty:ty),*) => {$(
        impl Put for $ty {
            #[inline]
            fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                let v = i128::from(*self);
                put_int(v < 0, v.unsigned_abs(), carrier, out)
            }
        }
    )*};
}

put_signed!(i8, i16, i32, i64, i128);

macro_rules! put_unsigned {
    ($($ty:ty),*) => {$(
        impl Put for $ty {
            #[inline]
            fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_int(false, u128::from(*self), carrier, out)
            }
        }
    )*};
}

put_unsigned!(u8, u16, u32, u64, u128);

macro_rules! put_nonzero {
    ($($ty:ty),*) => {$(
        impl Put for $ty {
            #[inline]
            fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                Put::put(&self.get(), carrier, out)
            }
        }
    )*};
}

put_nonzero!(
    NonZeroI8,
    NonZeroI16,
    NonZeroI32,
    NonZeroI64,
    NonZeroI128,
    NonZeroU8,
    NonZeroU16,
    NonZeroU32,
    NonZeroU64,
    NonZeroU128
);

impl Put for f32 {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::FLOAT4 => out.put_f32(*self),
            // Every f32 is exactly an f64 (R-1207).
            Type::FLOAT8 => out.put_f64(f64::from(*self)),
            _ => return Err(refused("f32", carrier)),
        }
        Ok(IsNull::No)
    }
}

impl Put for f64 {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::FLOAT8 => out.put_f64(*self),
            _ => return Err(refused("f64", carrier)),
        }
        Ok(IsNull::No)
    }
}

impl Put for bool {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::BOOL => out.put_u8(u8::from(*self)),
            _ => return Err(refused("bool", carrier)),
        }
        Ok(IsNull::No)
    }
}

/// Text as a text carrier: `text`, `varchar`, `bpchar`, `name` and `json`
/// take its bytes, and `jsonb` its version byte and then its bytes.
fn put_text(s: &str, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
    match *carrier {
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::JSON => {}
        Type::JSONB => out.put_u8(1),
        _ => return Err(refused("text", carrier)),
    }
    out.put_slice(s.as_bytes());
    Ok(IsNull::No)
}

impl Put for str {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl Put for char {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self.encode_utf8(&mut [0; 4]), carrier, out)
    }
}

impl Put for Numeric {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::NUMERIC => self.encode(out),
            _ => return Err(refused("Numeric", carrier)),
        }
        Ok(IsNull::No)
    }
}

#[cfg(feature = "decimal")]
impl Put for rust_decimal::Decimal {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::NUMERIC => crate::numeric::encode_decimal(self, out),
            _ => return Err(refused("Decimal", carrier)),
        }
        Ok(IsNull::No)
    }
}

/// An instant's or a naive time's microseconds since 2000-01-01, as both
/// `timestamptz` and `timestamp` hold them (R-1207).
pub(crate) fn put_micros(micros: i64, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
    match *carrier {
        Type::TIMESTAMPTZ | Type::TIMESTAMP => out.put_i64(micros),
        _ => return Err(refused("time", carrier)),
    }
    Ok(IsNull::No)
}

impl Put for Timestamp {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        let m = self
            .postgres_micros()
            .ok_or("the instant is past Postgres's range")?;
        put_micros(m, carrier, out)
    }
}

#[cfg(feature = "uuid")]
impl Put for uuid::Uuid {
    #[inline]
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::UUID => out.put_slice(self.as_bytes()),
            _ => return Err(refused("Uuid", carrier)),
        }
        Ok(IsNull::No)
    }
}

impl Put for serde_json::Value {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::JSON => {}
            Type::JSONB => out.put_u8(1),
            _ => return Err(refused("serde_json::Value", carrier)),
        }
        serde_json::to_writer(out.writer(), self)?;
        Ok(IsNull::No)
    }
}

/// `inet` and `cidr`'s family codes.
const PGSQL_AF_INET: u8 = 2;
const PGSQL_AF_INET6: u8 = 3;

// R-1207: an address on `inet`, or on `cidr` as a network of one address.
impl Put for IpAddr {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        let cidr = match *carrier {
            Type::INET => 0,
            Type::CIDR => 1,
            _ => return Err(refused("IpAddr", carrier)),
        };
        match self {
            IpAddr::V4(a) => {
                out.put_slice(&[PGSQL_AF_INET, 32, cidr, 4]);
                out.put_slice(&a.octets());
            }
            IpAddr::V6(a) => {
                out.put_slice(&[PGSQL_AF_INET6, 128, cidr, 16]);
                out.put_slice(&a.octets());
            }
        }
        Ok(IsNull::No)
    }
}

impl<T: RangeElem> Put for Range<T> {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        if *carrier != T::RANGE_TYPE {
            return Err(refused("range", carrier));
        }
        Range::put(self, out)?;
        Ok(IsNull::No)
    }
}

/// `value` fits fields of each of these types, and an `Option` of each (a
/// free reference to one gets its `Fits<&V>` from `field_value!`).
macro_rules! fits {
    ($value:ty: $($field:ty),+ $(,)?) => {
        $(
            impl Fits<$field> for $value {
                #[inline]
                fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                    Put::put(self, carrier, out)
                }
            }

            impl Fits<Option<$field>> for $value {
                #[inline]
                fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                    Put::put(self, carrier, out)
                }
            }
        )+
    };
}

// R-1214: each integer type fits every integer field that holds all of it.
#[allow(
    unused_imports,
    reason = "used by the chrono and time features' modules"
)]
pub(crate) use fits;

fits!(i8: i8, i16, i32, i64, i128);
fits!(i16: i16, i32, i64, i128);
fits!(i32: i32, i64, i128);
fits!(i64: i64, i128);
fits!(i128: i128);
fits!(u8: i16, u16, i32, u32, i64, u64, i128, u128);

// u8 on its own field, whose list is `bytea`: a list of them is copied as
// the bytes they are, at the driver's speed (S13-8).
impl Fits<u8> for u8 {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        Put::put(self, carrier, out)
    }

    #[inline]
    fn bytes(list: &[Self]) -> Option<&[u8]> {
        Some(list)
    }
}

impl Fits<Option<u8>> for u8 {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        Put::put(self, carrier, out)
    }
}
fits!(u16: u16, i32, u32, i64, u64, i128, u128);
fits!(u32: u32, i64, u64, i128, u128);
fits!(u64: u64, i128, u128);
fits!(u128: u128);
fits!(NonZeroI8: NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, i8, i16, i32, i64, i128);
fits!(NonZeroI16: NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, i16, i32, i64, i128);
fits!(NonZeroI32: NonZeroI32, NonZeroI64, NonZeroI128, i32, i64, i128);
fits!(NonZeroI64: NonZeroI64, NonZeroI128, i64, i128);
fits!(NonZeroI128: NonZeroI128, i128);
fits!(
    NonZeroU8: NonZeroU8, NonZeroI16, NonZeroU16, NonZeroI32, NonZeroU32, NonZeroI64, NonZeroU64,
    NonZeroI128, NonZeroU128, u8, i16, u16, i32, u32, i64, u64, i128, u128
);
fits!(
    NonZeroU16: NonZeroU16, NonZeroI32, NonZeroU32, NonZeroI64, NonZeroU64, NonZeroI128,
    NonZeroU128, u16, i32, u32, i64, u64, i128, u128
);
fits!(
    NonZeroU32: NonZeroU32, NonZeroI64, NonZeroU64, NonZeroI128, NonZeroU128, u32, i64, u64, i128,
    u128
);
fits!(NonZeroU64: NonZeroU64, NonZeroI128, NonZeroU128, u64, i128, u128);
fits!(NonZeroU128: NonZeroU128, u128);
fits!(f32: f32, f64);
fits!(f64: f64);
fits!(bool: bool);
fits!(char: char);
fits!(Numeric: Numeric);
fits!(Timestamp: Timestamp);
fits!(serde_json::Value: serde_json::Value);
fits!(IpAddr: IpAddr);
#[cfg(feature = "uuid")]
fits!(uuid::Uuid: uuid::Uuid);
#[cfg(feature = "decimal")]
fits!(rust_decimal::Decimal: rust_decimal::Decimal, Numeric);

/// The string types: each fits a field of each, and an `Option` of each.
macro_rules! fits_text {
    ($($value:ty),*) => {$(
        impl Fits<String> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl Fits<Option<String>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl Fits<Box<str>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl Fits<Option<Box<str>>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl<'c> Fits<Cow<'c, str>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl<'c> Fits<Option<Cow<'c, str>>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }

        impl<'c> Fits<&'c str> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_text(self, carrier, out)
            }
        }
    )*};
}

fits_text!(str, String, Box<str>);

impl<'v> Fits<String> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'v> Fits<Option<String>> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'v> Fits<Box<str>> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'v> Fits<Option<Box<str>>> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'c, 'v> Fits<Cow<'c, str>> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'c, 'v> Fits<Option<Cow<'c, str>>> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<'c, 'v> Fits<&'c str> for Cow<'v, str> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_text(self, carrier, out)
    }
}

impl<T: RangeElem + Sync> Fits<Range<T>> for Range<T> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        Put::put(self, carrier, out)
    }
}

impl<T: RangeElem + Sync> Fits<Option<Range<T>>> for Range<T> {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        Put::put(self, carrier, out)
    }
}

/// Writes `items` as `carrier`, an array type, each element through its
/// field's `Fits` as the array's element type; or, for `bytea`, a list of
/// `u8` as its bytes (R-0186).
fn put_list<T, V: Fits<T>>(items: &[V], carrier: &Type, out: &mut BytesMut) -> EncodeResult {
    if *carrier == Type::BYTEA {
        // A list of u8: its bytes, in one copy (S13-8).
        if let Some(bytes) = V::bytes(items) {
            out.put_slice(bytes);
            return Ok(IsNull::No);
        }
        // Any other element that fits a u8 field: written as an int2 and
        // read back, so the value's own encoder decides, with no heap use.
        for item in items {
            let at = out.len();
            item.encode(&Type::INT2, out)?;
            let b = out
                .get(at..at + 2)
                .and_then(|b| b.try_into().ok())
                .map(i16::from_be_bytes)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| refused("list", carrier))?;
            out.truncate(at);
            out.put_u8(b);
        }
        return Ok(IsNull::No);
    }
    let Kind::Array(member) = carrier.kind() else {
        return Err(refused("list", carrier));
    };
    let len = i32::try_from(items.len()).map_err(|_| "a list too long for an array")?;
    let items = items.iter();
    let start = out.len();
    out.put_i32(i32::from(len > 0));
    // Whether an element is NULL, filled in below.
    out.put_i32(0);
    out.put_u32(member.oid());
    if len > 0 {
        out.put_i32(len);
        out.put_i32(1);
    }
    let mut nulls = false;
    for item in items {
        let at = out.len();
        out.put_i32(0);
        match item.encode(member, out)? {
            IsNull::Yes => {
                out.truncate(at);
                out.put_i32(-1);
                nulls = true;
            }
            IsNull::No => {
                let n = i32::try_from(out.len() - at - 4).map_err(|_| "an element too long")?;
                out[at..at + 4].copy_from_slice(&n.to_be_bytes());
            }
        }
    }
    if nulls {
        out[start + 4..start + 8].copy_from_slice(&1i32.to_be_bytes());
    }
    Ok(IsNull::No)
}

/// A list fits a list field element by element: `Vec<V>`, `[V]` and `[V;
/// N]` on a `Vec<T>` field, or an `Option<Vec<T>>` one, and as a free list.
macro_rules! fits_list {
    ($([$($gen:tt)*] $value:ty),*) => {$(
        impl<T, V: Fits<T>, $($gen)*> Fits<Vec<T>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_list(&self[..], carrier, out)
            }
        }

        impl<T, V: Fits<T>, $($gen)*> Fits<Option<Vec<T>>> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_list(&self[..], carrier, out)
            }
        }

        impl<T, V: Fits<T>, $($gen)*> FitsList<T> for $value {
            #[inline]
            fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
                put_list(&self[..], carrier, out)
            }
        }
    )*};
}

fits_list!([] [V], [] Vec<V>, [const N: usize] [V; N]);

// A free list, `&[v]`: `[T]`'s `Param` encodes through it.
impl<T, V: Fits<T>> Fits<&[T]> for [V] {
    #[inline]
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_list(self, carrier, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes<T, V: Fits<T> + ?Sized>(v: &V, carrier: &Type) -> Vec<u8> {
        let mut out = BytesMut::new();
        assert!(matches!(v.encode(carrier, &mut out).unwrap(), IsNull::No));
        out.to_vec()
    }

    // covers: R-1207, R-1214
    #[test]
    fn a_value_writes_itself_as_its_columns_carrier() {
        // A narrower integer as the wider column's, or as numeric.
        assert_eq!(bytes::<i64, _>(&7_i16, &Type::INT8), 7_i64.to_be_bytes());
        assert_eq!(bytes::<u64, _>(&7_u32, &Type::INT8), 7_i64.to_be_bytes());
        let mut n = BytesMut::new();
        encode_int(false, u64::MAX.into(), &mut n);
        assert_eq!(bytes::<u64, _>(&u64::MAX, &Type::NUMERIC), n.to_vec());
        // A u128 on uuid: its 16 bytes, most significant first.
        let id = 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10_u128;
        assert_eq!(bytes::<u128, _>(&id, &Type::UUID), id.to_be_bytes());
        // f32 as float8, exactly.
        assert_eq!(
            bytes::<f64, _>(&0.1_f32, &Type::FLOAT8),
            f64::from(0.1_f32).to_be_bytes()
        );
        // Text as any text carrier; jsonb with its version byte.
        assert_eq!(bytes::<String, _>("ab", &Type::TEXT), b"ab");
        assert_eq!(
            bytes::<String, _>(&String::from("{}"), &Type::JSONB),
            b"\x01{}"
        );
        assert_eq!(
            bytes::<String, _>(&Cow::Borrowed("x"), &Type::VARCHAR),
            b"x"
        );
        // An address on cidr is a network of one address.
        let a: IpAddr = "10.0.0.1".parse().unwrap();
        assert_eq!(
            bytes::<IpAddr, _>(&a, &Type::CIDR),
            [2, 32, 1, 4, 10, 0, 0, 1]
        );
        assert_eq!(
            bytes::<IpAddr, _>(&a, &Type::INET),
            [2, 32, 0, 4, 10, 0, 0, 1]
        );
        // A NonZero value fits its base type's field, and an Option field.
        let nz = NonZeroU8::new(3).unwrap();
        assert_eq!(bytes::<i32, _>(&nz, &Type::INT4), 3_i32.to_be_bytes());
        assert_eq!(
            bytes::<Option<u8>, _>(&nz, &Type::INT2),
            3_i16.to_be_bytes()
        );
        // An instant on timestamp: the same microseconds, its UTC wall time.
        let t = Timestamp::from_unix_micros(crate::types::POSTGRES_EPOCH_MICROS + 5);
        assert_eq!(
            bytes::<Timestamp, _>(&t, &Type::TIMESTAMP),
            5_i64.to_be_bytes()
        );
        // A carrier a value isn't written as is an error, never a guess.
        let mut out = BytesMut::new();
        assert!(Fits::<i64>::encode(&1_i64, &Type::TEXT, &mut out).is_err());
        assert!(Fits::<i64>::encode(&-1_i64, &Type::UUID, &mut out).is_err());
        // An Option value: None is NULL.
        let none: Option<i32> = None;
        assert!(matches!(
            Fits::<Option<i64>>::encode(&none, &Type::INT8, &mut out).unwrap(),
            IsNull::Yes
        ));
    }

    // covers: R-1214
    #[test]
    fn the_conversions_r1214_lists_beyond_a_wider_field() {
        // S13-10: each string type into a Box<str> and a Cow<str> field, as
        // into a String one, each as its text.
        let s = String::from("ab");
        let b: Box<str> = "ab".into();
        let c: Cow<'static, str> = Cow::Borrowed("ab");
        for field in [
            bytes::<Box<str>, _>(&s, &Type::TEXT),
            bytes::<Box<str>, _>("ab", &Type::TEXT),
            bytes::<Box<str>, _>(&b, &Type::TEXT),
            bytes::<Box<str>, _>(&c, &Type::TEXT),
            bytes::<Cow<'static, str>, _>(&s, &Type::VARCHAR),
            bytes::<Cow<'static, str>, _>("ab", &Type::TEXT),
            bytes::<Cow<'static, str>, _>(&b, &Type::TEXT),
            bytes::<Cow<'static, str>, _>(&c, &Type::TEXT),
            bytes::<Option<Cow<'static, str>>, _>(&b, &Type::TEXT),
            bytes::<Option<Box<str>>, _>(&c, &Type::TEXT),
        ] {
            assert_eq!(field, b"ab");
        }
        // A NonZero* into its base type's field and into wider integer and
        // NonZero* fields, as the same number.
        let nz = NonZeroI32::new(-7).unwrap();
        assert_eq!(bytes::<i32, _>(&nz, &Type::INT4), (-7_i32).to_be_bytes());
        assert_eq!(bytes::<i64, _>(&nz, &Type::INT8), (-7_i64).to_be_bytes());
        assert_eq!(
            bytes::<NonZeroI64, _>(&nz, &Type::INT8),
            (-7_i64).to_be_bytes()
        );
        let nu = NonZeroU64::new(u64::MAX).unwrap();
        let mut n = BytesMut::new();
        encode_int(false, u64::MAX.into(), &mut n);
        assert_eq!(bytes::<u64, _>(&nu, &Type::NUMERIC), n.to_vec());
        assert_eq!(bytes::<NonZeroU128, _>(&nu, &Type::NUMERIC), n.to_vec());
        // Decimal into a Numeric field: the same numeric, its scale kept.
        #[cfg(feature = "decimal")]
        {
            let d = rust_decimal::Decimal::new(-1250, 3);
            let mut want = BytesMut::new();
            crate::numeric::encode_decimal(&d, &mut want);
            assert_eq!(bytes::<Numeric, _>(&d, &Type::NUMERIC), want.to_vec());
            let back = Numeric::decode(&bytes::<Option<Numeric>, _>(&d, &Type::NUMERIC)).unwrap();
            assert_eq!(back.to_string(), "-1.250");
        }
        // And nothing narrower: a NonZero* field takes no plain integer,
        // and a Decimal field no Numeric (tests/ui/fail/conversions_r1214_doesnt_list.rs).
        fn fits<T, V: Fits<T>>() {}
        fits::<NonZeroI64, NonZeroI8>();
        fits::<u128, NonZeroU8>();
    }

    // covers: R-1207, R-0186
    #[test]
    fn bytea_writes_at_the_drivers_speed() {
        // S13-8: a list of u8 on bytea is one copy of its bytes, as
        // tokio-postgres's own Vec<u8> encoding is, never a byte at a time.
        use std::time::{Duration, Instant};
        use tokio_postgres::types::ToSql;
        let data: Vec<u8> = (0..16 << 20).map(|i: u32| i as u8).collect();
        assert_eq!(
            <u8 as Fits<u8>>::bytes(&data).map(<[u8]>::len),
            Some(data.len())
        );
        let best = |f: &dyn Fn(&mut BytesMut)| {
            let mut out = BytesMut::with_capacity(data.len());
            (0..5)
                .map(|_| {
                    out.clear();
                    let start = Instant::now();
                    f(&mut out);
                    start.elapsed()
                })
                .min()
                .unwrap_or(Duration::MAX)
        };
        let ours = best(&|out| {
            Fits::<Vec<u8>>::encode(&data, &Type::BYTEA, out).unwrap();
        });
        let theirs = best(&|out| {
            data.to_sql(&Type::BYTEA, out).unwrap();
        });
        // The same copy; a byte-at-a-time path is 15 times slower or more.
        assert!(
            ours <= theirs * 3 + Duration::from_millis(2),
            "morm {ours:?}, tokio-postgres {theirs:?}"
        );
        let mut a = BytesMut::new();
        let mut b = BytesMut::new();
        Fits::<Vec<u8>>::encode(&data[..], &Type::BYTEA, &mut a).unwrap();
        data.to_sql(&Type::BYTEA, &mut b).unwrap();
        assert_eq!(a, b);
    }

    // covers: R-1207, R-1214, R-1213
    #[test]
    fn a_list_writes_each_element_alike() {
        // Vec<i16> on integer[]: each element as int4.
        let raw = bytes::<Vec<i32>, _>(&vec![1_i16, -2], &Type::INT4_ARRAY);
        let back: Vec<i32> =
            tokio_postgres::types::FromSql::from_sql(&Type::INT4_ARRAY, &raw).unwrap();
        assert_eq!(back, [1, -2]);
        // NULL elements, and the flag that says there are some.
        let raw = bytes::<Vec<Option<String>>, _>(&[Some("a"), None], &Type::TEXT_ARRAY);
        let back: Vec<Option<String>> =
            tokio_postgres::types::FromSql::from_sql(&Type::TEXT_ARRAY, &raw).unwrap();
        assert_eq!(back, [Some("a".into()), None]);
        // An empty list has no dimensions.
        let empty: [i64; 0] = [];
        let raw = bytes::<Vec<i64>, _>(&empty, &Type::INT8_ARRAY);
        assert_eq!(raw.len(), 12);
        // A list of u8 on bytea is its bytes, and on int2[] each a number.
        assert_eq!(
            bytes::<Vec<u8>, _>(&[0_u8, 255][..], &Type::BYTEA),
            [0, 255]
        );
        let raw = bytes::<Vec<u8>, _>(&vec![7_u8], &Type::INT2_ARRAY);
        let back: Vec<i16> =
            tokio_postgres::types::FromSql::from_sql(&Type::INT2_ARRAY, &raw).unwrap();
        assert_eq!(back, [7]);
        // FitsList: a list through a scalar column's list carrier.
        let mut out = BytesMut::new();
        FitsList::<i64>::encode(&[1_i32, 2], &Type::INT8_ARRAY, &mut out).unwrap();
        let back: Vec<i64> =
            tokio_postgres::types::FromSql::from_sql(&Type::INT8_ARRAY, &out).unwrap();
        assert_eq!(back, [1, 2]);
        assert!(FitsList::<i64>::encode(&[1_i32], &Type::INT8, &mut out).is_err());
    }
}
