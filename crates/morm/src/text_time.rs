//! Step 56, question 2: times and dates inside a `PgComposite`, as Postgres's
//! text form holds them (R-1308).
//!
//! A composite is read as `::text`, so each time field comes back as
//! Postgres prints it with `DateStyle` `ISO`, its default:
//! `2024-01-02 03:04:05.123456+00` for a `timestamptz` (the offset is the
//! session's, UTC for morm's, but any `±HH[:MM[:SS]]` is read), the same with
//! no offset for a `timestamp`, `2024-01-02` for a `date`, `03:04:05.5` for a
//! `time`, a year of four digits or more, and ` BC` after a year before 1.
//! This module reads exactly that, and nothing else: another `DateStyle`'s
//! text is an error saying so, never a guess, and `infinity` or `-infinity`
//! is `Error::OutOfRange`, as it is for a time column (S13-6).
//!
//! It writes the same form, so the value round-trips: an instant as its UTC
//! time with `+00`, and a naive time as that wall time with `+00` too
//! (S56-10), so a `timestamptz` attribute stores it as that wall time in UTC
//! (R-1207) whatever the session's `TimeZone`, while a `timestamp` attribute
//! ignores the offset. Each is written to the microsecond, as
//! Postgres stores them, any nanoseconds past it dropped, as the binary
//! encoders drop them. Each type then reads and writes through its own
//! conversions to Postgres's microseconds and days since 2000-01-01, so a
//! value past the type's range is `Error::OutOfRange` exactly as it is in a
//! column.

use std::fmt::Write as _;

use bytes::BytesMut;
use tokio_postgres::types::IsNull;

use crate::decode::out_of_range;
use crate::numeric::BoxError;

type EncodeResult = Result<IsNull, BoxError>;

/// Days from 1970-01-01 to 2000-01-01, Postgres's epoch.
const EPOCH_DAYS: i64 = 10_957;
const MICROS_PER_DAY: i64 = 86_400_000_000;

/// The proleptic Gregorian date `days` after 1970-01-01, as an astronomical
/// year (0 is 1 BC), a month and a day (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The days from 1970-01-01 to the astronomical year `y`, month `m` and day
/// `d`, which must be a real date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn wrote(r: std::fmt::Result) -> Result<(), BoxError> {
    r.map_err(|_| "a time that can't be written".into())
}

/// `fmt::Write` into a `BytesMut`.
struct Writer<'a>(&'a mut BytesMut);

impl std::fmt::Write for Writer<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// Writes the date `days` after 2000-01-01, its year as Postgres prints
/// it, four digits or more, and returns whether the year is before 1, so
/// the caller writes ` BC` where Postgres does: after a date, or after a
/// timestamp's time and offset.
fn put_date(out: &mut BytesMut, days: i64) -> Result<bool, BoxError> {
    let (y, m, d) = civil(days + EPOCH_DAYS);
    let (year, bc) = if y <= 0 { (1 - y, true) } else { (y, false) };
    wrote(write!(Writer(out), "{year:04}-{m:02}-{d:02}"))?;
    Ok(bc)
}

/// Writes `micros` after midnight: `03:04:05`, and `.ffffff` when it isn't a
/// whole second.
fn put_clock(out: &mut BytesMut, micros: i64) -> Result<(), BoxError> {
    let secs = micros / 1_000_000;
    let frac = micros % 1_000_000;
    wrote(write!(
        Writer(out),
        "{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    ))?;
    if frac != 0 {
        wrote(write!(Writer(out), ".{frac:06}"))?;
    }
    Ok(())
}

/// Writes a `date`, `days` after 2000-01-01.
pub(crate) fn write_date(out: &mut BytesMut, days: i32) -> EncodeResult {
    if put_date(out, i64::from(days))? {
        out.extend_from_slice(b" BC");
    }
    Ok(IsNull::No)
}

/// Writes a `time`, `micros` after midnight.
pub(crate) fn write_time(out: &mut BytesMut, micros: i64) -> EncodeResult {
    if !(0..=MICROS_PER_DAY).contains(&micros) {
        return Err("a time of day outside a day".into());
    }
    put_clock(out, micros)?;
    Ok(IsNull::No)
}

/// Writes a timestamp `micros` after 2000-01-01 (UTC for an instant, the
/// wall time for a naive time), always with `+00`: a `timestamp` attribute
/// ignores the offset, and a `timestamptz` one then reads the same instant
/// in any session `TimeZone` (S56-10).
pub(crate) fn write_timestamp(out: &mut BytesMut, micros: i64) -> EncodeResult {
    let days = micros.div_euclid(MICROS_PER_DAY);
    let bc = put_date(out, days)?;
    out.extend_from_slice(b" ");
    put_clock(out, micros.rem_euclid(MICROS_PER_DAY))?;
    out.extend_from_slice(b"+00");
    if bc {
        out.extend_from_slice(b" BC");
    }
    Ok(IsNull::No)
}

/// The error for text that isn't Postgres's ISO form of `what`.
fn not_iso(what: &'static str) -> BoxError {
    match what {
        "date" => "a date in a composite that isn't Postgres's ISO form, 2024-01-02: is the \
                   session's DateStyle ISO, Postgres's default?"
            .into(),
        "time" => "a time in a composite that isn't Postgres's ISO form, 03:04:05.5: is the \
                   session's DateStyle ISO, Postgres's default?"
            .into(),
        _ => "a timestamp in a composite that isn't Postgres's ISO form, \
              2024-01-02 03:04:05.5+00: is the session's DateStyle ISO, Postgres's default?"
            .into(),
    }
}

/// Reads text a byte at a time, every position checked.
struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    /// Between `min` and `max` digits, as a number.
    fn digits(&mut self, min: usize, max: usize) -> Option<i64> {
        let start = self.at;
        let mut n: i64 = 0;
        while let Some(c) = self.peek().filter(u8::is_ascii_digit) {
            if self.at - start == max {
                return None;
            }
            n = n.checked_mul(10)?.checked_add(i64::from(c - b'0'))?;
            self.at += 1;
        }
        (self.at - start >= min).then_some(n)
    }

    fn done(&self) -> bool {
        self.at == self.b.len()
    }
}

/// `infinity` and `-infinity`: no value of a Rust time type.
fn infinite(text: &str) -> bool {
    matches!(text, "infinity" | "-infinity")
}

/// `YYYY-MM-DD`, its year four digits or more, as an astronomical year,
/// month and day; ` BC` is read by the caller.
fn date_part(c: &mut Cursor<'_>) -> Option<(i64, i64, i64)> {
    let y = c.digits(4, 9)?;
    if !c.eat(b'-') {
        return None;
    }
    let m = c.digits(2, 2)?;
    if !c.eat(b'-') {
        return None;
    }
    let d = c.digits(2, 2)?;
    Some((y, m, d))
}

/// Days from 2000-01-01 of a year as printed, month and day, `bc` meaning
/// the year is before 1; `None` for a date that doesn't exist.
fn days_of(y: i64, m: i64, d: i64, bc: bool) -> Option<i64> {
    if y == 0 {
        return None;
    }
    let y = if bc { 1 - y } else { y };
    if !(1..=12).contains(&m) || d < 1 || d > month_days(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d) - EPOCH_DAYS)
}

/// `HH:MM:SS[.f]`, up to six fraction digits, as microseconds after
/// midnight; `24:00:00` is read, and a type that can't hold it refuses it.
fn clock_part(c: &mut Cursor<'_>) -> Option<i64> {
    let h = c.digits(2, 2)?;
    if !c.eat(b':') {
        return None;
    }
    let mi = c.digits(2, 2)?;
    if !c.eat(b':') {
        return None;
    }
    let s = c.digits(2, 2)?;
    let mut frac = 0;
    if c.eat(b'.') {
        let start = c.at;
        frac = c.digits(1, 6)?;
        for _ in c.at - start..6 {
            frac *= 10;
        }
    }
    if mi > 59 || s > 59 || h > 24 || (h == 24 && (mi, s, frac) != (0, 0, 0)) {
        return None;
    }
    Some(((h * 60 + mi) * 60 + s) * 1_000_000 + frac)
}

/// A `date`'s text, as days after 2000-01-01.
pub(crate) fn read_date(text: &str) -> Result<i32, BoxError> {
    if infinite(text) {
        return Err(out_of_range());
    }
    let mut c = Cursor {
        b: text.as_bytes(),
        at: 0,
    };
    let parsed = date_part(&mut c).and_then(|(y, m, d)| {
        let bc = c.b[c.at..] == *b" BC";
        if bc {
            c.at += 3;
        }
        c.done().then(|| days_of(y, m, d, bc)).flatten()
    });
    let days = parsed.ok_or_else(|| not_iso("date"))?;
    i32::try_from(days).map_err(|_| out_of_range())
}

/// A `time`'s text, as microseconds after midnight.
pub(crate) fn read_time(text: &str) -> Result<i64, BoxError> {
    let mut c = Cursor {
        b: text.as_bytes(),
        at: 0,
    };
    clock_part(&mut c)
        .filter(|_| c.done())
        .ok_or_else(|| not_iso("time"))
}

/// A `timestamptz`'s or a `timestamp`'s text, as microseconds after
/// 2000-01-01 UTC: an offset, when there is one, is taken off, so a naive
/// time is its UTC wall time, as on the wire (R-1207).
pub(crate) fn read_timestamp(text: &str) -> Result<i64, BoxError> {
    if infinite(text) {
        return Err(out_of_range());
    }
    let mut c = Cursor {
        b: text.as_bytes(),
        at: 0,
    };
    let parsed = (|| {
        let (y, m, d) = date_part(&mut c)?;
        if !c.eat(b' ') {
            return None;
        }
        let clock = clock_part(&mut c)?;
        if clock == MICROS_PER_DAY {
            return None;
        }
        let mut offset = 0;
        if let Some(sign @ (b'+' | b'-')) = c.peek() {
            c.at += 1;
            let mut secs = c.digits(2, 2)? * 3600;
            if c.eat(b':') {
                secs += c.digits(2, 2)? * 60;
                if c.eat(b':') {
                    secs += c.digits(2, 2)?;
                }
            }
            offset = if sign == b'-' { -secs } else { secs };
        }
        let bc = c.b[c.at..] == *b" BC";
        if bc {
            c.at += 3;
        }
        if !c.done() {
            return None;
        }
        let days = days_of(y, m, d, bc)?;
        Some((days, clock, offset))
    })();
    let (days, clock, offset) = parsed.ok_or_else(|| not_iso("timestamp"))?;
    days.checked_mul(MICROS_PER_DAY)
        .and_then(|m| m.checked_add(clock))
        .and_then(|m| m.checked_sub(offset * 1_000_000))
        .filter(|m| *m != i64::MIN && *m != i64::MAX)
        .ok_or_else(out_of_range)
}

// ---- Each type's text form inside a composite ----

use crate::pg_types::TextValue;
use crate::types::Timestamp;

impl TextValue for Timestamp {
    fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
        let m = self
            .postgres_micros()
            .ok_or("the instant is past Postgres's range")?;
        write_timestamp(out, m)
    }

    fn read_text(text: &str) -> Result<Self, BoxError> {
        Timestamp::from_postgres_micros(read_timestamp(text)?).ok_or_else(out_of_range)
    }
}

#[cfg(feature = "time")]
mod time_text {
    use bytes::BytesMut;
    use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};

    use super::{
        EncodeResult, read_date, read_time, read_timestamp, write_date, write_time, write_timestamp,
    };
    use crate::numeric::BoxError;
    use crate::pg_types::TextValue;
    use crate::time_types::{date, date_days, instant, micros, time_micros, time_of_micros};

    impl TextValue for OffsetDateTime {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_timestamp(out, micros(*self)?)
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            instant(read_timestamp(text)?)
        }
    }

    impl TextValue for PrimitiveDateTime {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_timestamp(out, micros(self.assume_utc())?)
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            let t = instant(read_timestamp(text)?)?;
            Ok(PrimitiveDateTime::new(t.date(), t.time()))
        }
    }

    impl TextValue for Date {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_date(out, date_days(*self))
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            date(read_date(text)?)
        }
    }

    impl TextValue for Time {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_time(out, time_micros(*self))
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            time_of_micros(read_time(text)?)
        }
    }
}

#[cfg(feature = "chrono")]
mod chrono_text {
    use bytes::BytesMut;
    use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

    use super::{
        EncodeResult, read_date, read_time, read_timestamp, write_date, write_time, write_timestamp,
    };
    use crate::chrono_types::{date_of, days_of, micros_utc, time_micros, time_of, utc_of};
    use crate::numeric::BoxError;
    use crate::pg_types::TextValue;

    impl TextValue for DateTime<Utc> {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_timestamp(out, micros_utc(self)?)
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            utc_of(read_timestamp(text)?)
        }
    }

    impl TextValue for NaiveDateTime {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_timestamp(out, micros_utc(&self.and_utc())?)
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            utc_of(read_timestamp(text)?).map(|t| t.naive_utc())
        }
    }

    impl TextValue for NaiveDate {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_date(out, days_of(self)?)
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            date_of(read_date(text)?)
        }
    }

    impl TextValue for NaiveTime {
        fn write_text(&self, out: &mut BytesMut) -> EncodeResult {
            write_time(out, time_micros(self))
        }

        fn read_text(text: &str) -> Result<Self, BoxError> {
            time_of(read_time(text)?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: impl FnOnce(&mut BytesMut) -> EncodeResult) -> String {
        let mut out = BytesMut::new();
        f(&mut out).unwrap();
        String::from_utf8(out.to_vec()).unwrap()
    }

    // covers: R-1308
    #[test]
    fn reads_and_writes_postgres_iso_text() {
        // As Postgres 18.6 prints them in a composite, `DateStyle` ISO.
        let m = read_timestamp("2024-01-02 03:04:05.123456+00").unwrap();
        // Naive and instant alike are written with `+00` (S56-10).
        assert_eq!(
            text(|o| write_timestamp(o, m)),
            "2024-01-02 03:04:05.123456+00"
        );
        assert_eq!(read_timestamp("2024-01-02 03:04:05.123456").unwrap(), m);
        // An offset is taken off, to seconds.
        assert_eq!(
            read_timestamp("2024-01-02 08:34:05.123456+05:30").unwrap(),
            m
        );
        assert_eq!(
            read_timestamp("4714-11-24 00:17:30+00:17:30 BC").unwrap(),
            read_timestamp("4714-11-24 00:00:00+00 BC").unwrap()
        );
        assert_eq!(
            read_timestamp("2000-01-01 00:00:00-01").unwrap(),
            3_600_000_000
        );
        // A fraction of one to six digits.
        assert_eq!(read_timestamp("2000-01-01 00:00:00.5").unwrap(), 500_000);
        // BC, after the offset, and years past 9999.
        let bc = read_timestamp("0044-03-15 12:00:00+00 BC").unwrap();
        assert_eq!(
            text(|o| write_timestamp(o, bc)),
            "0044-03-15 12:00:00+00 BC"
        );
        let far = read_timestamp("294276-12-31 23:59:59.999999").unwrap();
        assert_eq!(
            text(|o| write_timestamp(o, far)),
            "294276-12-31 23:59:59.999999+00"
        );
        // Dates, BC and far; times, 24:00:00 among them.
        for d in [
            "2024-01-02",
            "0044-03-15 BC",
            "5874897-12-31",
            "0001-01-01",
            "0001-12-31 BC",
        ] {
            let days = read_date(d).unwrap();
            assert_eq!(text(|o| write_date(o, days)), d);
        }
        assert_eq!(read_date("2000-01-01").unwrap(), 0);
        for t in ["03:04:05", "00:00:00.000001", "23:59:59.999999", "24:00:00"] {
            let micros = read_time(t).unwrap();
            assert_eq!(text(|o| write_time(o, micros)), t);
        }
        assert_eq!(read_time("03:04:05.5").unwrap(), 11_045_500_000);
        // Every day of a leap and a common year, both ways.
        let start = read_date("2023-01-01").unwrap();
        for days in start..start + 731 {
            let t = text(|o| write_date(o, days));
            assert_eq!(read_date(&t).unwrap(), days, "{t}");
        }
    }

    // covers: R-1308
    #[test]
    fn refuses_infinity_and_anything_but_iso_text() {
        for t in ["infinity", "-infinity"] {
            assert!(
                read_timestamp(t)
                    .unwrap_err()
                    .is::<crate::decode::OutOfRange>()
            );
            assert!(read_date(t).unwrap_err().is::<crate::decode::OutOfRange>());
        }
        for bad in [
            "",
            "2024-01-02",                   // no time
            "2024-01-02T03:04:05+00",       // not Postgres's form
            "02/01/2024 03:04:05",          // DateStyle SQL
            "Tue Jan 02 03:04:05 2024 UTC", // DateStyle Postgres
            "02.01.2024 03:04:05",          // DateStyle German
            "2024-01-02 03:04:05 UTC",      // a zone name
            "2024-13-02 03:04:05",          // no such month
            "2023-02-29 03:04:05",          // no such day
            "0000-01-01 00:00:00",          // no year 0
            "2024-01-02 24:00:00",          // not a time of a timestamp
            "2024-01-02 03:60:05",
            "2024-01-02 03:04:05.1234567", // past the microsecond
            "2024-01-02 03:04:05.",
            "2024-01-02 03:04:05+5",
            "2024-01-02 03:04:05+00 bc",
            "2024-01-02 03:04:05+00x",
            "999-01-02 03:04:05", // a year of three digits
        ] {
            assert!(read_timestamp(bad).is_err(), "{bad:?}");
        }
        for bad in [
            "",
            "2024-1-02",
            "2024-01-02 03:04:05",
            "2024-02-30",
            "2024-01-02 AD",
        ] {
            assert!(read_date(bad).is_err(), "{bad:?}");
        }
        for bad in [
            "",
            "3:04:05",
            "24:00:01",
            "03:04",
            "03:04:05+00",
            "03:04:05.1234567",
        ] {
            assert!(read_time(bad).is_err(), "{bad:?}");
        }
        // Another DateStyle's text is an error naming DateStyle, so the
        // README's notice tells the reader what to set.
        for other in [
            "02/01/2024 03:04:05",
            "Tue Jan 02 03:04:05 2024 UTC",
            "02.01.2024 03:04:05",
        ] {
            let e = read_timestamp(other).unwrap_err().to_string();
            assert!(e.contains("DateStyle"), "{other:?}: {e}");
        }
        for other in ["01/02/2024", "02.01.2024"] {
            let e = read_date(other).unwrap_err().to_string();
            assert!(e.contains("DateStyle"), "{other:?}: {e}");
        }
        // Every truncation of a valid input is an error, never a panic.
        let full = "0044-03-15 12:34:56.789+05:30:15 BC";
        assert!(read_timestamp(full).is_ok());
        for i in 0..full.len() {
            let _ = read_timestamp(&full[..i]);
            let _ = read_date(&full[..i]);
            let _ = read_time(&full[..i]);
        }
        // A year too large for the arithmetic is an error.
        assert!(read_timestamp("999999999-12-31 00:00:00").is_err());
    }
}
