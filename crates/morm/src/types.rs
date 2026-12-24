//! `Timestamp`, `Uuid` and `Range<T>`, with their encodings (step 13).

use std::error::Error as StdError;
use std::ops::Bound;

use bytes::{BufMut, BytesMut};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

#[cfg(feature = "uuid")]
pub use uuid::Uuid;

type BoxError = Box<dyn StdError + Sync + Send>;

/// An instant, to the microsecond, as Postgres's `timestamptz` holds one.
///
/// Its `Default` is the epoch, 1970-01-01 00:00:00 UTC: what a `db_set`
/// field such as `created_at` holds until an insert reads Postgres's value
/// back, as an identity key holds 0.
///
/// Postgres stores microseconds, so a `Timestamp` round-trips exactly, where
/// a clock reading with nanoseconds, such as chrono's `Utc::now()`, compares
/// unequal to the value read back. [`Timestamp::now`] truncates to the
/// microsecond, so it doesn't (R-0207).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    // Microseconds since 1970-01-01 00:00:00 UTC.
    micros: i64,
}

impl Timestamp {
    /// The instant `micros` microseconds after 1970-01-01 00:00:00 UTC.
    pub const fn from_unix_micros(micros: i64) -> Self {
        Timestamp { micros }
    }

    /// Microseconds since 1970-01-01 00:00:00 UTC.
    pub const fn unix_micros(self) -> i64 {
        self.micros
    }

    /// The clock's time now, truncated to the microsecond, as Postgres
    /// stores it, so the value read back after a write equals it (R-0207).
    pub fn now() -> Self {
        let micros = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
            // A clock set before 1970: floor to the microsecond before it.
            Err(e) => {
                let d = e.duration();
                let whole = i64::try_from(d.as_micros()).unwrap_or(i64::MAX);
                let part = i64::from(d.subsec_nanos() % 1000 != 0);
                -whole - part
            }
        };
        Timestamp { micros }
    }

    /// Microseconds since 2000-01-01, Postgres's epoch, as a `timestamptz`
    /// or a `timestamp` holds the instant's UTC wall time.
    pub(crate) fn postgres_micros(self) -> Option<i64> {
        self.micros.checked_sub(POSTGRES_EPOCH_MICROS)
    }

    /// The instant Postgres's micros since 2000-01-01 name, or `None` for
    /// `infinity`, `-infinity` or a value past the range.
    pub(crate) fn from_postgres_micros(m: i64) -> Option<Timestamp> {
        if m == i64::MIN || m == i64::MAX {
            return None;
        }
        m.checked_add(POSTGRES_EPOCH_MICROS)
            .map(Timestamp::from_unix_micros)
    }
}

/// Microseconds from 1970-01-01 to 2000-01-01, Postgres's epoch.
pub(crate) const POSTGRES_EPOCH_MICROS: i64 = 946_684_800_000_000;

/// A `timestamptz` or `timestamp` column's 8 bytes.
pub(crate) fn micros_of(raw: &[u8]) -> Result<i64, BoxError> {
    let bytes: [u8; 8] = raw.try_into().map_err(|_| "a timestamp isn't 8 bytes")?;
    Ok(i64::from_be_bytes(bytes))
}

// A `timestamptz` column decodes into a Timestamp (R-0186), and a
// `timestamp` one as its UTC wall time (R-1302).
impl<'a> FromSql<'a> for Timestamp {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        Timestamp::from_postgres_micros(micros_of(raw)?)
            .ok_or_else(|| "the timestamp is past the range of morm::Timestamp".into())
    }

    tokio_postgres::types::accepts!(TIMESTAMPTZ, TIMESTAMP);
}

// A free Timestamp, or one bound through a `timestamp` column, goes as its
// UTC wall time; sessions run in UTC (R-1207).
impl ToSql for Timestamp {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        let m = self
            .postgres_micros()
            .ok_or("the instant is past Postgres's range")?;
        out.put_i64(m);
        Ok(IsNull::No)
    }

    tokio_postgres::types::accepts!(TIMESTAMPTZ, TIMESTAMP);
    to_sql_checked!();
}

/// Days from 0000-03-01 to `days` after 1970-01-01, as a year, month and
/// day of the proleptic Gregorian calendar (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    // Both are small.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// The latest year chrono writes, and the earliest's magnitude: a
/// `Timestamp` past them is refused as a `DateTime<Utc>` would be.
const MAX_YEAR: i64 = 262_143;

// Every model implements Serialize (R-0218), so a Timestamp field must. It's
// written as a `DateTime<Utc>` is, in RFC 3339 with `Z`, such as
// `2026-05-01T12:00:00.250Z`, so the two instant types read the same.
impl serde::Serialize for Timestamp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let secs = self.micros.div_euclid(1_000_000);
        let micros = self.micros.rem_euclid(1_000_000);
        let (year, month, day) = civil(secs.div_euclid(86_400));
        if year.abs() > MAX_YEAR {
            return Err(serde::ser::Error::custom(
                "the instant is past the years chrono can write",
            ));
        }
        let sod = secs.rem_euclid(86_400);
        let (h, mi, s) = (sod / 3600, sod / 60 % 60, sod % 60);
        let year = if (0..=9999).contains(&year) {
            format!("{year:04}")
        } else {
            format!("{year:+05}")
        };
        let frac = if micros == 0 {
            String::new()
        } else if micros % 1000 == 0 {
            format!(".{:03}", micros / 1000)
        } else {
            format!(".{micros:06}")
        };
        serializer.collect_str(&format_args!(
            "{year}-{month:02}-{day:02}T{h:02}:{mi:02}:{s:02}{frac}Z"
        ))
    }
}

/// Days from 1970-01-01 to the date, in the proleptic Gregorian calendar:
/// [`civil`] the other way (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Reads the RFC 3339 text `Serialize` writes, with any offset, as an
/// instant: `2026-05-01T12:00:00.25Z`, `2026-05-01T14:00:00+02:00`. A
/// fraction past the microsecond is refused, never rounded.
fn parse_rfc3339(s: &str) -> Result<Timestamp, &'static str> {
    const BAD: &str = "an RFC 3339 timestamp, such as 2026-05-01T12:00:00Z";
    // RFC 3339 is ASCII, and the slices below index bytes: a multi-byte
    // character would put one off a char boundary and panic (S7-2).
    if !s.is_ascii() {
        return Err(BAD);
    }
    fn num(s: &str) -> Result<i64, &'static str> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BAD);
        }
        s.parse().map_err(|_| BAD)
    }
    let b = s.as_bytes();
    // The year: four digits, or a sign and more.
    let (sign, rest) = match b.first() {
        Some(b'+') => (1, &s[1..]),
        Some(b'-') => (-1, &s[1..]),
        _ => (1, s),
    };
    let dash = rest.find('-').ok_or(BAD)?;
    if dash < 4 || (sign == 1 && dash > 4 && !s.starts_with('+')) {
        return Err(BAD);
    }
    let year = sign * num(&rest[..dash])?;
    let rest = &rest[dash..];
    let r = rest.as_bytes();
    if r.len() < 16 || r[0] != b'-' || r[3] != b'-' || r[9] != b':' || r[12] != b':' {
        return Err(BAD);
    }
    if !matches!(r[6], b'T' | b't' | b' ') {
        return Err(BAD);
    }
    let month = u32::try_from(num(&rest[1..3])?).map_err(|_| BAD)?;
    let day = u32::try_from(num(&rest[4..6])?).map_err(|_| BAD)?;
    let (h, mi, sec) = (num(&rest[7..9])?, num(&rest[10..12])?, num(&rest[13..15])?);
    let leap = year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0);
    let days_in = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(BAD),
    };
    if day == 0 || day > days_in || h > 23 || mi > 59 || sec > 59 {
        return Err(BAD);
    }
    let mut tail = &rest[15..];
    let mut micros = 0;
    if let Some(frac) = tail.strip_prefix('.') {
        let n = frac.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return Err(BAD);
        }
        let (digits, more) = frac.split_at(n);
        if digits.len() > 6 && digits[6..].bytes().any(|b| b != b'0') {
            return Err("a timestamp to the microsecond: Postgres keeps no finer one");
        }
        let six: String = digits
            .chars()
            .chain(std::iter::repeat('0'))
            .take(6)
            .collect();
        micros = num(&six)?;
        tail = more;
    }
    let offset = match tail {
        "Z" | "z" => 0,
        _ => {
            let t = tail.as_bytes();
            if t.len() != 6 || !matches!(t[0], b'+' | b'-') || t[3] != b':' {
                return Err(BAD);
            }
            let (oh, om) = (num(&tail[1..3])?, num(&tail[4..6])?);
            if oh > 23 || om > 59 {
                return Err(BAD);
            }
            let o = oh * 3600 + om * 60;
            if t[0] == b'-' { -o } else { o }
        }
    };
    if year.abs() > MAX_YEAR {
        return Err("the instant is past the years chrono can write");
    }
    let secs = days_from_civil(year, month, day) * 86_400 + h * 3600 + mi * 60 + sec - offset;
    Ok(Timestamp::from_unix_micros(secs * 1_000_000 + micros))
}

// A view with `input` or `patch`, or a model with `deserialize`, reads a
// Timestamp field back from the text `Serialize` writes (step 07).
impl<'de> serde::Deserialize<'de> for Timestamp {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Timestamp;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an RFC 3339 timestamp, such as 2026-05-01T12:00:00Z")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Timestamp, E> {
                parse_rfc3339(s).map_err(E::custom)
            }
        }
        deserializer.deserialize_str(V)
    }
}

/// A Postgres range of `T`, such as `int8range` or `tstzrange`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Range<T> {
    /// The empty range.
    Empty,
    /// The values between two bounds, each included, excluded or unbounded.
    Bounds {
        /// The lower bound.
        lower: Bound<T>,
        /// The upper bound.
        upper: Bound<T>,
    },
}

/// A type a [`Range`] holds: `i32` (`int4range`), `i64` (`int8range`),
/// `Decimal` and `morm::Numeric` (`numrange`), `NaiveDateTime` and
/// `PrimitiveDateTime` (`tsrange`), `DateTime<Utc>`, `OffsetDateTime` and
/// `Timestamp` (`tstzrange`) and `NaiveDate` and `Date` (`daterange`). Not
/// public API.
#[doc(hidden)]
pub trait RangeElem: Sized {
    /// The range type's cast.
    const RANGE: &'static str;
    /// The cast of an array of the range type.
    const RANGE_LIST: &'static str;
    /// The range type.
    const RANGE_TYPE: Type;
    /// An array of the range type.
    const RANGE_LIST_TYPE: Type;
    /// Writes one bound's value.
    fn put(&self, out: &mut BytesMut) -> Result<(), BoxError>;
    /// Reads one bound's value.
    fn take(raw: &[u8]) -> Result<Self, BoxError>;
}

const EMPTY: u8 = 0x01;
const LB_INC: u8 = 0x02;
const UB_INC: u8 = 0x04;
const LB_INF: u8 = 0x08;
const UB_INF: u8 = 0x10;

impl<T: RangeElem> Range<T> {
    /// Writes the range's binary form.
    pub(crate) fn put(&self, out: &mut BytesMut) -> Result<(), BoxError> {
        let (lower, upper) = match self {
            Range::Empty => {
                out.put_u8(EMPTY);
                return Ok(());
            }
            Range::Bounds { lower, upper } => (lower, upper),
        };
        let mut flags = 0;
        for (b, inc, inf) in [(lower, LB_INC, LB_INF), (upper, UB_INC, UB_INF)] {
            flags |= match b {
                Bound::Included(_) => inc,
                Bound::Excluded(_) => 0,
                Bound::Unbounded => inf,
            };
        }
        out.put_u8(flags);
        for b in [lower, upper] {
            if let Bound::Included(v) | Bound::Excluded(v) = b {
                let at = out.len();
                out.put_i32(0);
                v.put(out)?;
                let len =
                    i32::try_from(out.len() - at - 4).map_err(|_| "a range bound too long")?;
                out[at..at + 4].copy_from_slice(&len.to_be_bytes());
            }
        }
        Ok(())
    }

    /// Reads a range's binary form.
    pub(crate) fn take(raw: &[u8]) -> Result<Range<T>, BoxError> {
        let (&flags, mut rest) = raw.split_first().ok_or("an empty range value")?;
        if flags & EMPTY != 0 {
            return if rest.is_empty() {
                Ok(Range::Empty)
            } else {
                Err("bytes after an empty range".into())
            };
        }
        let mut bound = |inc: u8, inf: u8| -> Result<Bound<T>, BoxError> {
            if flags & inf != 0 {
                return Ok(Bound::Unbounded);
            }
            let len: [u8; 4] = rest
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .ok_or("a range cut short")?;
            let len = usize::try_from(i32::from_be_bytes(len)).map_err(|_| "a NULL range bound")?;
            let v = rest.get(4..4 + len).ok_or("a range bound cut short")?;
            rest = &rest[4 + len..];
            let v = T::take(v)?;
            Ok(if flags & inc != 0 {
                Bound::Included(v)
            } else {
                Bound::Excluded(v)
            })
        };
        let lower = bound(LB_INC, LB_INF)?;
        let upper = bound(UB_INC, UB_INF)?;
        if !rest.is_empty() {
            return Err("bytes after a range's bounds".into());
        }
        Ok(Range::Bounds { lower, upper })
    }
}

impl<'a, T: RangeElem> FromSql<'a> for Range<T> {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        Range::take(raw)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == T::RANGE_TYPE
    }
}

impl<T: RangeElem + std::fmt::Debug> ToSql for Range<T> {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        self.put(out)?;
        Ok(IsNull::No)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == T::RANGE_TYPE
    }

    to_sql_checked!();
}

// Every model implements Serialize (R-0218), so a Range field must:
// `"empty"`, or its two bounds, each `null` when unbounded, and whether each
// is included.
impl<T: serde::Serialize> serde::Serialize for Range<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let (lower, upper) = match self {
            Range::Empty => return serializer.serialize_str("empty"),
            Range::Bounds { lower, upper } => (lower, upper),
        };
        fn value<T>(b: &Bound<T>) -> Option<&T> {
            match b {
                Bound::Included(v) | Bound::Excluded(v) => Some(v),
                Bound::Unbounded => None,
            }
        }
        let mut s = serializer.serialize_struct("Range", 4)?;
        s.serialize_field("lower", &value(lower))?;
        s.serialize_field("upper", &value(upper))?;
        s.serialize_field("lower_inclusive", &matches!(lower, Bound::Included(_)))?;
        s.serialize_field("upper_inclusive", &matches!(upper, Bound::Included(_)))?;
        s.end()
    }
}

// A view with `input` or `patch`, or a model with `deserialize`, reads a
// Range field back from what `Serialize` writes (step 07): `"empty"`, or
// all four keys, each bound `null` when unbounded. An unknown or missing key
// is refused.
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Range<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, Visitor};
        const FIELDS: &[&str] = &["lower", "upper", "lower_inclusive", "upper_inclusive"];
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: serde::Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = Range<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(
                    "\"empty\", or a range's lower, upper, lower_inclusive and upper_inclusive",
                )
            }
            fn visit_str<E: Error>(self, s: &str) -> Result<Range<T>, E> {
                if s == "empty" {
                    Ok(Range::Empty)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(s), &self))
                }
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Range<T>, A::Error> {
                let (mut lower, mut upper) = (None::<Option<T>>, None::<Option<T>>);
                let (mut li, mut ui) = (None::<bool>, None::<bool>);
                while let Some(i) = map.next_key_seed(crate::values::FieldSeed(FIELDS))? {
                    let twice = match i {
                        0 => lower.replace(map.next_value()?).is_some(),
                        1 => upper.replace(map.next_value()?).is_some(),
                        2 => li.replace(map.next_value()?).is_some(),
                        _ => ui.replace(map.next_value()?).is_some(),
                    };
                    if twice {
                        return Err(A::Error::duplicate_field(FIELDS[i]));
                    }
                }
                fn bound<T>(v: Option<T>, inclusive: bool) -> Bound<T> {
                    match v {
                        None => Bound::Unbounded,
                        Some(v) if inclusive => Bound::Included(v),
                        Some(v) => Bound::Excluded(v),
                    }
                }
                let lower = lower.ok_or_else(|| A::Error::missing_field("lower"))?;
                let upper = upper.ok_or_else(|| A::Error::missing_field("upper"))?;
                let li = li.ok_or_else(|| A::Error::missing_field("lower_inclusive"))?;
                let ui = ui.ok_or_else(|| A::Error::missing_field("upper_inclusive"))?;
                Ok(Range::Bounds {
                    lower: bound(lower, li),
                    upper: bound(upper, ui),
                })
            }
        }
        deserializer.deserialize_any(V(std::marker::PhantomData))
    }
}

macro_rules! range_elem {
    ($ty:ty, $range:literal, $range_type:ident, $list_type:ident, $put:expr, $take:expr) => {
        impl RangeElem for $ty {
            const RANGE: &'static str = $range;
            const RANGE_LIST: &'static str = concat!($range, "[]");
            const RANGE_TYPE: Type = Type::$range_type;
            const RANGE_LIST_TYPE: Type = Type::$list_type;

            fn put(&self, out: &mut BytesMut) -> Result<(), BoxError> {
                #[allow(clippy::redundant_closure_call)]
                ($put)(self, out)
            }

            fn take(raw: &[u8]) -> Result<Self, BoxError> {
                #[allow(clippy::redundant_closure_call)]
                ($take)(raw)
            }
        }
    };
}

range_elem!(
    i32,
    "int4range",
    INT4_RANGE,
    INT4_RANGE_ARRAY,
    |v: &i32, out: &mut BytesMut| {
        out.put_i32(*v);
        Ok(())
    },
    |raw: &[u8]| Ok(i32::from_be_bytes(
        raw.try_into().map_err(|_| "an int4 isn't 4 bytes")?
    ))
);
range_elem!(
    i64,
    "int8range",
    INT8_RANGE,
    INT8_RANGE_ARRAY,
    |v: &i64, out: &mut BytesMut| {
        out.put_i64(*v);
        Ok(())
    },
    |raw: &[u8]| Ok(i64::from_be_bytes(
        raw.try_into().map_err(|_| "an int8 isn't 8 bytes")?
    ))
);
range_elem!(
    Timestamp,
    "tstzrange",
    TSTZ_RANGE,
    TSTZ_RANGE_ARRAY,
    |v: &Timestamp, out: &mut BytesMut| {
        out.put_i64(
            v.postgres_micros()
                .ok_or("the instant is past Postgres's range")?,
        );
        Ok(())
    },
    |raw: &[u8]| Timestamp::from_postgres_micros(micros_of(raw)?)
        .ok_or_else(crate::decode::out_of_range)
);
range_elem!(
    crate::numeric::Numeric,
    "numrange",
    NUM_RANGE,
    NUM_RANGE_ARRAY,
    |v: &crate::numeric::Numeric, out: &mut BytesMut| {
        v.encode(out);
        Ok(())
    },
    crate::numeric::Numeric::decode
);
#[cfg(feature = "decimal")]
range_elem!(
    rust_decimal::Decimal,
    "numrange",
    NUM_RANGE,
    NUM_RANGE_ARRAY,
    |v: &rust_decimal::Decimal, out: &mut BytesMut| {
        crate::numeric::encode_decimal(v, out);
        Ok(())
    },
    crate::numeric::decode_decimal
);
#[cfg(feature = "chrono")]
range_elem!(
    chrono::DateTime<chrono::Utc>,
    "tstzrange",
    TSTZ_RANGE,
    TSTZ_RANGE_ARRAY,
    |v: &chrono::DateTime<chrono::Utc>, out: &mut BytesMut| {
        out.put_i64(crate::chrono_types::micros_utc(v)?);
        Ok(())
    },
    |raw: &[u8]| crate::chrono_types::utc_of(micros_of(raw)?)
);
#[cfg(feature = "chrono")]
range_elem!(
    chrono::NaiveDateTime,
    "tsrange",
    TS_RANGE,
    TS_RANGE_ARRAY,
    |v: &chrono::NaiveDateTime, out: &mut BytesMut| {
        out.put_i64(crate::chrono_types::micros_utc(&v.and_utc())?);
        Ok(())
    },
    |raw: &[u8]| crate::chrono_types::utc_of(micros_of(raw)?).map(|t| t.naive_utc())
);
#[cfg(feature = "chrono")]
range_elem!(
    chrono::NaiveDate,
    "daterange",
    DATE_RANGE,
    DATE_RANGE_ARRAY,
    |v: &chrono::NaiveDate, out: &mut BytesMut| {
        out.put_i32(crate::chrono_types::days_of(v)?);
        Ok(())
    },
    |raw: &[u8]| crate::chrono_types::date_of(i32::from_be_bytes(
        raw.try_into().map_err(|_| "a date isn't 4 bytes")?
    ))
);

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0181
    #[test]
    fn a_timestamp_defaults_to_the_epoch() {
        assert_eq!(Timestamp::default(), Timestamp::from_unix_micros(0));
        assert_eq!(Timestamp::default().unix_micros(), 0);
    }

    // covers: R-0186
    #[test]
    fn a_timestamptz_decodes_from_postgres_epoch() {
        let at = |micros: i64| Timestamp::from_sql(&Type::TIMESTAMPTZ, &micros.to_be_bytes());
        assert_eq!(
            at(0).unwrap(),
            Timestamp::from_unix_micros(POSTGRES_EPOCH_MICROS)
        );
        assert_eq!(at(-POSTGRES_EPOCH_MICROS).unwrap(), Timestamp::default());
        assert!(at(i64::MAX).is_err(), "infinity");
        assert!(at(i64::MIN).is_err(), "-infinity");
        assert!(Timestamp::from_sql(&Type::TIMESTAMPTZ, &[0; 4]).is_err());
        assert!(<Timestamp as FromSql>::accepts(&Type::TIMESTAMPTZ));
        assert!(<Timestamp as FromSql>::accepts(&Type::TIMESTAMP));
        assert!(!<Timestamp as FromSql>::accepts(&Type::DATE));
    }

    // covers: R-0186
    #[test]
    fn a_timestamp_serializes_as_a_datetime_does() {
        let at = Timestamp::from_unix_micros(1_777_636_800_250_000);
        assert_eq!(
            serde_json::to_string(&at).unwrap(),
            "\"2026-05-01T12:00:00.250Z\""
        );
        assert!(serde_json::to_string(&Timestamp::from_unix_micros(i64::MAX)).is_err());
        #[cfg(feature = "chrono")]
        for micros in [
            0,
            1,
            -1,
            1_777_636_800_250_000,
            1_777_636_800_250_001,
            -62_135_596_800_000_000,
            -62_135_596_800_000_001,
            253_402_300_800_000_000,
            -100_000_000_000_000_000,
            8_000_000_000_000_000_000,
            951_782_400_000_000,
        ] {
            let same = chrono::DateTime::from_timestamp_micros(micros).unwrap();
            assert_eq!(
                serde_json::to_string(&Timestamp::from_unix_micros(micros)).unwrap(),
                serde_json::to_string(&same).unwrap(),
                "{micros}"
            );
        }
    }

    // covers: R-0207
    #[test]
    fn now_is_whole_microseconds_and_writes_exactly() {
        let a = Timestamp::now();
        let mut out = BytesMut::new();
        a.to_sql_checked(&Type::TIMESTAMPTZ, &mut out).unwrap();
        let back = Timestamp::from_sql(&Type::TIMESTAMPTZ, &out).unwrap();
        assert_eq!(back, a);
        assert!(Timestamp::now() >= a);
        assert!(a.unix_micros() > 1_700_000_000_000_000);
    }

    // covers: R-1213
    #[test]
    fn a_range_round_trips_through_its_binary_form() {
        for r in [
            Range::Empty,
            Range::Bounds {
                lower: Bound::Included(1),
                upper: Bound::Excluded(5),
            },
            Range::Bounds {
                lower: Bound::Unbounded,
                upper: Bound::Included(-3),
            },
            Range::Bounds {
                lower: Bound::Excluded(i64::MIN),
                upper: Bound::Unbounded,
            },
        ] {
            let mut out = BytesMut::new();
            r.put(&mut out).unwrap();
            assert_eq!(Range::<i64>::take(&out).unwrap(), r);
        }
        assert!(Range::<i32>::take(&[]).is_err());
        assert!(Range::<i32>::take(&[LB_INC | UB_INF, 0, 0, 0, 4, 0]).is_err());
        assert_eq!(
            serde_json::to_string(&Range::Bounds {
                lower: Bound::Included(1),
                upper: Bound::Unbounded
            })
            .unwrap(),
            r#"{"lower":1,"upper":null,"lower_inclusive":true,"upper_inclusive":false}"#
        );
        assert_eq!(
            serde_json::to_string(&Range::<i32>::Empty).unwrap(),
            "\"empty\""
        );
    }
}
