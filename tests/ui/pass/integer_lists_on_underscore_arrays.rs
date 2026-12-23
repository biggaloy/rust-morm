// covers: T-0280, R-1208, R-0201
//! Step 13 (S13-18): an integer field's list on an integer array written by
//! Postgres's own `_` name compiles exactly as on the `[]` spelling, through
//! step 05's integer check: `_int2`, `_int4` and `_int8`, quoted or after
//! `pg_catalog.`, and `_numeric` and `_uuid`, each as wide as the `[]`
//! spelling takes. A `Vec<u8>` too, as on `int2[]` (step 13's open
//! question 3, R-0201).
#![deny(warnings, missing_docs)]

use morm::model;

/// Every pair.
#[model]
pub struct UnderscoreLists {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// `Vec<i32>` on `_int4`, as on `int4[]`.
    #[col(sql = "_int4")]
    pub fours: Vec<i32>,
    /// The same after `pg_catalog.`.
    #[col(sql = "pg_catalog._int4")]
    pub qualified: Vec<i32>,
    /// The same quoted.
    #[col(sql = "\"_int4\"")]
    pub quoted: Vec<i32>,
    /// `Vec<i16>` on `_int2`.
    #[col(sql = "_int2")]
    pub twos: Vec<i16>,
    /// `Vec<i64>` on `_int8`.
    #[col(sql = "_int8")]
    pub eights: Vec<i64>,
    /// `Vec<u32>` on `_int8`, a wider column.
    #[col(sql = "_int8")]
    pub unsigned: Vec<u32>,
    /// `Vec<i16>` on `_int4`, a wider column.
    #[col(sql = "_int4")]
    pub widened: Vec<i16>,
    /// `Vec<i64>` on `_numeric`.
    #[col(sql = "_numeric")]
    pub numbers: Vec<i64>,
    /// `Vec<u64>` on `_numeric(20,0)`, which holds every `u64`.
    #[col(sql = "_numeric(20,0)")]
    pub big: Vec<u64>,
    /// `Vec<u128>` on `_uuid`.
    #[col(sql = "_uuid")]
    pub ids: Vec<u128>,
    /// `Option<Vec<i32>>` on `_int4`.
    #[col(sql = "_int4")]
    pub maybe: Option<Vec<i32>>,
    /// `Vec<u8>` on `_int2`, as on `int2[]`.
    #[col(sql = "_int2")]
    pub bytes: Vec<u8>,
    /// `Option<Vec<u8>>` on a quoted `_int4`.
    #[col(sql = "\"_int4\"")]
    pub maybe_bytes: Option<Vec<u8>>,
    /// `Vec<u8>` on `pg_catalog._int8`.
    #[col(sql = "pg_catalog._int8")]
    pub wide_bytes: Vec<u8>,
}

fn main() {}
