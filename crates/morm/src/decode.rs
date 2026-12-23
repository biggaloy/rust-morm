//! How `#[model]`'s readers decode a field: hidden, not public API.
//!
//! Each field is read in one of two ways, chosen at compile time for its type
//! (R-0925: static dispatch, no pointer, no allocation of morm's own):
//!
//! - A type that implements [`Decode`], morm's own decoder, is read through
//!   [`Read`], which hands tokio-postgres's `FromSql` the column the field was
//!   built against (`C`, from the field's `sql`, or [`col::OWN`] for the type's
//!   own column). These are the types tokio-postgres has no decoder for, or
//!   none that checks a range: every integer type, `NonZero*` and `char`, and
//!   `Option` and `Vec` of them. A value the field can't hold, because a
//!   column's CHECK was removed outside morm, is [`Error::OutOfRange`] naming
//!   the column, never a wrapped value (R-0202).
//! - Any other type is read through its own `FromSql`, as a user's type is.
//!
//! [`Probe`] picks between them: its inherent `read` exists only for a
//! `Decode` type, and [`ReadFromSql`], in scope where `#[model]` calls it,
//! gives every other type the `FromSql` path. Inherent items are found first,
//! so a type alias resolves to the same choice as the type it names.

use std::error::Error as StdError;
use std::fmt;
use std::marker::PhantomData;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};

use tokio_postgres::Row;
use tokio_postgres::row::RowIndex;
use tokio_postgres::types::{FromSql, Kind, Type, WasNull};

use crate::{Error, Result};

type BoxError = Box<dyn StdError + Sync + Send>;

/// The column a field was built against, as `#[model]` reads it from the
/// field's `sql`: the const parameter of [`Read`]. For a list field, the
/// column of its elements.
pub mod col {
    /// No `sql`, or one that isn't below: the field type's own column.
    pub const OWN: u8 = 0;
    /// `smallint`.
    pub const INT2: u8 = 1;
    /// `integer`.
    pub const INT4: u8 = 2;
    /// `bigint`.
    pub const INT8: u8 = 3;
    /// `numeric`, with any precision and scale.
    pub const NUMERIC: u8 = 4;
    /// `uuid`, which `u128` may sit on (R-0203).
    pub const UUID: u8 = 5;
}

/// A value the field's type can't hold, which [`read_error`] turns into
/// [`Error::OutOfRange`] naming the column.
#[derive(Debug)]
pub struct OutOfRange;

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the value is outside the range of the field's Rust type")
    }
}

impl StdError for OutOfRange {}

pub(crate) fn out_of_range() -> BoxError {
    // A zero-sized error: boxing it allocates nothing.
    Box::new(OutOfRange)
}

/// morm's own decoder of a field type, from a column it was built against.
pub trait Decode: Sized {
    /// Whether a result column of type `ty` is the column `col` this type
    /// reads ([`col`]).
    fn accepts(col: u8, ty: &Type) -> bool;
    /// Decodes a value of `ty`, which [`accepts`](Self::accepts) took.
    fn decode(col: u8, ty: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError>;
    /// A `NULL`: an error but for an `Option`.
    fn decode_null(ty: &Type) -> std::result::Result<Self, BoxError> {
        let _ = ty;
        Err(Box::new(WasNull))
    }
}

/// A field of type `T` read as column `C` ([`col`]), through tokio-postgres's
/// `FromSql`, so its type check and its errors are the driver's own.
pub struct Read<T, const C: u8>(pub T);

impl<'a, T: Decode, const C: u8> FromSql<'a> for Read<T, C> {
    #[inline]
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, BoxError> {
        T::decode(C, ty, raw).map(Read)
    }

    #[inline]
    fn from_sql_null(ty: &Type) -> std::result::Result<Self, BoxError> {
        T::decode_null(ty).map(Read)
    }

    #[inline]
    fn accepts(ty: &Type) -> bool {
        T::accepts(C, ty)
    }
}

/// A driver error from reading the column named `column`: a value its field
/// can't hold is [`Error::OutOfRange`] naming the column, anything else
/// [`Error::Postgres`].
#[cold]
pub fn read_error(e: tokio_postgres::Error, column: &'static str) -> Error {
    if e.source().is_some_and(|s| s.is::<OutOfRange>()) {
        Error::OutOfRange {
            field: Some(column),
        }
    } else {
        Error::Postgres(Box::new(e))
    }
}

/// Picks how a field of type `T` is read: see the module's documentation.
pub struct Probe<T: ?Sized>(PhantomData<T>);

impl<T: Decode> Probe<T> {
    /// Reads the field from `idx`, as the column `C` it was built against.
    #[inline]
    pub fn read<I: RowIndex + fmt::Display, const C: u8>(
        row: &Row,
        idx: I,
        column: &'static str,
    ) -> Result<T> {
        match row.try_get::<I, Read<T, C>>(idx) {
            Ok(v) => Ok(v.0),
            Err(e) => Err(read_error(e, column)),
        }
    }
}

/// The `FromSql` path, for a type with no [`Decode`]: `#[model]` brings it
/// into scope, and [`Probe`]'s inherent `read` comes first where it exists.
pub trait ReadFromSql<T> {
    /// Reads the field from `idx` through its own `FromSql`.
    fn read<'r, I: RowIndex + fmt::Display, const C: u8>(
        row: &'r Row,
        idx: I,
        column: &'static str,
    ) -> Result<T>
    where
        T: FromSql<'r>;
}

impl<T> ReadFromSql<T> for Probe<T> {
    #[inline]
    fn read<'r, I: RowIndex + fmt::Display, const C: u8>(
        row: &'r Row,
        idx: I,
        column: &'static str,
    ) -> Result<T>
    where
        T: FromSql<'r>,
    {
        let _ = column;
        row.try_get(idx).map_err(|e| Error::Postgres(Box::new(e)))
    }
}

/// An integer as a sign and a magnitude, wide enough for every integer
/// column and Rust integer type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Int {
    negative: bool,
    magnitude: u128,
}

impl Int {
    fn signed(v: i64) -> Int {
        Int {
            negative: v < 0,
            magnitude: u128::from(v.unsigned_abs()),
        }
    }
}

fn fixed<const N: usize>(raw: &[u8]) -> std::result::Result<[u8; N], BoxError> {
    raw.try_into()
        .map_err(|_| format!("expected {N} bytes, got {}", raw.len()).into())
}

/// A `numeric` holding an integer: anything after the point, `NaN` or an
/// infinity is out of range of every integer type.
fn numeric(raw: &[u8]) -> std::result::Result<Int, BoxError> {
    let header: [u8; 8] = raw
        .get(..8)
        .and_then(|h| h.try_into().ok())
        .ok_or("a numeric shorter than its header")?;
    let ndigits = usize::from(u16::from_be_bytes([header[0], header[1]]));
    let weight = i16::from_be_bytes([header[2], header[3]]);
    let sign = u16::from_be_bytes([header[4], header[5]]);
    let digits = &raw[8..];
    if digits.len() != ndigits * 2 {
        return Err("a numeric whose length doesn't match its digits".into());
    }
    let negative = match sign {
        0x0000 => false,
        0x4000 => true,
        // NaN, Infinity and -Infinity.
        _ => return Err(out_of_range()),
    };
    let digit = |k: usize| -> std::result::Result<u128, BoxError> {
        let d = u16::from_be_bytes([digits[k * 2], digits[k * 2 + 1]]);
        if d >= 10_000 {
            return Err("a numeric digit past 9999".into());
        }
        Ok(u128::from(d))
    };
    let mut magnitude: u128 = 0;
    // Digits in base 10000, the first one weight places before the point.
    let whole = usize::try_from(i32::from(weight) + 1).unwrap_or(0);
    for k in 0..whole {
        let d = if k < ndigits { digit(k)? } else { 0 };
        magnitude = magnitude
            .checked_mul(10_000)
            .and_then(|m| m.checked_add(d))
            .ok_or_else(out_of_range)?;
    }
    for k in whole..ndigits {
        if digit(k)? != 0 {
            return Err(out_of_range());
        }
    }
    Ok(Int {
        negative: negative && magnitude != 0,
        magnitude,
    })
}

/// The integer in a column `code` ([`col`]) names, which `accepts` checked
/// is the column's type. `code` is a constant where the macro calls it, so
/// the match is chosen at compile time.
#[inline]
fn integer(code: u8, raw: &[u8]) -> std::result::Result<Int, BoxError> {
    Ok(match code {
        col::INT2 => Int::signed(i16::from_be_bytes(fixed(raw)?).into()),
        col::INT4 => Int::signed(i32::from_be_bytes(fixed(raw)?).into()),
        col::INT8 => Int::signed(i64::from_be_bytes(fixed(raw)?)),
        col::NUMERIC => numeric(raw)?,
        col::UUID => Int {
            negative: false,
            magnitude: u128::from_be_bytes(fixed(raw)?),
        },
        _ => return Err("not an integer column".into()),
    })
}

// The integer columns, as references a `const` can hold: a `Type` has a
// destructor, so `&Type::INT2` in a function would be a temporary.
const INT2: &Type = &Type::INT2;
const INT4: &Type = &Type::INT4;
const INT8: &Type = &Type::INT8;
const NUMERIC: &Type = &Type::NUMERIC;
const UUID: &Type = &Type::UUID;

/// The column type `col` names, with `own` for [`col::OWN`].
fn column_type(col: u8, own: &'static Type) -> Option<&'static Type> {
    match col {
        col::OWN => Some(own),
        col::INT2 => Some(INT2),
        col::INT4 => Some(INT4),
        col::INT8 => Some(INT8),
        col::NUMERIC => Some(NUMERIC),
        col::UUID => Some(UUID),
        _ => None,
    }
}

/// An integer type: its own column, whether it may sit on `uuid`, and how it
/// takes an [`Int`].
trait Integer: Sized {
    const OWN: &'static Type;
    /// [`OWN`](Self::OWN) as a [`col`] code.
    const OWN_CODE: u8;
    const ON_UUID: bool = false;
    fn from_int(v: Int) -> Option<Self>;
    /// The value read straight from its own column's bytes, with no range
    /// to check: `i16`, `i32` and `i64` on their own columns. R-0925: the
    /// usual path costs what tokio-postgres's own decoder does.
    #[inline]
    fn exact(code: u8, raw: &[u8]) -> Option<std::result::Result<Self, BoxError>> {
        let _ = (code, raw);
        None
    }
}

macro_rules! integer {
    ($($ty:ty: $own:ident),* $(,)?) => {$(
        impl Integer for $ty {
            const OWN: &'static Type = $own;
            const OWN_CODE: u8 = col::$own;

            #[inline]
            fn from_int(v: Int) -> Option<Self> {
                if v.negative {
                    // -magnitude, which fits only if magnitude <= |MIN|.
                    let m = i128::try_from(v.magnitude).ok().map(|m| -m)
                        .or((v.magnitude == 1 << 127).then_some(i128::MIN))?;
                    <$ty>::try_from(m).ok()
                } else {
                    <$ty>::try_from(v.magnitude).ok()
                }
            }
        }
    )*};
}

integer!(
    i8: INT2, i128: NUMERIC,
    u8: INT2, u16: INT4, u32: INT8, u64: NUMERIC,
);

macro_rules! exact_integer {
    ($($ty:ty: $own:ident),* $(,)?) => {$(
        impl Integer for $ty {
            const OWN: &'static Type = $own;
            const OWN_CODE: u8 = col::$own;

            #[inline]
            fn from_int(v: Int) -> Option<Self> {
                if v.negative {
                    let m = i128::try_from(v.magnitude).ok().map(|m| -m)?;
                    <$ty>::try_from(m).ok()
                } else {
                    <$ty>::try_from(v.magnitude).ok()
                }
            }

            #[inline]
            fn exact(code: u8, raw: &[u8]) -> Option<std::result::Result<Self, BoxError>> {
                (code == col::$own).then(|| fixed(raw).map(<$ty>::from_be_bytes))
            }
        }
    )*};
}

exact_integer!(i16: INT2, i32: INT4, i64: INT8);

impl Integer for u128 {
    const OWN: &'static Type = NUMERIC;
    const OWN_CODE: u8 = col::NUMERIC;
    const ON_UUID: bool = true;

    #[inline]
    fn from_int(v: Int) -> Option<Self> {
        (!v.negative).then_some(v.magnitude)
    }
}

macro_rules! nonzero {
    ($($ty:ty: $base:ty),* $(,)?) => {$(
        impl Integer for $ty {
            const OWN: &'static Type = <$base as Integer>::OWN;
            const OWN_CODE: u8 = <$base as Integer>::OWN_CODE;
            const ON_UUID: bool = <$base as Integer>::ON_UUID;

            #[inline]
            fn from_int(v: Int) -> Option<Self> {
                <$ty>::new(<$base>::from_int(v)?)
            }
        }
    )*};
}

nonzero!(
    NonZeroI8: i8, NonZeroI16: i16, NonZeroI32: i32, NonZeroI64: i64, NonZeroI128: i128,
    NonZeroU8: u8, NonZeroU16: u16, NonZeroU32: u32, NonZeroU64: u64, NonZeroU128: u128,
);

macro_rules! decode_integer {
    ($($ty:ty),* $(,)?) => {$(
        impl Decode for $ty {
            #[inline]
            fn accepts(col: u8, ty: &Type) -> bool {
                if col == col::UUID && !<$ty as Integer>::ON_UUID {
                    return false;
                }
                column_type(col, <$ty as Integer>::OWN).is_some_and(|c| c == ty)
            }

            #[inline]
            fn decode(col: u8, _: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
                // `accepts` took only the column `col` names, which is a
                // constant here, so the read below is chosen at compile time.
                let code = if col == col::OWN { <$ty as Integer>::OWN_CODE } else { col };
                if let Some(v) = <$ty as Integer>::exact(code, raw) {
                    return v;
                }
                <$ty>::from_int(integer(code, raw)?).ok_or_else(out_of_range)
            }
        }

        impl Elem for $ty {}
    )*};
}

decode_integer!(
    i8,
    i16,
    i32,
    i64,
    i128,
    u16,
    u32,
    u64,
    u128,
    NonZeroI8,
    NonZeroI16,
    NonZeroI32,
    NonZeroI64,
    NonZeroI128,
    NonZeroU8,
    NonZeroU16,
    NonZeroU32,
    NonZeroU64,
    NonZeroU128,
);

// u8's list is `bytea` (R-0186), so it isn't an element of the array
// `Vec<T>` reads: `Vec<u8>` has a decoder of its own, below.
impl Decode for u8 {
    #[inline]
    fn accepts(col: u8, ty: &Type) -> bool {
        col != col::UUID && column_type(col, INT2).is_some_and(|c| c == ty)
    }

    #[inline]
    fn decode(col: u8, _: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
        let code = if col == col::OWN { col::INT2 } else { col };
        u8::from_int(integer(code, raw)?).ok_or_else(out_of_range)
    }
}

/// The text column types a `char` reads.
fn is_text(ty: &Type) -> bool {
    matches!(*ty, Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME)
}

// R-0199: a `char` is a `text` holding exactly one character.
impl Decode for char {
    #[inline]
    fn accepts(_: u8, ty: &Type) -> bool {
        is_text(ty)
    }

    #[inline]
    fn decode(_: u8, _: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
        let s = std::str::from_utf8(raw)?;
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(out_of_range()),
        }
    }
}

impl Elem for char {}

impl<T: Decode> Decode for Option<T> {
    #[inline]
    fn accepts(col: u8, ty: &Type) -> bool {
        T::accepts(col, ty)
    }

    #[inline]
    fn decode(col: u8, ty: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
        T::decode(col, ty, raw).map(Some)
    }

    #[inline]
    fn decode_null(_: &Type) -> std::result::Result<Self, BoxError> {
        Ok(None)
    }
}

/// An element of an array `Vec<T>` reads with [`Decode`]: every scalar that
/// has one but `u8`, whose list is `bytea`.
pub trait Elem {}

impl<T: Elem> Elem for Option<T> {}

/// Reads a one-dimensional array's elements, each through `T`.
fn array<T: Decode>(col: u8, member: &Type, raw: &[u8]) -> std::result::Result<Vec<T>, BoxError> {
    let word = |at: usize| -> std::result::Result<i32, BoxError> {
        raw.get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map(i32::from_be_bytes)
            .ok_or_else(|| "an array cut short".into())
    };
    let dims = word(0)?;
    if dims == 0 {
        return Ok(Vec::new());
    }
    if dims != 1 {
        return Err("an array of more than one dimension".into());
    }
    let len = usize::try_from(word(12)?).map_err(|_| "a negative array length")?;
    let mut at = 20;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let n = word(at)?;
        at += 4;
        if n < 0 {
            out.push(T::decode_null(member)?);
        } else {
            let n = usize::try_from(n).map_err(|_| "a negative element length")?;
            let bytes = raw.get(at..at + n).ok_or("an array element cut short")?;
            at += n;
            out.push(T::decode(col, member, bytes)?);
        }
    }
    if at != raw.len() {
        return Err("bytes left after an array's elements".into());
    }
    Ok(out)
}

fn member(ty: &Type) -> Option<&Type> {
    match ty.kind() {
        Kind::Array(member) => Some(member),
        _ => None,
    }
}

impl<T: Decode + Elem> Decode for Vec<T> {
    #[inline]
    fn accepts(col: u8, ty: &Type) -> bool {
        member(ty).is_some_and(|m| T::accepts(col, m))
    }

    fn decode(col: u8, ty: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
        let member = member(ty).ok_or("not an array")?;
        array(col, member, raw)
    }
}

// R-0186: `Vec<u8>` is `bytea`; on an integer array's `sql`, an array of
// `smallint` or wider, each element checked.
impl Decode for Vec<u8> {
    #[inline]
    fn accepts(col: u8, ty: &Type) -> bool {
        match col {
            col::OWN => *ty == Type::BYTEA,
            _ => member(ty).is_some_and(|m| u8::accepts(col, m)),
        }
    }

    fn decode(col: u8, ty: &Type, raw: &[u8]) -> std::result::Result<Self, BoxError> {
        match member(ty) {
            None => Ok(raw.to_vec()),
            Some(member) => array(col, member, raw),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numeric_bytes(weight: i16, sign: u16, digits: &[u16]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&u16::try_from(digits.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&weight.to_be_bytes());
        out.extend_from_slice(&sign.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        for d in digits {
            out.extend_from_slice(&d.to_be_bytes());
        }
        out
    }

    fn is_out_of_range(e: &BoxError) -> bool {
        e.is::<OutOfRange>()
    }

    // covers: R-0202, R-0195, R-0196, R-0197
    #[test]
    fn a_numeric_reads_as_an_integer_only_when_it_holds_one() {
        // 18446744073709551615 = 1844 6744 0737 0955 1615 in base 10000.
        let max = numeric_bytes(4, 0, &[1844, 6744, 737, 955, 1615]);
        assert_eq!(
            <u64 as Decode>::decode(col::OWN, &Type::NUMERIC, &max).unwrap(),
            u64::MAX
        );
        // One past it is out of range, never wrapped.
        let past = numeric_bytes(4, 0, &[1844, 6744, 737, 955, 1616]);
        assert!(is_out_of_range(
            &<u64 as Decode>::decode(col::OWN, &Type::NUMERIC, &past).unwrap_err()
        ));
        // 120000 is 12 * 10000^1: the trailing zero digit is left out.
        let trailing = numeric_bytes(1, 0x4000, &[12]);
        assert_eq!(
            <i64 as Decode>::decode(col::NUMERIC, &Type::NUMERIC, &trailing).unwrap(),
            -120_000
        );
        // 1.5 has a digit after the point; NaN and the infinities hold no
        // integer.
        let half = numeric_bytes(0, 0, &[1, 5000]);
        assert!(is_out_of_range(
            &<i64 as Decode>::decode(col::NUMERIC, &Type::NUMERIC, &half).unwrap_err()
        ));
        for sign in [0xC000, 0xD000, 0xF000] {
            let special = numeric_bytes(0, sign, &[]);
            assert!(is_out_of_range(
                &<i128 as Decode>::decode(col::OWN, &Type::NUMERIC, &special).unwrap_err()
            ));
        }
        // 0.0001 is all after the point.
        let tiny = numeric_bytes(-1, 0, &[1]);
        assert!(is_out_of_range(
            &<u128 as Decode>::decode(col::OWN, &Type::NUMERIC, &tiny).unwrap_err()
        ));
        // Zero has no digits; -0 is 0.
        assert_eq!(
            <i128 as Decode>::decode(col::OWN, &Type::NUMERIC, &numeric_bytes(0, 0x4000, &[]))
                .unwrap(),
            0
        );
        // i128::MIN, and u128::MAX, at the edges of their range.
        let min = numeric_bytes(
            9,
            0x4000,
            &[170, 1411, 8346, 469, 2317, 3168, 7303, 7158, 8410, 5728],
        );
        assert_eq!(
            <i128 as Decode>::decode(col::OWN, &Type::NUMERIC, &min).unwrap(),
            i128::MIN
        );
        let umax = numeric_bytes(
            9,
            0,
            &[340, 2823, 6692, 938, 4634, 6337, 4607, 4317, 6821, 1455],
        );
        assert_eq!(
            <u128 as Decode>::decode(col::OWN, &Type::NUMERIC, &umax).unwrap(),
            u128::MAX
        );
        assert!(is_out_of_range(
            &<i128 as Decode>::decode(col::OWN, &Type::NUMERIC, &umax).unwrap_err()
        ));
        // A malformed value is the driver's error, not a range error.
        assert!(!is_out_of_range(
            &<u64 as Decode>::decode(col::OWN, &Type::NUMERIC, &max[..9]).unwrap_err()
        ));
    }

    // covers: R-0191, R-0192, R-0193, R-0194, R-0198, R-0202
    #[test]
    fn a_wider_column_reads_only_what_the_field_holds() {
        let int8 = |v: i64| v.to_be_bytes();
        assert_eq!(
            <i32 as Decode>::decode(col::INT8, &Type::INT8, &int8(-5)).unwrap(),
            -5
        );
        assert!(is_out_of_range(
            &<i32 as Decode>::decode(col::INT8, &Type::INT8, &int8(1 << 31)).unwrap_err()
        ));
        assert!(is_out_of_range(
            &<u32 as Decode>::decode(col::OWN, &Type::INT8, &int8(-1)).unwrap_err()
        ));
        assert_eq!(
            <u32 as Decode>::decode(col::OWN, &Type::INT8, &int8(4_294_967_295)).unwrap(),
            u32::MAX
        );
        assert!(is_out_of_range(
            &<u16 as Decode>::decode(col::OWN, &Type::INT4, &65_536i32.to_be_bytes()).unwrap_err()
        ));
        assert!(is_out_of_range(
            &<i8 as Decode>::decode(col::OWN, &Type::INT2, &128i16.to_be_bytes()).unwrap_err()
        ));
        assert_eq!(
            <u8 as Decode>::decode(col::OWN, &Type::INT2, &255i16.to_be_bytes()).unwrap(),
            255
        );
        assert!(is_out_of_range(
            &<NonZeroI64 as Decode>::decode(col::OWN, &Type::INT8, &int8(0)).unwrap_err()
        ));
        assert_eq!(
            <NonZeroU16 as Decode>::decode(col::OWN, &Type::INT4, &7i32.to_be_bytes())
                .unwrap()
                .get(),
            7
        );
    }

    // covers: R-0186, R-0201, R-0203, R-0925
    #[test]
    fn each_type_accepts_only_the_column_it_was_built_against() {
        assert!(<i32 as Decode>::accepts(col::OWN, &Type::INT4));
        assert!(!<i32 as Decode>::accepts(col::OWN, &Type::INT8));
        assert!(<i32 as Decode>::accepts(col::INT8, &Type::INT8));
        assert!(!<i32 as Decode>::accepts(col::INT8, &Type::INT4));
        assert!(<u64 as Decode>::accepts(col::OWN, &Type::NUMERIC));
        assert!(<u8 as Decode>::accepts(col::OWN, &Type::INT2));
        // Only u128 sits on uuid (R-0203).
        assert!(<u128 as Decode>::accepts(col::UUID, &Type::UUID));
        assert!(<NonZeroU128 as Decode>::accepts(col::UUID, &Type::UUID));
        assert!(!<u64 as Decode>::accepts(col::UUID, &Type::UUID));
        assert!(!<u8 as Decode>::accepts(col::UUID, &Type::UUID));
        let id = 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef_u128;
        assert_eq!(
            <u128 as Decode>::decode(col::UUID, &Type::UUID, &id.to_be_bytes()).unwrap(),
            id
        );
        assert!(<char as Decode>::accepts(col::OWN, &Type::TEXT));
        assert!(<char as Decode>::accepts(col::OWN, &Type::VARCHAR));
        assert!(!<char as Decode>::accepts(col::OWN, &Type::INT4));
        assert!(<Option<u16> as Decode>::accepts(col::OWN, &Type::INT4));
        assert!(<Vec<u8> as Decode>::accepts(col::OWN, &Type::BYTEA));
        assert!(!<Vec<u8> as Decode>::accepts(col::OWN, &Type::INT2_ARRAY));
        assert!(<Vec<u8> as Decode>::accepts(col::INT2, &Type::INT2_ARRAY));
        assert!(<Vec<u16> as Decode>::accepts(col::OWN, &Type::INT4_ARRAY));
        assert!(<Vec<Option<i64>> as Decode>::accepts(
            col::NUMERIC,
            &Type::NUMERIC_ARRAY
        ));
        assert!(!<Vec<u16> as Decode>::accepts(col::OWN, &Type::INT4));
    }

    // covers: R-0199, R-0186
    #[test]
    fn a_char_is_exactly_one_character() {
        assert_eq!(
            <char as Decode>::decode(col::OWN, &Type::TEXT, "é".as_bytes()).unwrap(),
            'é'
        );
        assert!(is_out_of_range(
            &<char as Decode>::decode(col::OWN, &Type::TEXT, b"ab").unwrap_err()
        ));
        assert!(is_out_of_range(
            &<char as Decode>::decode(col::OWN, &Type::TEXT, b"").unwrap_err()
        ));
        assert!(!is_out_of_range(
            &<char as Decode>::decode(col::OWN, &Type::TEXT, &[0xff]).unwrap_err()
        ));
        assert!(
            <char as Decode>::decode_null(&Type::TEXT)
                .unwrap_err()
                .is::<WasNull>()
        );
        assert_eq!(
            <Option<char> as Decode>::decode_null(&Type::TEXT).unwrap(),
            None
        );
    }

    fn array_bytes(member: &Type, elements: &[Option<&[u8]>]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&1i32.to_be_bytes());
        out.extend_from_slice(&i32::from(elements.iter().any(Option::is_none)).to_be_bytes());
        out.extend_from_slice(&member.oid().to_be_bytes());
        out.extend_from_slice(&i32::try_from(elements.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&1i32.to_be_bytes());
        for e in elements {
            match e {
                None => out.extend_from_slice(&(-1i32).to_be_bytes()),
                Some(b) => {
                    out.extend_from_slice(&i32::try_from(b.len()).unwrap().to_be_bytes());
                    out.extend_from_slice(b);
                }
            }
        }
        out
    }

    // covers: R-0186, R-0202
    #[test]
    fn a_list_reads_each_element_as_its_type() {
        let raw = array_bytes(
            &Type::INT4,
            &[
                Some(&1i32.to_be_bytes()),
                None,
                Some(&65_535i32.to_be_bytes()),
            ],
        );
        let v = <Vec<Option<u16>> as Decode>::decode(col::OWN, &Type::INT4_ARRAY, &raw).unwrap();
        assert_eq!(v, [Some(1), None, Some(65_535)]);
        // A NULL element in a list of a non-Option type is the driver's error.
        assert!(
            <Vec<u16> as Decode>::decode(col::OWN, &Type::INT4_ARRAY, &raw)
                .unwrap_err()
                .is::<WasNull>()
        );
        let past = array_bytes(&Type::INT4, &[Some(&65_536i32.to_be_bytes())]);
        assert!(is_out_of_range(
            &<Vec<u16> as Decode>::decode(col::OWN, &Type::INT4_ARRAY, &past).unwrap_err()
        ));
        // An empty array has no dimensions.
        let empty = [0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 23];
        assert!(
            <Vec<i32> as Decode>::decode(col::OWN, &Type::INT4_ARRAY, &empty)
                .unwrap()
                .is_empty()
        );
        // bytea is the bytes as they are.
        assert_eq!(
            <Vec<u8> as Decode>::decode(col::OWN, &Type::BYTEA, b"\x00\xff").unwrap(),
            [0, 255]
        );
        let small = array_bytes(&Type::INT2, &[Some(&300i16.to_be_bytes())]);
        assert!(is_out_of_range(
            &<Vec<u8> as Decode>::decode(col::INT2, &Type::INT2_ARRAY, &small).unwrap_err()
        ));
    }
}
