// covers: T-0237, R-1131, R-0201, R-0203, R-0186, R-1298
//! What compiles of step 05's rules: `identity` on `smallint`, `integer`,
//! `bigint`, `int4` and `int8`, an `sql` that widens an integer type, `u128`
//! on `uuid`, and a model of the inferred types, all with no warning.
#![deny(warnings, missing_docs)]

use std::num::NonZeroU32;

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use morm::{Model, Timestamp, Uuid, model};

/// `identity` on each of the three types, under each of its names.
#[model]
pub struct Keys {
    /// smallint.
    #[col(pk, identity, sql = "smallint")]
    pub a: i16,
    /// integer.
    #[col(identity, sql = "integer")]
    pub b: i32,
    /// bigint.
    #[col(identity, sql = "bigint")]
    pub c: i64,
    /// int4.
    #[col(identity, sql = "int4")]
    pub d: i32,
    /// int8.
    #[col(identity, sql = "int8")]
    pub e: i64,
    /// Inferred: `int8`.
    #[col(identity)]
    pub f: u32,
}

/// Columns that widen their field's type, and `u128` on `uuid`.
#[model(no_default)]
pub struct Wide {
    /// A compact id: 16 fixed bytes.
    #[col(pk, sql = "uuid")]
    pub id: u128,
    /// u32 on numeric.
    #[col(sql = "numeric")]
    pub a: u32,
    /// i32 on bigint.
    #[col(sql = "bigint")]
    pub b: i32,
    /// u64 on numeric(20,0).
    #[col(sql = "numeric(20, 0)")]
    pub c: u64,
    /// i8 on integer.
    #[col(sql = "pg_catalog.\"int4\"")]
    pub d: i8,
    /// A list of i16 on integer[].
    #[col(sql = "integer[]")]
    pub e: Vec<i16>,
    /// Never zero.
    pub f: NonZeroU32,
}

/// Each type R-0186 infers a column for, owned by this step.
#[model]
pub struct Inferred {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// real.
    pub a: f32,
    /// double precision.
    pub b: f64,
    /// boolean.
    pub c: bool,
    /// text.
    pub d: String,
    /// bytea.
    pub e: Vec<u8>,
    /// timestamptz.
    pub f: DateTime<Utc>,
    /// timestamptz.
    pub g: Timestamp,
    /// timestamp.
    pub h: NaiveDateTime,
    /// date.
    pub i: NaiveDate,
    /// time.
    pub j: NaiveTime,
    /// uuid.
    pub k: Uuid,
    /// jsonb.
    pub l: serde_json::Value,
    /// text[].
    pub m: Vec<String>,
    /// Nullable.
    pub n: Option<u64>,
    /// text, one character.
    pub o: char,
}

fn main() {
    let _ = (Keys::SELECT, <Wide as Model>::SELECT, Inferred::SELECT);
    let _ = InferredRef::from_row;
}
