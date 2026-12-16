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
}
