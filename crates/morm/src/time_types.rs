//! The `time` crate's types for timestamps (the `time` feature, R-0049), as
//! chrono's are with the `chrono` feature: `OffsetDateTime` is an instant on
//! `timestamptz`, carrying `timestamp` as its UTC wall time;
//! `PrimitiveDateTime` a naive time on `timestamp`, carrying `timestamptz`
//! read as UTC; `Date` on `date` and `Time` on `time`. Each is a field type,
//! a free value, a key and a `.set` value, read and written by morm itself,
//! microseconds as Postgres stores them.

use bytes::{BufMut, BytesMut};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};
use tokio_postgres::types::{IsNull, Type};

use crate::decode::{Decode, Decodes, Elem, out_of_range};
use crate::encode::{EncodeResult, Put, fits, put_micros, refused};
use crate::model::PkValue;
use crate::numeric::BoxError;
use crate::param::{Fits, SqlType};
use crate::types::{POSTGRES_EPOCH_MICROS, micros_of};

/// 2000-01-01's Julian day.
const POSTGRES_EPOCH_JULIAN: i32 = 2_451_545;

/// Microseconds since 2000-01-01 of `t`, its nanoseconds past the
/// microsecond dropped.
pub(crate) fn micros(t: OffsetDateTime) -> Result<i64, BoxError> {
    let m = t.unix_timestamp_nanos().div_euclid(1000);
    i64::try_from(m)
        .ok()
        .and_then(|m| m.checked_sub(POSTGRES_EPOCH_MICROS))
        .ok_or_else(|| "the instant is past Postgres's range".into())
}

/// The instant `m` microseconds after 2000-01-01.
pub(crate) fn instant(m: i64) -> Result<OffsetDateTime, BoxError> {
    if m == i64::MIN || m == i64::MAX {
        return Err(out_of_range());
    }
    let unix = i128::from(m) + i128::from(POSTGRES_EPOCH_MICROS);
    OffsetDateTime::from_unix_timestamp_nanos(unix * 1000).map_err(|_| out_of_range())
}

impl Put for OffsetDateTime {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_micros(micros(*self)?, carrier, out)
    }
}

impl Put for PrimitiveDateTime {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        put_micros(micros(self.assume_utc())?, carrier, out)
    }
}

impl Put for Date {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::DATE => out.put_i32(self.to_julian_day() - POSTGRES_EPOCH_JULIAN),
            _ => return Err(refused("Date", carrier)),
        }
        Ok(IsNull::No)
    }
}

/// Days since 2000-01-01 of `d`.
pub(crate) fn date_days(d: Date) -> i32 {
    d.to_julian_day() - POSTGRES_EPOCH_JULIAN
}

/// Microseconds since midnight of `t`, its nanoseconds past the microsecond
/// dropped.
pub(crate) fn time_micros(t: Time) -> i64 {
    let (h, m, s, n) = t.as_hms_nano();
    (i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s)) * 1_000_000 + i64::from(n / 1000)
}

/// The time of day `m` microseconds after midnight: `24:00:00`, which
/// Postgres holds, and anything outside a day are out of range.
pub(crate) fn time_of_micros(m: i64) -> Result<Time, BoxError> {
    let secs = m.div_euclid(1_000_000);
    let micros = u32::try_from(m.rem_euclid(1_000_000)).map_err(|_| out_of_range())?;
    let h = u8::try_from(secs / 3600).map_err(|_| out_of_range())?;
    let mi = u8::try_from(secs / 60 % 60).map_err(|_| out_of_range())?;
    let s = u8::try_from(secs % 60).map_err(|_| out_of_range())?;
    // `24:00:00`, which Postgres holds, is no `Time`.
    Time::from_hms_micro(h, mi, s, micros).map_err(|_| out_of_range())
}

impl Put for Time {
    fn put(&self, carrier: &Type, out: &mut BytesMut) -> EncodeResult {
        match *carrier {
            Type::TIME => out.put_i64(time_micros(*self)),
            _ => return Err(refused("Time", carrier)),
        }
        Ok(IsNull::No)
    }
}

fits!(OffsetDateTime: OffsetDateTime);
fits!(PrimitiveDateTime: PrimitiveDateTime);
fits!(Date: Date);
fits!(Time: Time);

/// What a time type reads from a column `col`: its own, or with an explicit
/// `sql` the other timestamp type.
fn accepts(col: u32, own: &Type, ty: &Type) -> bool {
    match col {
        crate::decode::col::TIMESTAMP => *ty == Type::TIMESTAMP,
        crate::decode::col::TIMESTAMPTZ => *ty == Type::TIMESTAMPTZ,
        _ => ty == own,
    }
}

impl Decode<'_> for OffsetDateTime {
    fn accepts(col: u32, ty: &Type) -> bool {
        accepts(col, &Type::TIMESTAMPTZ, ty)
    }

    fn decode(_: u32, _: &Type, raw: &[u8]) -> Result<Self, BoxError> {
        instant(micros_of(raw)?)
    }
}

impl Decode<'_> for PrimitiveDateTime {
    fn accepts(col: u32, ty: &Type) -> bool {
        accepts(col, &Type::TIMESTAMP, ty)
    }

    fn decode(_: u32, _: &Type, raw: &[u8]) -> Result<Self, BoxError> {
        let t = instant(micros_of(raw)?)?;
        Ok(PrimitiveDateTime::new(t.date(), t.time()))
    }
}

impl Decode<'_> for Date {
    fn accepts(_: u32, ty: &Type) -> bool {
        *ty == Type::DATE
    }

    fn decode(_: u32, _: &Type, raw: &[u8]) -> Result<Self, BoxError> {
        date(i32::from_be_bytes(
            raw.try_into().map_err(|_| "a date isn't 4 bytes")?,
        ))
    }
}

impl Decode<'_> for Time {
    fn accepts(_: u32, ty: &Type) -> bool {
        *ty == Type::TIME
    }

    fn decode(_: u32, _: &Type, raw: &[u8]) -> Result<Self, BoxError> {
        time_of_micros(i64::from_be_bytes(
            raw.try_into().map_err(|_| "a time isn't 8 bytes")?,
        ))
    }
}

macro_rules! time_type {
    ($($ty:ty: $cast:literal, $carrier:ident, $list:ident, [$($carries:literal),+], [$($carries_list:literal),+]);*) => {$(
        impl SqlType for $ty {
            const CAST: &'static str = $cast;
            const CAST_LIST: &'static str = concat!($cast, "[]");
            const CARRIER: Type = Type::$carrier;
            const LIST_CARRIER: Type = Type::$list;
            const CARRIES: &'static [&'static str] = &[$($carries),+];
            const CARRIES_LIST: &'static [&'static str] = &[$($carries_list),+];
            const TEXT_FORM: bool = false;
            const READ_AS: &'static str = "";
            const READ_AS_LIST: &'static str = "";
        }

        impl PkValue for $ty {}
        impl Elem for $ty {}
        impl Decodes for $ty {}
    )*};
}

time_type!(
    OffsetDateTime: "timestamptz", TIMESTAMPTZ, TIMESTAMPTZ_ARRAY,
        ["timestamptz", "timestamp"], ["timestamptz[]", "timestamp[]"];
    PrimitiveDateTime: "timestamp", TIMESTAMP, TIMESTAMP_ARRAY,
        ["timestamp", "timestamptz"], ["timestamp[]", "timestamptz[]"];
    Date: "date", DATE, DATE_ARRAY, ["date"], ["date[]"];
    Time: "time", TIME, TIME_ARRAY, ["time"], ["time[]"]
);

crate::field_value!(OffsetDateTime);
crate::field_value!(PrimitiveDateTime);
crate::field_value!(Date);
crate::field_value!(Time);

/// The date `days` after 2000-01-01: `infinity`, `-infinity` and a date past
/// the `time` crate's range are out of range.
pub(crate) fn date(days: i32) -> Result<Date, BoxError> {
    if days == i32::MIN || days == i32::MAX {
        return Err(out_of_range());
    }
    days.checked_add(POSTGRES_EPOCH_JULIAN)
        .and_then(|j| Date::from_julian_day(j).ok())
        .ok_or_else(out_of_range)
}

// S13-6: a range of them, as of chrono's equivalents (`tstzrange`, `tsrange`,
// `daterange`), each bound read by morm as a field of its type is, so
// `infinity` is `Error::OutOfRange` naming the column.
impl crate::types::RangeElem for OffsetDateTime {
    const RANGE: &'static str = "tstzrange";
    const RANGE_LIST: &'static str = "tstzrange[]";
    const RANGE_TYPE: Type = Type::TSTZ_RANGE;
    const RANGE_LIST_TYPE: Type = Type::TSTZ_RANGE_ARRAY;

    fn put(&self, out: &mut BytesMut) -> Result<(), BoxError> {
        out.put_i64(micros(*self)?);
        Ok(())
    }

    fn take(raw: &[u8]) -> Result<Self, BoxError> {
        instant(micros_of(raw)?)
    }
}

impl crate::types::RangeElem for PrimitiveDateTime {
    const RANGE: &'static str = "tsrange";
    const RANGE_LIST: &'static str = "tsrange[]";
    const RANGE_TYPE: Type = Type::TS_RANGE;
    const RANGE_LIST_TYPE: Type = Type::TS_RANGE_ARRAY;

    fn put(&self, out: &mut BytesMut) -> Result<(), BoxError> {
        out.put_i64(micros(self.assume_utc())?);
        Ok(())
    }

    fn take(raw: &[u8]) -> Result<Self, BoxError> {
        let t = instant(micros_of(raw)?)?;
        Ok(PrimitiveDateTime::new(t.date(), t.time()))
    }
}

impl crate::types::RangeElem for Date {
    const RANGE: &'static str = "daterange";
    const RANGE_LIST: &'static str = "daterange[]";
    const RANGE_TYPE: Type = Type::DATE_RANGE;
    const RANGE_LIST_TYPE: Type = Type::DATE_RANGE_ARRAY;

    fn put(&self, out: &mut BytesMut) -> Result<(), BoxError> {
        out.put_i32(self.to_julian_day() - POSTGRES_EPOCH_JULIAN);
        Ok(())
    }

    fn take(raw: &[u8]) -> Result<Self, BoxError> {
        date(i32::from_be_bytes(
            raw.try_into().map_err(|_| "a date isn't 4 bytes")?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0049
    #[test]
    fn time_types_round_trip_through_their_columns() {
        let t = OffsetDateTime::from_unix_timestamp_nanos(946_684_800_000_001_999).unwrap();
        let mut out = BytesMut::new();
        Fits::<OffsetDateTime>::encode(&t, &Type::TIMESTAMPTZ, &mut out).unwrap();
        assert_eq!(&out[..], &1_i64.to_be_bytes());
        let back = <OffsetDateTime as Decode>::decode(0, &Type::TIMESTAMPTZ, &out).unwrap();
        assert_eq!(back.unix_timestamp_nanos(), 946_684_800_000_001_000);
        let d = Date::from_calendar_date(2000, time::Month::January, 2).unwrap();
        let mut out = BytesMut::new();
        Fits::<Date>::encode(&d, &Type::DATE, &mut out).unwrap();
        assert_eq!(&out[..], &1_i32.to_be_bytes());
        assert_eq!(<Date as Decode>::decode(0, &Type::DATE, &out).unwrap(), d);
        let tm = Time::from_hms_micro(1, 2, 3, 4).unwrap();
        let mut out = BytesMut::new();
        Fits::<Time>::encode(&tm, &Type::TIME, &mut out).unwrap();
        assert_eq!(<Time as Decode>::decode(0, &Type::TIME, &out).unwrap(), tm);
        assert!(
            <Time as Decode>::decode(0, &Type::TIME, &86_400_000_000_i64.to_be_bytes()).is_err()
        );
        assert!(
            <OffsetDateTime as Decode>::decode(0, &Type::TIMESTAMPTZ, &i64::MAX.to_be_bytes())
                .is_err()
        );
        assert_eq!(
            <PrimitiveDateTime as SqlType>::CARRIES,
            ["timestamp", "timestamptz"]
        );
    }
}
