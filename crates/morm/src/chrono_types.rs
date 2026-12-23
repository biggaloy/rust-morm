//! chrono's types as Postgres holds them (the `chrono` feature, R-0049):
//! microseconds and days since 2000-01-01, and microseconds since midnight.
//!
//! An instant and a naive time are the same 8 bytes on the wire, so an
//! instant on a `timestamp` column is its UTC wall time and a naive time on a
//! `timestamptz` column is read as UTC, with no answer depending on the
//! session's `TimeZone` (R-1207, R-1302). Postgres's `infinity` and a value
//! past chrono's range are no value chrono holds, so reading one is
//! `Error::OutOfRange`, never a clamped value.

use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};

use crate::decode::out_of_range;
use crate::numeric::BoxError;
use crate::types::POSTGRES_EPOCH_MICROS;

/// 2000-01-01, Postgres's epoch, in days from chrono's day 1 (0001-01-01).
const POSTGRES_EPOCH_DAYS: i32 = 730_120;

/// Microseconds since 2000-01-01 of the instant `v`, its nanoseconds past
/// the microsecond dropped, as Postgres stores them (R-0207).
pub(crate) fn micros_utc(v: &DateTime<Utc>) -> Result<i64, BoxError> {
    v.timestamp_micros()
        .checked_sub(POSTGRES_EPOCH_MICROS)
        .ok_or_else(|| "the instant is past Postgres's range".into())
}

/// The instant `m` microseconds after 2000-01-01.
pub(crate) fn utc_of(m: i64) -> Result<DateTime<Utc>, BoxError> {
    if m == i64::MIN || m == i64::MAX {
        return Err(out_of_range());
    }
    m.checked_add(POSTGRES_EPOCH_MICROS)
        .and_then(DateTime::from_timestamp_micros)
        .ok_or_else(out_of_range)
}

/// Days since 2000-01-01 of `d`.
pub(crate) fn days_of(d: &NaiveDate) -> Result<i32, BoxError> {
    use chrono::Datelike;
    d.num_days_from_ce()
        .checked_sub(POSTGRES_EPOCH_DAYS)
        .ok_or_else(|| "the date is past Postgres's range".into())
}

/// The date `days` after 2000-01-01.
pub(crate) fn date_of(days: i32) -> Result<NaiveDate, BoxError> {
    if days == i32::MIN || days == i32::MAX {
        return Err(out_of_range());
    }
    days.checked_add(POSTGRES_EPOCH_DAYS)
        .and_then(NaiveDate::from_num_days_from_ce_opt)
        .ok_or_else(out_of_range)
}

/// The time of day `m` microseconds after midnight: `24:00:00`, which
/// Postgres's `time` holds, and anything outside a day are out of range,
/// never wrapped (S13-1).
pub(crate) fn time_of(m: i64) -> Result<NaiveTime, BoxError> {
    if !(0..86_400_000_000).contains(&m) {
        return Err(out_of_range());
    }
    let secs = u32::try_from(m / 1_000_000).map_err(|_| out_of_range())?;
    let nanos = u32::try_from(m % 1_000_000).map_err(|_| out_of_range())? * 1000;
    NaiveTime::from_num_seconds_from_midnight_opt(secs, nanos).ok_or_else(out_of_range)
}

/// Microseconds since midnight of `t`, its nanoseconds past the microsecond
/// dropped.
pub(crate) fn time_micros(t: &NaiveTime) -> i64 {
    i64::from(t.num_seconds_from_midnight()) * 1_000_000 + i64::from(t.nanosecond() / 1000)
}

mod put {
    use bytes::{BufMut, BytesMut};
    use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
    use tokio_postgres::types::{IsNull, Type};

    use super::{days_of, micros_utc, time_micros};
    use crate::encode::{EncodeResult, Put, fits, put_micros, refused};
    use crate::numeric::BoxError;
    use crate::param::Fits;

    // R-1207: an instant on `timestamp` is its UTC wall time.
    impl Put for DateTime<Utc> {
        #[inline]
        fn put(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
            put_micros(micros_utc(self)?, carrier, out)
        }
    }

    // R-1207: a naive time on `timestamptz` is read as UTC.
    impl Put for NaiveDateTime {
        #[inline]
        fn put(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
            put_micros(micros_utc(&self.and_utc())?, carrier, out)
        }
    }

    impl Put for NaiveDate {
        #[inline]
        fn put(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
            match *carrier {
                Type::DATE => out.put_i32(days_of(self)?),
                _ => return Err(refused("NaiveDate", carrier)),
            }
            Ok(IsNull::No)
        }
    }

    impl Put for NaiveTime {
        #[inline]
        fn put(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
            match *carrier {
                Type::TIME => out.put_i64(time_micros(self)),
                _ => return Err(refused("NaiveTime", carrier)),
            }
            Ok(IsNull::No)
        }
    }

    fits!(DateTime<Utc>: DateTime<Utc>);
    fits!(NaiveDateTime: NaiveDateTime);
    fits!(NaiveDate: NaiveDate);
    fits!(NaiveTime: NaiveTime);
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-1207, R-1302
    #[test]
    fn instants_and_dates_count_from_2000() {
        let at = DateTime::parse_from_rfc3339("2000-01-01T00:00:01.000002Z")
            .unwrap()
            .to_utc();
        assert_eq!(micros_utc(&at).unwrap(), 1_000_002);
        assert_eq!(utc_of(1_000_002).unwrap(), at);
        // Nanoseconds past the microsecond are dropped, before 2000 too.
        let before = DateTime::parse_from_rfc3339("1999-12-31T23:59:59.9999999Z")
            .unwrap()
            .to_utc();
        assert_eq!(micros_utc(&before).unwrap(), -1);
        assert!(
            utc_of(i64::MAX)
                .unwrap_err()
                .is::<crate::decode::OutOfRange>()
        );
        assert!(utc_of(i64::MIN).is_err());
        let d = NaiveDate::from_ymd_opt(2000, 1, 2).unwrap();
        assert_eq!(days_of(&d).unwrap(), 1);
        assert_eq!(
            date_of(-1).unwrap(),
            NaiveDate::from_ymd_opt(1999, 12, 31).unwrap()
        );
        assert!(date_of(i32::MAX).is_err());
        let t = NaiveTime::from_hms_nano_opt(1, 0, 0, 1_999).unwrap();
        assert_eq!(time_micros(&t), 3_600_000_001);
        // S13-1: 24:00:00 is out of range, never midnight.
        assert_eq!(
            time_of(86_399_999_999).unwrap(),
            NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999).unwrap()
        );
        assert!(
            time_of(86_400_000_000)
                .unwrap_err()
                .is::<crate::decode::OutOfRange>()
        );
        assert!(time_of(-1).is_err());
        assert_eq!(time_of(0).unwrap(), NaiveTime::MIN);
    }
}
