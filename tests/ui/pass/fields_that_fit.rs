// covers: T-0280, R-1208, R-1213, R-1214
//! Step 13: the fields `SqlType`'s table lets sit on these columns compile,
//! so the table can't drift from step 05's: `u32` and `i8` on `numeric`,
//! `u8` on `bigint`, `u128` on `uuid`, a `char` field, a `NonZeroI64` field,
//! `Vec<String>` on `citext[]`, `char(5)[]` and `varchar(5)[]`, `Vec<i16>` on
//! `integer[]`, and `String` on `ltree`, a type morm doesn't know; and the
//! values that fit them, bound through a field.
#![deny(warnings, missing_docs)]

use std::num::NonZeroI64;

use morm::{Condition, model};

/// Every pair. `NonZeroI64` has no `Default`, so the model has none.
#[model(no_default)]
pub struct Fits {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// `u32` on `numeric`.
    #[col(sql = "numeric")]
    pub big: u32,
    /// `i8` on `numeric`.
    #[col(sql = "numeric")]
    pub tiny: i8,
    /// `u8` on `bigint`.
    #[col(sql = "bigint")]
    pub byte: u8,
    /// `u128` on `uuid`.
    #[col(sql = "uuid")]
    pub hash: u128,
    /// A `char`.
    pub letter: char,
    /// A `NonZeroI64`.
    pub count: NonZeroI64,
    /// `Vec<String>` on `citext[]`.
    #[col(sql = "citext[]")]
    pub tags: Vec<String>,
    /// On `char(5)[]`.
    #[col(sql = "char(5)[]")]
    pub codes: Vec<String>,
    /// On `varchar(5)[]`.
    #[col(sql = "varchar(5)[]")]
    pub names: Vec<String>,
    /// `Vec<i16>` on `integer[]`.
    #[col(sql = "integer[]")]
    pub scores: Vec<i16>,
    /// `String` on `ltree`.
    #[col(sql = "ltree")]
    pub path: String,
}

fn main() {
    // A narrower integer, a reference, and a plain value through an Option
    // field's column, each bound through the field.
    let _ = Condition::<Fits>::new()
        .by(Fits::F.big, 7_u16)
        .by(Fits::F.hash, 1_u64)
        .by(Fits::F.path, "a.b")
        .any(Fits::F.id, vec![1_i32, 2]);
}
