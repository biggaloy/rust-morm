//! A hand-written `SqlType` read in binary, with no text form
//! (`READ_AS = ""`), as for an extension's type such as PostGIS's
//! `geometry`: here the enum `mood`, whose binary form is its label. A
//! column of it reaches the driver as that type, so the driver looks it up
//! (S15-14).

use bytes::BytesMut;
use morm::{Fits, SqlType};
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

/// The SQL that makes the type: an enum of three labels.
pub const MOOD_SQL: &str = "CREATE TYPE mood AS ENUM ('calm', 'glad', 'cross');";

/// One label of `mood`, read in binary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mood(pub String);

impl serde::Serialize for Mood {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'a> FromSql<'a> for Mood {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        Ok(Mood(std::str::from_utf8(raw)?.to_owned()))
    }

    fn accepts(ty: &Type) -> bool {
        ty.name() == "mood"
    }
}

impl ToSql for Mood {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        self.0.to_sql(ty, out)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TEXT
    }

    tokio_postgres::types::to_sql_checked!();
}

impl SqlType for Mood {
    const CAST: &'static str = "mood";
    const CAST_LIST: &'static str = "mood[]";
    const CARRIER: Type = Type::TEXT;
    const LIST_CARRIER: Type = Type::TEXT_ARRAY;
    const CARRIES: &'static [&'static str] = &["mood"];
    const CARRIES_LIST: &'static [&'static str] = &["mood[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl Fits<Mood> for Mood {
    fn encode(&self, carrier: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        self.to_sql_checked(carrier, out)
    }
}

morm::field_value!(Mood);

/// A table of `rows` rows with a `mood` column and a column of a second
/// enum, `never`, that no model reads, so nothing ever looked it up.
pub fn big_table(rows: u32) -> String {
    format!(
        "{MOOD_SQL}
         CREATE TYPE never AS ENUM ('x', 'y');
         CREATE TABLE big (id int8 PRIMARY KEY, mood mood NOT NULL, never never NOT NULL);
         INSERT INTO big SELECT i, (ARRAY['calm', 'glad', 'cross'])[1 + i % 3]::mood,
             (ARRAY['x', 'y'])[1 + i % 2]::never FROM generate_series(1, {rows}) i;"
    )
}

/// How long a read gets before the test calls it hung.
pub const BOUND: std::time::Duration = std::time::Duration::from_secs(60);
