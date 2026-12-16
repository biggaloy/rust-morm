//! `Timestamp`, `Uuid` and `Range<T>` as types, so bases and type inference
//! can name them; step 13 adds their encodings.

use std::ops::Bound;

pub use uuid::Uuid;

/// An instant, to the microsecond, as Postgres's `timestamptz` holds one.
///
/// Its `Default` is the epoch, 1970-01-01 00:00:00 UTC: what a `db_set`
/// field such as `created_at` holds until an insert reads Postgres's value
/// back, as an identity key holds 0.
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
}

/// Microseconds from 1970-01-01 to 2000-01-01, Postgres's epoch.
const POSTGRES_EPOCH_MICROS: i64 = 946_684_800_000_000;

// Step 05: a `timestamptz` column decodes into a Timestamp (R-0186); step 13
// adds its encoding.
impl<'a> tokio_postgres::types::FromSql<'a> for Timestamp {
    fn from_sql(
        _: &tokio_postgres::types::Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let bytes: [u8; 8] = raw.try_into().map_err(|_| "a timestamptz isn't 8 bytes")?;
        // Postgres's `infinity` and `-infinity`, i64::MAX and i64::MIN, are
        // no instant.
        let micros = Some(i64::from_be_bytes(bytes))
            .filter(|m| *m != i64::MIN && *m != i64::MAX)
            .and_then(|m| m.checked_add(POSTGRES_EPOCH_MICROS))
            .ok_or("the timestamptz is past the range of morm::Timestamp")?;
        Ok(Timestamp { micros })
    }

    tokio_postgres::types::accepts!(TIMESTAMPTZ);
}

// Step 05: every model implements Serialize (R-0218), so a Timestamp field
// must. It's written as a `DateTime<Utc>` is, in RFC 3339 with `Z`, such as
// `2026-05-01T12:00:00.250Z`, so the two instant types read the same.
impl serde::Serialize for Timestamp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match chrono::DateTime::<chrono::Utc>::from_timestamp_micros(self.micros) {
            Some(at) => at.serialize(serializer),
            None => Err(serde::ser::Error::custom(
                "the instant is past the years chrono can write",
            )),
        }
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
        use tokio_postgres::types::{FromSql, Type};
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
        assert!(!<Timestamp as FromSql>::accepts(&Type::TIMESTAMP));
    }

    // covers: R-0186
    #[test]
    fn a_timestamp_serializes_as_a_datetime_does() {
        let at = Timestamp::from_unix_micros(1_777_636_800_250_000);
        assert_eq!(
            serde_json::to_string(&at).unwrap(),
            "\"2026-05-01T12:00:00.250Z\""
        );
        let same = chrono::DateTime::from_timestamp_micros(at.unix_micros()).unwrap();
        assert_eq!(
            serde_json::to_string(&at).unwrap(),
            serde_json::to_string(&same).unwrap()
        );
        assert!(serde_json::to_string(&Timestamp::from_unix_micros(i64::MAX)).is_err());
    }
}
