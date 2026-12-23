// covers: R-0367, R-0775, R-0161
// With no `sql`, a quoted default that `Default` and `new` hold needs the
// column the field's type maps to to keep text as written: `text`,
// `citext`, `json`, `varchar` or `bpchar` (question 7 (a)). `Code` stands
// in for a text type that maps to another column: it takes a quoted default
// through the hidden `DefaultText`, but maps to `jsonb`, which rewrites the
// text (on Postgres 18.6 and 17.11, `jsonb default '{"b":1,  "a":2}'`
// stores `{"a": 2, "b": 1}`), so the assertion on its inferred cast refuses
// it. With `sql`, or on an `Option` or `db_set` field, it isn't checked.
use std::error::Error;

use bytes::BytesMut;
use morm::model;
use morm_tests::models::{Int8, Text};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

#[derive(Debug, Default)]
pub struct Code(pub String);

impl morm::__private::DefaultText for Code {
    fn text(text: &'static str) -> Self {
        Code(text.to_owned())
    }
}

impl ToSql for Code {
    fn to_sql(&self, _: &Type, _: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
        Ok(IsNull::Yes)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Code {
    fn from_sql(_: &Type, _: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        Err("a stand-in".into())
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

impl morm::SqlType for Code {
    const CAST: &'static str = "jsonb";
    const CAST_LIST: &'static str = "jsonb[]";
    const CARRIER: Type = Type::JSONB;
    const LIST_CARRIER: Type = Type::JSONB_ARRAY;
    const CARRIES: &'static [&'static str] = &["jsonb", "json"];
    const CARRIES_LIST: &'static [&'static str] = &["jsonb[]", "json[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl serde::Serialize for Code {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

#[model]
pub struct Inferred {
    #[col(pk)]
    pub id: Int8,
    #[col(default = r#"'{"b":1,  "a":2}'"#)]
    pub doc: Code,
    // Inferred `text` keeps it.
    #[col(default = "'a  '")]
    pub note: Text,
    // With `sql`, on a type that keeps text, it's read.
    #[col(sql = "json", default = "'{}'")]
    pub raw: Code,
    // The column fills these.
    #[col(default = "'{}'")]
    pub extra: Option<Code>,
    #[col(db_set, default = "'{}'")]
    pub set: Code,
}

fn main() {}
