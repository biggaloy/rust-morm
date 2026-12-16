//! `Timestamp`, `Uuid` and `Range<T>` as types, so bases and type inference
//! can name them; step 13 adds their encodings.

use std::ops::Bound;

pub use uuid::Uuid;

/// An instant, to the microsecond, as Postgres's `timestamptz` holds one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
