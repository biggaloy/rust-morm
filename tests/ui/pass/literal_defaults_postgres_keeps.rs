// covers: R-0367, R-0775, R-0161
//! Literal defaults Postgres stores as written compile, and fill `Default`
//! with that value (S4-11, S4-12, S4-16, S4-17): a float literal anywhere
//! in its float's range, however many digits it has, as Postgres 18.6 and
//! 17.11 stored each of these; one an `f32` holds exactly on a `double
//! precision` column; a quoted default written to a `char(n)`'s length, or
//! on a type that keeps text as written; and a number that fits a
//! `numeric`'s scale, in any spelling of the type. A user type with its own
//! `SqlType` and no numeric literal on a float column, where the column
//! fills the value, rounds as its `SqlType::CAST` says (S4-25).
#![deny(warnings, missing_docs)]

use std::error::Error;

use bytes::BytesMut;
use morm::model;
use morm_tests::models::{Float4, Float8, Int8, Text};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

/// A user's own `double precision` type, with no numeric literal default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meters(pub f64);

impl ToSql for Meters {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        <f64 as ToSql>::accepts(ty)
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Meters {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        f64::from_sql(ty, raw).map(Meters)
    }

    fn accepts(ty: &Type) -> bool {
        <f64 as FromSql>::accepts(ty)
    }
}

impl morm::SqlType for Meters {
    const CAST: &'static str = "float8";
    const CAST_LIST: &'static str = "float8[]";
    const CARRIER: Type = Type::FLOAT8;
    const LIST_CARRIER: Type = Type::FLOAT8_ARRAY;
    // A user type lists every column type it sits on (R-1208).
    const CARRIES: &'static [&'static str] = &["float8", "float4"];
    const CARRIES_LIST: &'static [&'static str] = &["float8[]", "float4[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl serde::Serialize for Meters {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

/// A user type on a float column, where the column fills the value.
#[model]
pub struct Track {
    /// The key.
    #[col(pk)]
    pub id: Int8,
    /// On `double precision`, filled by the column.
    #[col(sql = "double precision", not_null, default = "0")]
    pub opt: Option<Meters>,
    /// On `real`, filled by the column.
    #[col(sql = "real", not_null, default = "0")]
    pub on_real: Option<Meters>,
    /// Set by Postgres.
    #[col(sql = "double precision", db_set, default = "0")]
    pub set: Meters,
}

/// Values at the edges of each float's range.
#[model]
pub struct Edges {
    /// The key.
    #[col(pk)]
    pub id: Int8,
    /// 309 digits before the point.
    #[col(default = "1e308")]
    pub big: Float8,
    /// Near `f64::MAX`.
    #[col(default = "1.7e308")]
    pub near_max: Float8,
    /// 46 digits after the point: `real` stores it as `1e-45`.
    #[col(default = "1.5e-45")]
    pub tiny: Float4,
    /// `f32::MAX`, as an integer.
    #[col(default = "340282346638528859811704183484516925440")]
    pub max: Float4,
    /// The smallest `double precision` Postgres keeps.
    #[col(default = "2.5e-324")]
    pub least: Float8,
    /// A code padded to its length.
    #[col(sql = "char(3)", default = "'ab '")]
    pub code: Text,
    /// A scale that holds it, spelled `dec`.
    #[col(sql = "dec(12,2)", default = "1.0")]
    pub fee: Int8,
    /// An `f32` on `double precision`, both roundings `0.5`.
    #[col(sql = "double precision", default = "0.5")]
    pub half: Float4,
    /// The widened `f32` nearest `0.1`, as `double precision` holds it.
    #[col(sql = "float8", default = "0.10000000149011612")]
    pub tenth: Float4,
    /// `text` keeps trailing spaces.
    #[col(sql = "text", default = "'a  '")]
    pub note: Text,
    /// `json` keeps the text as written.
    #[col(sql = "json", default = r#"'{"b":1,  "a":2}'"#)]
    pub doc: Text,
    /// `jsonb` rewrites the text, so an `Option` field leaves it to the
    /// column.
    #[col(sql = "jsonb", default = r#"'{"b":1}'"#)]
    pub extra: Option<Text>,
    /// With no `sql`, the column `Text` maps to, `text`, keeps the text,
    /// so a type that takes it as written holds it (question 7).
    #[col(default = r"'\x41 '")]
    pub plain: Text,
    /// An `Option` field on the other float's column, both roundings
    /// `0.5` (S4-22).
    #[col(sql = "double precision", default = "0.5")]
    pub maybe_half: Option<Float4>,
}

fn main() {
    let e = Edges::new(Int8(1));
    assert_eq!(e.big, Float8(1e308));
    assert_eq!(e.near_max, Float8(1.7e308));
    assert_eq!(e.tiny, Float4(1.5e-45));
    assert_eq!(e.max, Float4(f32::MAX));
    assert_eq!(e.least, Float8(5e-324));
    assert_eq!(e.code, Text("ab ".into()));
    assert_eq!(e.fee, Int8(1));
    assert_eq!(e.half, Float4(0.5));
    assert_eq!(e.tenth, Float4(0.1));
    assert_eq!(e.note, Text("a  ".into()));
    assert_eq!(e.doc, Text(r#"{"b":1,  "a":2}"#.into()));
    assert_eq!(e.extra, None);
    assert_eq!(e.plain, Text(r"\x41 ".into()));
    assert_eq!(e.maybe_half, None);
    let t = Track::new(Int8(1));
    assert_eq!(t.opt, None);
    assert_eq!(t.on_real, None);
    assert_eq!(t.set, Meters(0.0));
}
