//! Step 04's models, as an app writes them, for `tests/models.rs` to run on
//! Postgres and the `ui` cases to compile against.
//!
//! Field types get their `SqlType` from the type steps (05 and 13); until
//! then these two newtypes carry one by hand, as any user type may.

use std::error::Error as StdError;

use bytes::BytesMut;
use morm::{PkValue, SqlType, model};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

type BoxError = Box<dyn StdError + Sync + Send>;

/// An `int8`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Int8(pub i64);

/// A `text`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text(pub String);

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Text(s.into())
    }
}

macro_rules! newtype {
    ($ty:ident, $inner:ty, $cast:literal, $carrier:ident, $list:ident $(, $also:literal)*) => {
        impl ToSql for $ty {
            fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
                self.0.to_sql(ty, out)
            }

            fn accepts(ty: &Type) -> bool {
                <$inner as ToSql>::accepts(ty)
            }

            to_sql_checked!();
        }

        impl<'a> FromSql<'a> for $ty {
            fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
                <$inner>::from_sql(ty, raw).map($ty)
            }

            fn accepts(ty: &Type) -> bool {
                <$inner as FromSql>::accepts(ty)
            }
        }

        impl SqlType for $ty {
            const CAST: &'static str = $cast;
            const CAST_LIST: &'static str = concat!($cast, "[]");
            const CARRIER: Type = Type::$carrier;
            const LIST_CARRIER: Type = Type::$list;
            const CARRIES: &'static [&'static str] = &[$cast $(, $also)*];
            const CARRIES_LIST: &'static [&'static str] = &[concat!($cast, "[]") $(, concat!($also, "[]"))*];
            const TEXT_FORM: bool = false;
            const READ_AS: &'static str = "";
            const READ_AS_LIST: &'static str = "";
        }

        impl PkValue for $ty {}

        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                self.0.serialize(s)
            }
        }
    };
}

/// A type with no `Default` and no numeric literal default, as
/// `morm::Timestamp` was before step 04's fix round (S4-2), for the `ui`
/// cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment(pub i64);

newtype!(Int8, i64, "int8", INT8, INT8_ARRAY, "numeric");
// A hand-written SqlType lists every column type it sits on (R-1208).
newtype!(
    Text, String, "text", TEXT, TEXT_ARRAY, "varchar", "bpchar", "json", "jsonb"
);
newtype!(Moment, i64, "int8", INT8, INT8_ARRAY);

/// A table named with a reserved word, a column too, and one of each kind
/// of column step 04 builds.
// covers: R-0119
#[model(table = "order", ordering = "-no, type", was = "orders")]
pub struct Purchase {
    #[col(pk, identity)]
    pub id: Int8,
    #[col(name = "type", sql = "varchar(20)", was = "kind")]
    pub type_: Text,
    pub no: Int8,
    pub note: Option<Text>,
    #[col(not_null, default = "'none'")]
    pub tag: Option<Text>,
    #[col(expr = "\"no\" * 2", sql = "int8")]
    pub twice: Int8,
    #[col(generated = "\"no\" + 1")]
    pub next: Int8,
    #[col(db_set, auto_now, default = "42")]
    pub stamp: Int8,
    #[col(deprecated)]
    pub old: Option<Text>,
}

/// A composite key, and a column whose name keeps its case.
#[model(table = "slot")]
pub struct Slot {
    #[col(pk)]
    pub order: Int8,
    #[col(pk)]
    pub no: Int8,
    #[col(name = "userID", keep_case)]
    pub user_id: Text,
}

/// No primary key.
#[model]
pub struct EventLog {
    pub at: Int8,
}

// A number type morm doesn't own takes a numeric literal default through
// the hidden `DefaultLiteral`, as step 13's `Decimal` and `Numeric` do
// (S4-1).
impl morm::__private::DefaultLiteral for Int8 {
    const BELOW_ZERO: u128 = <i64 as morm::__private::DefaultLiteral>::BELOW_ZERO;
    const ABOVE_ZERO: u128 = <i64 as morm::__private::DefaultLiteral>::ABOVE_ZERO;
    const DECIMAL: morm::__private::Digits = morm::__private::Digits::NONE;

    fn int(negative: bool, magnitude: u128) -> Self {
        Int8(<i64 as morm::__private::DefaultLiteral>::int(
            negative, magnitude,
        ))
    }

    fn decimal(text: &'static str) -> Self {
        Int8(<i64 as morm::__private::DefaultLiteral>::decimal(text))
    }
}

// `Text` stands in for `String` until step 05 gives `String` its `SqlType`,
// so it takes a quoted default as written through the hidden `DefaultText`,
// as `String` does (question 7).
impl morm::__private::DefaultText for Text {
    fn text(text: &'static str) -> Self {
        Text(<String as morm::__private::DefaultText>::text(text))
    }
}

/// A reusable set of columns.
// covers: R-0169
#[morm::columns]
pub struct Address {
    /// The city.
    pub city: Text,
    #[col(name = "zip", sql = "varchar(10)", was = "postcode")]
    pub code: Option<Text>,
    #[col(default = "1")]
    pub floor: Int8,
}

/// One set flattened twice, beside a column of the model's own, with a
/// numeric default on a type that isn't Rust's own.
// covers: R-0169, R-0367
#[model(table = "parcel")]
pub struct Parcel {
    #[col(pk, identity)]
    pub id: Int8,
    #[col(flatten)]
    pub shipping: Address,
    #[col(flatten)]
    pub billing: Address,
    #[col(default = "-5")]
    pub weight: Int8,
}

/// A set flattened under a prefix of its own, `dest`, that was `shipping`
/// before, beside text defaults Postgres stores as written (S4-12, S4-14).
// covers: R-0169, R-0185, R-0775
#[model(table = "shipment")]
pub struct Shipment {
    #[col(pk, identity)]
    pub id: Int8,
    #[col(flatten, name = "dest", was = "shipping")]
    pub to: Address,
    #[col(sql = "char(3)", default = "'ab '")]
    pub code: Text,
    #[col(sql = "character varying(5)", default = "'abc'")]
    pub note: Text,
}

/// A `real`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Float4(pub f32);

/// A `double precision`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Float8(pub f64);

newtype!(Float4, f32, "float4", FLOAT4, FLOAT4_ARRAY, "float8");
newtype!(Float8, f64, "float8", FLOAT8, FLOAT8_ARRAY, "float4");

// A float type morm doesn't own rounds a literal as its float does, so the
// check is by value (S4-11).
macro_rules! float_default_literal {
    ($($ty:ident($inner:ty)),*) => {$(
        impl morm::__private::DefaultLiteral for $ty {
            const BELOW_ZERO: u128 = <$inner as morm::__private::DefaultLiteral>::BELOW_ZERO;
            const ABOVE_ZERO: u128 = <$inner as morm::__private::DefaultLiteral>::ABOVE_ZERO;
            const DECIMAL: morm::__private::Digits =
                <$inner as morm::__private::DefaultLiteral>::DECIMAL;
            const ROUNDS: morm::__private::Rounds =
                <$inner as morm::__private::DefaultLiteral>::ROUNDS;

            fn int(negative: bool, magnitude: u128) -> Self {
                $ty(<$inner as morm::__private::DefaultLiteral>::int(negative, magnitude))
            }

            fn decimal(text: &'static str) -> Self {
                $ty(<$inner as morm::__private::DefaultLiteral>::decimal(text))
            }
        }
    )*};
}

float_default_literal!(Float4(f32), Float8(f64));
