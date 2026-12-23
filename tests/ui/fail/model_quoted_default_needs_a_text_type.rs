// covers: R-0367, R-0775, R-0161
// A quoted default is text the field holds exactly as written, so it reaches
// the field through the hidden `DefaultText`, which only morm's text types
// implement (question 7 (a)). `serde_json::Value` and `Vec<u8>` don't,
// though each has `From<&str>`: `Value::from("{}")` is a JSON string where a
// `jsonb` or `json` column's default '{}' is an empty object, and
// `Vec::<u8>::from(r"\x41")` is four bytes where `bytea default '\x41'`
// stores one, as Postgres 18.6 and 17.11 do (review S4-21).
//
// Until steps 05 and 13 give `Vec<u8>` and `Value` their `SqlType`, `Blob`
// and `Json` stand in for them in the models: each maps to its type's column
// and converts from `&str` as it does. The calls in `main` check the real
// types.
use std::error::Error;

use bytes::BytesMut;
use morm::model;
use morm_tests::models::Int8;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

macro_rules! stand_in {
    ($ty:ident($inner:ty), $cast:literal, $carrier:ident, $list:ident $(, $also:literal)*) => {
        #[derive(Debug, Default)]
        pub struct $ty(pub $inner);

        impl From<&str> for $ty {
            fn from(s: &str) -> Self {
                $ty(<$inner>::from(s))
            }
        }

        impl ToSql for $ty {
            fn to_sql(&self, _: &Type, _: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
                Ok(IsNull::Yes)
            }

            fn accepts(_: &Type) -> bool {
                true
            }

            to_sql_checked!();
        }

        impl<'a> FromSql<'a> for $ty {
            fn from_sql(_: &Type, _: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
                Err("a stand-in".into())
            }

            fn accepts(_: &Type) -> bool {
                true
            }
        }

        impl morm::SqlType for $ty {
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

        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                self.0.serialize(s)
            }
        }
    };
}

stand_in!(Blob(Vec<u8>), "bytea", BYTEA, BYTEA_ARRAY);
stand_in!(Json(serde_json::Value), "jsonb", JSONB, JSONB_ARRAY, "json");

#[model]
pub struct Quoted {
    #[col(pk)]
    pub id: Int8,
    // The review's case: inferred `bytea`.
    #[col(default = r"'\x41'")]
    pub data: Blob,
    // Inferred `jsonb`.
    #[col(default = "'{}'")]
    pub attrs: Json,
    // `json` keeps the text, but `Value` doesn't hold it as text.
    #[col(sql = "json", default = "'{}'")]
    pub doc: Json,
    // The ways out compile: the column fills the field.
    #[col(not_null, default = "'{}'")]
    pub extra: Option<Json>,
    #[col(db_set, default = r"'\x41'")]
    pub tag: Blob,
}

fn takes_a_quoted_default<T: morm::__private::DefaultText>() {}

fn main() {
    takes_a_quoted_default::<Vec<u8>>();
    takes_a_quoted_default::<serde_json::Value>();
}
