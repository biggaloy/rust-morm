// covers: T-0237, R-1131, R-0201, R-0203, R-0186, R-1298, R-0199
//! What compiles of step 05's rules: `identity` on `smallint`, `integer`,
//! `bigint`, `int4` and `int8`, and on a user type whose `SqlType::CAST` is
//! `bigint` (S5-5), an `sql` that widens an integer type, `u128` on `uuid`,
//! `char` on `text`, `varchar` and a one-character `bpchar` (S5-3), lists on
//! arrays (S5-2), and a model of the inferred types, all with no warning.
#![deny(warnings, missing_docs)]

use std::error::Error;
use std::num::NonZeroU32;

use bytes::BytesMut;
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time};
use morm::{Model, Timestamp, Uuid, model};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

/// A user's own counter, whose cast is spelled `bigint`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counter(pub i64);

impl ToSql for Counter {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        <i64 as ToSql>::accepts(ty)
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Counter {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        i64::from_sql(ty, raw).map(Counter)
    }

    fn accepts(ty: &Type) -> bool {
        <i64 as FromSql>::accepts(ty)
    }
}

impl morm::SqlType for Counter {
    const CAST: &'static str = "bigint";
    const CAST_LIST: &'static str = "bigint[]";
    const CARRIER: Type = Type::INT8;
    const LIST_CARRIER: Type = Type::INT8_ARRAY;
    const CARRIES: &'static [&'static str] = &["bigint"];
    const CARRIES_LIST: &'static [&'static str] = &["bigint[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl serde::Serialize for Counter {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

/// `identity` with no `sql` on a user type whose cast is `bigint` (S5-5).
#[model]
pub struct Counted {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// Inferred: `bigint`, the type's own cast.
    #[col(identity)]
    pub n: Counter,
}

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
    /// u64 on numeric(20) and numeric(25, 0): a scale of 0 holds no
    /// fraction.
    #[col(sql = "numeric(25, 0)")]
    pub g: u64,
    /// A list of u16 on numeric[].
    #[col(sql = "numeric[]")]
    pub h: Vec<u16>,
    /// A list of u8 on smallint[], each element a number.
    #[col(sql = "int2[]")]
    pub i: Vec<u8>,
    /// A char on char(1), bare.
    #[col(sql = "char")]
    pub j: char,
    /// A char on character(1).
    #[col(sql = "character(1)")]
    pub k: Option<char>,
    /// A char on varchar(5).
    #[col(sql = "varchar(5)")]
    pub l: char,
    /// A list of char on char(1)[].
    #[col(sql = "char[]")]
    pub m: Vec<char>,
    /// bytea, spelled out.
    #[col(sql = "pg_catalog.bytea")]
    pub n: Vec<u8>,
}

/// Each type R-0186 infers a column for, owned by this step. The `time`
/// crate's types, morm's default timestamps, have no `Default`, so neither
/// has the model.
#[model(no_default)]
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
    pub f: OffsetDateTime,
    /// timestamptz.
    pub g: Timestamp,
    /// timestamp.
    pub h: PrimitiveDateTime,
    /// date.
    pub i: Date,
    /// time.
    pub j: Time,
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
    let _ = (
        Keys::SELECT,
        <Wide as Model>::SELECT,
        Inferred::SELECT,
        Counted::SELECT,
    );
    let _ = InferredRef::from_row;
    let _ = WideRef::from_row;
}
