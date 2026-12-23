//! Postgres's `numeric`, exactly: [`Numeric`], which holds every value, and
//! the binary codec for it, for `Decimal` and for integers bound as `numeric`.
//!
//! `numeric`'s binary form is a header of four 16-bit words (the number of
//! digits, the weight of the first, the sign, and the display scale) and then
//! the digits in base 10000, most significant first. A value is `Σ digit ×
//! 10000^(weight − i)`. Postgres sends it with no leading or trailing zero
//! digits, and `NaN` and the infinities as signs of their own.
//!
//! Nothing here rounds (R-0423, R-0424): a value `Decimal` can't hold exactly
//! is an error, which `#[model]`'s readers return as
//! [`Error::Decimal`](crate::Error::Decimal) naming the column.

use std::cmp::Ordering;
use std::error::Error as StdError;
use std::fmt;
use std::str::FromStr;

use bytes::{BufMut, BytesMut};

pub(crate) type BoxError = Box<dyn StdError + Sync + Send>;

/// A positive sign.
const POS: u16 = 0x0000;
/// A negative sign.
const NEG: u16 = 0x4000;
/// `NaN`.
const NAN: u16 = 0xC000;
/// `Infinity`.
const PINF: u16 = 0xD000;
/// `-Infinity`.
const NINF: u16 = 0xF000;

/// The most digits before the point a `numeric` holds, as Postgres's own
/// limit is (S13-9).
pub(crate) const MAX_WHOLE: usize = 131_072;
/// The most digits after the point a `numeric` holds, Postgres's
/// `NUMERIC_DSCALE_MAX`. With [`MAX_WHOLE`], at most 32,768 + 4,096 digits
/// in base 10000, which the binary form's `u16` count holds.
pub(crate) const MAX_SCALE: usize = 16_383;

/// A `numeric` value `Decimal` can't hold exactly: past its 28 significant
/// digits, `NaN` or an infinity (R-0423), which `read_error` turns into
/// [`Error::Decimal`](crate::Error::Decimal) naming the column.
#[derive(Debug)]
pub struct DecimalError;

impl fmt::Display for DecimalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the numeric value can't be held exactly by Decimal")
    }
}

impl StdError for DecimalError {}

#[cfg(feature = "decimal")]
pub(crate) fn decimal_error() -> BoxError {
    // Zero-sized: boxing it allocates nothing.
    Box::new(DecimalError)
}

/// A `numeric`'s header and digits, checked against its length.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Raw<'a> {
    pub weight: i16,
    pub sign: u16,
    pub dscale: u16,
    digits: &'a [u8],
}

impl Raw<'_> {
    pub(crate) fn parse(raw: &[u8]) -> Result<Raw<'_>, BoxError> {
        let header: [u8; 8] = raw
            .get(..8)
            .and_then(|h| h.try_into().ok())
            .ok_or("a numeric shorter than its header")?;
        let ndigits = usize::from(u16::from_be_bytes([header[0], header[1]]));
        let weight = i16::from_be_bytes([header[2], header[3]]);
        let sign = u16::from_be_bytes([header[4], header[5]]);
        let dscale = u16::from_be_bytes([header[6], header[7]]);
        let digits = &raw[8..];
        if digits.len() != ndigits * 2 {
            return Err("a numeric whose length doesn't match its digits".into());
        }
        if !matches!(sign, POS | NEG | NAN | PINF | NINF) {
            return Err("a numeric with an unknown sign".into());
        }
        let raw = Raw {
            weight,
            sign,
            dscale,
            digits,
        };
        if raw.digits().any(|d| d >= 10_000) {
            return Err("a numeric digit past 9999".into());
        }
        Ok(raw)
    }

    pub(crate) fn len(&self) -> usize {
        self.digits.len() / 2
    }

    pub(crate) fn digits(&self) -> impl Iterator<Item = u16> + '_ {
        self.digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|d| u16::from_be_bytes([d[0], d[1]]))
    }
}

/// Writes a `numeric` with these parts.
fn write(out: &mut BytesMut, weight: i16, sign: u16, dscale: u16, digits: &[u16]) {
    out.reserve(8 + digits.len() * 2);
    // At most 36,864 digits (MAX_WHOLE and MAX_SCALE), or as many as were
    // read from a `u16` count.
    #[allow(clippy::cast_possible_truncation)]
    out.put_u16(digits.len() as u16);
    out.put_i16(weight);
    out.put_u16(sign);
    out.put_u16(dscale);
    for d in digits {
        out.put_u16(*d);
    }
}

/// `magnitude` in base 10000, most significant first, into `buf`; the
/// number of digits.
fn base10000(mut magnitude: u128, buf: &mut [u16; 10]) -> usize {
    let mut n = 0;
    let mut rev = [0u16; 10];
    while magnitude > 0 {
        // Below 10000.
        #[allow(clippy::cast_possible_truncation)]
        let d = (magnitude % 10_000) as u16;
        rev[n] = d;
        n += 1;
        magnitude /= 10_000;
    }
    for i in 0..n {
        buf[i] = rev[n - 1 - i];
    }
    n
}

/// Writes the integer `-magnitude` or `magnitude` as a `numeric`, with no
/// heap use: how an integer bound through a `numeric` column is sent.
pub(crate) fn encode_int(negative: bool, magnitude: u128, out: &mut BytesMut) {
    let mut buf = [0u16; 10];
    let n = base10000(magnitude, &mut buf);
    let mut digits = &buf[..n];
    // The weight is the first digit's place; trailing zero digits are left
    // out, as Postgres leaves them out.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let weight = n.saturating_sub(1) as i16;
    while let [rest @ .., 0] = digits {
        digits = rest;
    }
    let sign = if negative && magnitude != 0 { NEG } else { POS };
    write(out, weight, sign, 0, digits);
}

/// The largest mantissa a `Decimal` holds: 2^96 − 1.
#[cfg(feature = "decimal")]
const DECIMAL_MAX: u128 = (1 << 96) - 1;

/// Reads a `numeric` as a `Decimal`, exactly, with no heap use, keeping its
/// display scale where `Decimal` can: a value past 28 significant digits, or
/// `NaN` or an infinity, is a [`DecimalError`] (R-0423).
#[cfg(feature = "decimal")]
pub(crate) fn decode_decimal(raw: &[u8]) -> Result<rust_decimal::Decimal, BoxError> {
    let r = Raw::parse(raw)?;
    let negative = match r.sign {
        POS => false,
        NEG => true,
        _ => return Err(decimal_error()),
    };
    let mut m: u128 = 0;
    for d in r.digits() {
        m = m
            .checked_mul(10_000)
            .and_then(|m| m.checked_add(u128::from(d)))
            .ok_or_else(decimal_error)?;
    }
    // m's last digit is `weight - (len - 1)` places of 10000 before the point.
    let len = i32::try_from(r.len()).map_err(|_| decimal_error())?;
    let mut scale = if len == 0 {
        0
    } else {
        4 * (len - 1 - i32::from(r.weight))
    };
    if scale < 0 {
        let up = 10u128
            .checked_pow(scale.unsigned_abs())
            .ok_or_else(decimal_error)?;
        m = m.checked_mul(up).ok_or_else(decimal_error)?;
        scale = 0;
    }
    // Digits past the display scale are zeros, which Postgres pads the last
    // digit with.
    let target = i32::from(r.dscale);
    while scale > target && m.is_multiple_of(10) {
        m /= 10;
        scale -= 1;
    }
    // Keep the display scale, as `1.50` in `numeric(6,2)`, where it fits.
    while scale < target.min(28) {
        match m.checked_mul(10) {
            Some(up) if up <= DECIMAL_MAX => {
                m = up;
                scale += 1;
            }
            _ => break,
        }
    }
    // Then the exact value in the fewest digits, if it must shrink.
    while (scale > 28 || m > DECIMAL_MAX) && scale > 0 && m.is_multiple_of(10) {
        m /= 10;
        scale -= 1;
    }
    if scale > 28 || m > DECIMAL_MAX {
        return Err(decimal_error());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let d = rust_decimal::Decimal::from_parts(
        m as u32,
        (m >> 32) as u32,
        (m >> 64) as u32,
        negative && m != 0,
        scale as u32,
    );
    Ok(d)
}

/// Writes a `Decimal` as a `numeric`, exactly, with its scale as the display
/// scale, and no heap use.
#[cfg(feature = "decimal")]
pub(crate) fn encode_decimal(d: &rust_decimal::Decimal, out: &mut BytesMut) {
    let mut m = d.mantissa().unsigned_abs();
    let scale = d.scale();
    // Pad the scale to whole digits of 10000.
    let pad = (4 - scale % 4) % 4;
    m *= 10u128.pow(pad);
    let frac = (scale + pad) / 4;
    let mut buf = [0u16; 10];
    let n = base10000(m, &mut buf);
    let mut digits = &buf[..n];
    // At most 10 digits and 8 after the point.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let weight = n as i16 - 1 - frac as i16;
    while let [rest @ .., 0] = digits {
        digits = rest;
    }
    let (weight, sign) = if digits.is_empty() {
        (0, POS)
    } else if d.is_sign_negative() {
        (weight, NEG)
    } else {
        (weight, POS)
    };
    #[allow(clippy::cast_possible_truncation)]
    write(out, weight, sign, scale as u16, digits);
}

/// Every `numeric` value, `NaN` and the infinities included, exactly: for a
/// `numeric` column whose values may be larger than [`Decimal`]'s 28 digits,
/// or of unknown range (R-0421).
///
/// It has no arithmetic of its own: read it, write it, compare it, print it,
/// parse it, and convert it to and from `Decimal` and Rust's integers. Two
/// values are equal when Postgres says so, whatever their display scale
/// (`1.5` and `1.50`), and `NaN` equals `NaN`, as in Postgres; `NaN` isn't
/// ordered against a number.
///
/// [`Decimal`]: https://docs.rs/rust_decimal
#[derive(Clone)]
pub struct Numeric {
    sign: u16,
    weight: i16,
    dscale: u16,
    // In base 10000, most significant first, with no leading or trailing
    // zero digit; empty for zero, NaN and the infinities.
    digits: Vec<u16>,
}

/// What [`Numeric::from_str`](FromStr::from_str) refuses: text that isn't a
/// number Postgres's `numeric` holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseNumericError;

impl fmt::Display for ParseNumericError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a numeric value")
    }
}

impl StdError for ParseNumericError {}

impl Numeric {
    /// Zero.
    pub const ZERO: Numeric = Numeric {
        sign: POS,
        weight: 0,
        dscale: 0,
        digits: Vec::new(),
    };

    /// `NaN`.
    pub fn nan() -> Numeric {
        Numeric {
            sign: NAN,
            ..Numeric::ZERO
        }
    }

    /// `Infinity`, or `-Infinity` when `negative`.
    pub fn infinity(negative: bool) -> Numeric {
        Numeric {
            sign: if negative { NINF } else { PINF },
            ..Numeric::ZERO
        }
    }

    /// Whether it's `NaN`.
    pub fn is_nan(&self) -> bool {
        self.sign == NAN
    }

    /// Whether it's `Infinity` or `-Infinity`.
    pub fn is_infinite(&self) -> bool {
        matches!(self.sign, PINF | NINF)
    }

    /// The number of digits after the point it's written with, as Postgres
    /// keeps it (`1.50` has 2).
    pub fn scale(&self) -> u16 {
        self.dscale
    }

    /// The fewest digits after the point that write it exactly (`1.50` has
    /// 1), or `None` for `NaN` and the infinities.
    pub fn exact_scale(&self) -> Option<u32> {
        if self.sign != POS && self.sign != NEG {
            return None;
        }
        let Some(last) = self.digits.last() else {
            return Some(0);
        };
        let n = i32::try_from(self.digits.len()).ok()?;
        let groups_after = n - 1 - i32::from(self.weight);
        if groups_after <= 0 {
            return Some(0);
        }
        let mut zeros = 0;
        let mut d = *last;
        while d % 10 == 0 && zeros < 4 {
            d /= 10;
            zeros += 1;
        }
        u32::try_from(groups_after * 4 - zeros).ok()
    }

    /// Reads a `numeric`'s binary form.
    pub(crate) fn decode(raw: &[u8]) -> Result<Numeric, BoxError> {
        let r = Raw::parse(raw)?;
        let mut digits: Vec<u16> = r.digits().collect();
        Ok(Numeric::normal(r.sign, r.weight, r.dscale, &mut digits))
    }

    /// The value with no leading or trailing zero digit.
    fn normal(sign: u16, mut weight: i16, dscale: u16, digits: &mut Vec<u16>) -> Numeric {
        let lead = digits.iter().take_while(|d| **d == 0).count();
        digits.drain(..lead);
        // At most 36,864, or a count read from a `u16`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        {
            weight = weight.saturating_sub(lead as i16);
        }
        while digits.last() == Some(&0) {
            digits.pop();
        }
        let sign = match sign {
            NEG | POS if digits.is_empty() => POS,
            s => s,
        };
        if digits.is_empty() {
            weight = 0;
        }
        Numeric {
            sign,
            weight,
            dscale,
            digits: std::mem::take(digits),
        }
    }

    /// Writes its binary form.
    pub(crate) fn encode(&self, out: &mut BytesMut) {
        write(out, self.weight, self.sign, self.dscale, &self.digits);
    }

    /// The integer `-magnitude` or `magnitude`.
    fn int(negative: bool, magnitude: u128) -> Numeric {
        let mut buf = [0u16; 10];
        let n = base10000(magnitude, &mut buf);
        let mut digits = buf[..n].to_vec();
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let weight = n.saturating_sub(1) as i16;
        Numeric::normal(if negative { NEG } else { POS }, weight, 0, &mut digits)
    }

    /// The value's magnitude against `other`'s, both finite.
    fn cmp_magnitude(&self, other: &Numeric) -> Ordering {
        match (self.digits.is_empty(), other.digits.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        self.weight
            .cmp(&other.weight)
            .then_with(|| self.digits.cmp(&other.digits))
    }

    /// Where it sorts: `-Infinity`, the negatives, zero and the positives,
    /// `Infinity`; `None` for `NaN`.
    fn class(&self) -> Option<i8> {
        match self.sign {
            NINF => Some(-2),
            NEG => Some(-1),
            POS if self.digits.is_empty() => Some(0),
            POS => Some(1),
            PINF => Some(2),
            _ => None,
        }
    }
}

impl Default for Numeric {
    fn default() -> Self {
        Numeric::ZERO
    }
}

impl PartialEq for Numeric {
    fn eq(&self, other: &Numeric) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Numeric {
    fn partial_cmp(&self, other: &Numeric) -> Option<Ordering> {
        match (self.class(), other.class()) {
            (None, None) => Some(Ordering::Equal),
            (None, _) | (_, None) => None,
            (Some(a), Some(b)) if a != b => Some(a.cmp(&b)),
            (Some(1), _) => Some(self.cmp_magnitude(other)),
            (Some(-1), _) => Some(other.cmp_magnitude(self)),
            _ => Some(Ordering::Equal),
        }
    }
}

impl fmt::Display for Numeric {
    /// As Postgres writes it: `-12.50`, `NaN`, `Infinity`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.sign {
            NAN => return f.write_str("NaN"),
            PINF => return f.write_str("Infinity"),
            NINF => return f.write_str("-Infinity"),
            NEG => f.write_str("-")?,
            _ => {}
        }
        let digit = |i: i32| -> u16 {
            usize::try_from(i)
                .ok()
                .and_then(|i| self.digits.get(i).copied())
                .unwrap_or(0)
        };
        let weight = i32::from(self.weight);
        if weight < 0 || self.digits.is_empty() {
            f.write_str("0")?;
        } else {
            write!(f, "{}", digit(0))?;
            for i in 1..=weight {
                write!(f, "{:04}", digit(i))?;
            }
        }
        if self.dscale > 0 {
            f.write_str(".")?;
            let mut left = u32::from(self.dscale);
            let mut i = weight + 1;
            while left > 0 {
                let group = format!("{:04}", digit(i));
                let take = left.min(4);
                f.write_str(&group[..take as usize])?;
                left -= take;
                i += 1;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for Numeric {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Numeric({self})")
    }
}

impl FromStr for Numeric {
    type Err = ParseNumericError;

    /// Reads a number as Postgres writes one, `-12.50`, or `NaN`,
    /// `Infinity` or `-Infinity` in any case, with spacing around it. An
    /// exponent isn't read.
    fn from_str(s: &str) -> Result<Numeric, ParseNumericError> {
        let s = s.trim();
        let (negative, body) = match s.as_bytes().first() {
            Some(b'-') => (true, &s[1..]),
            Some(b'+') => (false, &s[1..]),
            _ => (false, s),
        };
        if body.eq_ignore_ascii_case("nan") && s.len() == 3 {
            return Ok(Numeric::nan());
        }
        if body.eq_ignore_ascii_case("infinity") || body.eq_ignore_ascii_case("inf") {
            return Ok(Numeric::infinity(negative));
        }
        let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
        if (whole.is_empty() && frac.is_empty())
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || !frac.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(ParseNumericError);
        }
        let whole = whole.trim_start_matches('0');
        // As much as Postgres's `numeric` holds, and no more (S13-9).
        if whole.len() > MAX_WHOLE || frac.len() > MAX_SCALE {
            return Err(ParseNumericError);
        }
        let dscale = u16::try_from(frac.len()).map_err(|_| ParseNumericError)?;
        // Pad the whole part on the left and the fraction on the right to
        // whole digits of 10000.
        let lpad = (4 - whole.len() % 4) % 4;
        let rpad = (4 - frac.len() % 4) % 4;
        let text: Vec<u8> = std::iter::repeat_n(b'0', lpad)
            .chain(whole.bytes())
            .chain(frac.bytes())
            .chain(std::iter::repeat_n(b'0', rpad))
            .collect();
        let mut digits: Vec<u16> = text
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| c.iter().fold(0u16, |n, b| n * 10 + u16::from(b - b'0')))
            .collect();
        // At most 32,768 digits of 10000 before the point: a weight of 32,767.
        let weight = i16::try_from(
            i32::try_from((lpad + whole.len()) / 4).map_err(|_| ParseNumericError)? - 1,
        )
        .map_err(|_| ParseNumericError)?;
        Ok(Numeric::normal(
            if negative { NEG } else { POS },
            weight,
            dscale,
            &mut digits,
        ))
    }
}

impl serde::Serialize for Numeric {
    /// As a string, exactly, as `Decimal` is written: `"-12.50"`, `"NaN"`.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

// A view with `input` or `patch`, or a model with `deserialize`, reads a
// Numeric field back (step 07): from a string, exactly, as `Serialize`
// writes it, or from a JSON integer. A JSON float is refused, since it may
// already have been rounded.
impl<'de> serde::Deserialize<'de> for Numeric {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Numeric;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number as a string, such as \"-12.50\", or an integer")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Numeric, E> {
                s.parse().map_err(E::custom)
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Numeric, E> {
                Ok(Numeric::from(v))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Numeric, E> {
                Ok(Numeric::from(v))
            }
        }
        deserializer.deserialize_any(V)
    }
}

macro_rules! numeric_from_int {
    ($($ty:ty),*) => {$(
        impl From<$ty> for Numeric {
            fn from(v: $ty) -> Numeric {
                #[allow(unused_comparisons)]
                Numeric::int(v < 0, (v as i128).unsigned_abs())
            }
        }
    )*};
}

numeric_from_int!(i8, i16, i32, i64, u8, u16, u32, u64);

impl From<i128> for Numeric {
    fn from(v: i128) -> Numeric {
        Numeric::int(v < 0, v.unsigned_abs())
    }
}

impl From<u128> for Numeric {
    fn from(v: u128) -> Numeric {
        Numeric::int(false, v)
    }
}

#[cfg(feature = "decimal")]
impl From<rust_decimal::Decimal> for Numeric {
    /// Exactly, with the `Decimal`'s scale.
    fn from(d: rust_decimal::Decimal) -> Numeric {
        let mut out = BytesMut::new();
        encode_decimal(&d, &mut out);
        Numeric::decode(&out).unwrap_or_default()
    }
}

#[cfg(feature = "decimal")]
impl TryFrom<&Numeric> for rust_decimal::Decimal {
    type Error = DecimalError;

    /// Exactly, or an error for a value past `Decimal`'s 28 digits, `NaN` or
    /// an infinity.
    fn try_from(n: &Numeric) -> Result<rust_decimal::Decimal, DecimalError> {
        let mut out = BytesMut::new();
        n.encode(&mut out);
        decode_decimal(&out).map_err(|_| DecimalError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> Numeric {
        s.parse().unwrap()
    }

    // covers: R-0421, R-1299
    #[test]
    fn a_numeric_parses_every_value_postgres_holds_and_no_more() {
        // S13-9: 131,072 digits before the point and 16,383 after, Postgres's
        // own limits, read and written back whole, through text and binary.
        let nines = |k: usize| "9".repeat(k);
        for s in [
            nines(MAX_WHOLE),
            format!("-{}.{}", nines(MAX_WHOLE), nines(MAX_SCALE)),
            format!("{}.{}", nines(120_000), nines(MAX_SCALE)),
            format!("0.{}1", "0".repeat(MAX_SCALE - 1)),
            format!("1{}", "0".repeat(MAX_WHOLE - 1)),
        ] {
            let v = n(&s);
            assert_eq!(v.to_string(), s);
            let mut out = BytesMut::new();
            v.encode(&mut out);
            assert_eq!(Numeric::decode(&out).unwrap(), v);
            assert_eq!(Numeric::decode(&out).unwrap().to_string(), s);
        }
        // Leading zeros before the point aren't digits Postgres keeps.
        assert!(
            format!("000{}", nines(MAX_WHOLE))
                .parse::<Numeric>()
                .is_ok()
        );
        for s in [nines(MAX_WHOLE + 1), format!("1.{}", nines(MAX_SCALE + 1))] {
            assert!(s.parse::<Numeric>().is_err());
        }
        // A literal default at the limit fills Default with no panic: the
        // compile-time check's Digits are what FromStr takes.
        use crate::model_support::DefaultLiteral;
        let d = <Numeric as DefaultLiteral>::DECIMAL;
        assert_eq!((d.whole, d.scale), (MAX_WHOLE as u32, MAX_SCALE as u32));
        let text: &'static str =
            Box::leak(format!("{}.{}", nines(MAX_WHOLE), nines(MAX_SCALE)).into_boxed_str());
        assert_eq!(<Numeric as DefaultLiteral>::decimal(text).to_string(), text);
    }

    // covers: R-0421
    #[test]
    fn a_numeric_reads_and_writes_every_value() {
        for s in [
            "0",
            "1",
            "-1",
            "12.50",
            "0.0001",
            "-0.000012",
            "10000",
            "123456789012345678901234567890.123456789",
            "NaN",
            "Infinity",
            "-Infinity",
            "0.10",
        ] {
            let v = n(s);
            assert_eq!(v.to_string(), s, "{s}");
            let mut out = BytesMut::new();
            v.encode(&mut out);
            let back = Numeric::decode(&out).unwrap();
            assert_eq!(back.to_string(), s, "{s}");
            if s != "NaN" {
                assert_eq!(back, v);
            }
        }
        // A value with more digits than any fixed type holds.
        let big = format!("{}.{}", "9".repeat(1000), "1".repeat(500));
        assert_eq!(n(&big).to_string(), big);
        assert_eq!(n("1.5"), n("1.50"));
        assert!(n("1.5") < n("1.51"));
        assert!(n("-2") < n("-1.5"));
        assert!(n("-Infinity") < n("-99999"));
        assert!(n("Infinity") > n("99999"));
        assert_eq!(n("NaN"), Numeric::nan());
        assert_eq!(n("NaN").partial_cmp(&n("1")), None);
        assert_eq!(n("-0"), Numeric::ZERO);
        assert_eq!(n("007.5").to_string(), "7.5");
        assert!("1e5".parse::<Numeric>().is_err());
        assert!("".parse::<Numeric>().is_err());
        assert!(".".parse::<Numeric>().is_err());
        assert_eq!(Numeric::from(u128::MAX).to_string(), u128::MAX.to_string());
        assert_eq!(Numeric::from(i128::MIN).to_string(), i128::MIN.to_string());
        assert_eq!(n("1.50").exact_scale(), Some(1));
        assert_eq!(n("1.5000").exact_scale(), Some(1));
        assert_eq!(n("100").exact_scale(), Some(0));
        assert_eq!(n("0.00012").exact_scale(), Some(5));
        assert_eq!(n("NaN").exact_scale(), None);
        assert_eq!(serde_json::to_string(&n("-12.50")).unwrap(), "\"-12.50\"");
    }

    // covers: R-0423, R-0420
    #[cfg(feature = "decimal")]
    #[test]
    fn a_decimal_reads_exactly_or_not_at_all() {
        use rust_decimal::Decimal;
        let wire = |s: &str| {
            let mut out = BytesMut::new();
            n(s).encode(&mut out);
            out
        };
        let read = |s: &str| decode_decimal(&wire(s));
        for s in [
            "0",
            "1.50",
            "-1.50",
            "0.0000000000000000000000000001",
            "79228162514264337593543950335",
            "-79228162514264337593543950335",
            "7922816251426433759354395033.5",
            "123456789.123456789",
            "1000000000000000000000000000",
        ] {
            let d = read(s).unwrap();
            assert_eq!(d.to_string(), s, "{s}");
            // And back, the same bytes.
            let mut out = BytesMut::new();
            encode_decimal(&d, &mut out);
            assert_eq!(&out[..], &wire(s)[..], "{s}");
        }
        // Past 28 significant digits, NaN and the infinities: an error,
        // never a rounded value.
        for s in [
            "79228162514264337593543950336",
            "123456789012345678901234567890",
            "1.23456789012345678901234567891",
            "0.00000000000000000000000000001",
            "NaN",
            "Infinity",
            "-Infinity",
        ] {
            assert!(read(s).unwrap_err().is::<DecimalError>(), "{s}");
        }
        // A display scale past 28 with nothing past the 28th place.
        let d = read(&format!("1.{}", "0".repeat(40))).unwrap();
        assert_eq!(d, Decimal::ONE);
        let from: Numeric = Decimal::new(-1250, 2).into();
        assert_eq!(from.to_string(), "-12.50");
        assert_eq!(Decimal::try_from(&from).unwrap(), Decimal::new(-1250, 2));
        assert!(Decimal::try_from(&Numeric::nan()).is_err());
        // Integers.
        let mut out = BytesMut::new();
        encode_int(true, 120_000, &mut out);
        assert_eq!(Numeric::decode(&out).unwrap().to_string(), "-120000");
        let mut out = BytesMut::new();
        encode_int(false, u128::MAX, &mut out);
        assert_eq!(
            Numeric::decode(&out).unwrap().to_string(),
            u128::MAX.to_string()
        );
        let mut out = BytesMut::new();
        encode_int(true, 0, &mut out);
        assert_eq!(Numeric::decode(&out).unwrap().to_string(), "0");
    }
}
