// covers: R-0924, R-0923
// `F`'s columns carry capability markers the query API checks (R-0924): on a
// model, a `generated` column can't be written with `set_expr`, and an
// `expr` column, computed in SELECT and never stored, can't be filtered on
// with `.by()` or written. A stored column takes both.
use bytes::BytesMut;
use morm::{Changes, Condition, Fits, PkValue, SqlType, model};
use tokio_postgres::types::{FromSql, IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

/// An `int8` with every trait a field and a `.by()` value need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Qty(i64);

impl serde::Serialize for Qty {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(self.0)
    }
}

impl PkValue for Qty {}

impl SqlType for Qty {
    const CAST: &'static str = "int8";
    const CAST_LIST: &'static str = "int8[]";
    const CARRIER: Type = Type::INT8;
    const LIST_CARRIER: Type = Type::INT8_ARRAY;
    const CARRIES: &'static [&'static str] = &["int8"];
    const CARRIES_LIST: &'static [&'static str] = &["int8[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl<'a> FromSql<'a> for Qty {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, BoxError> {
        i64::from_sql(ty, raw).map(Qty)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::INT8
    }
}

impl Fits<Qty> for Qty {
    fn encode(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, BoxError> {
        out.extend_from_slice(&self.0.to_be_bytes());
        Ok(IsNull::No)
    }
}

#[model]
pub struct Stock {
    #[col(pk)]
    pub qty: Qty,
    #[col(generated = "qty * 2")]
    pub doubled: Qty,
    #[col(expr = "qty + 1", sql = "int8")]
    pub next: Qty,
}

fn main() {
    let mut changes = Changes::<Stock>::new();
    changes.set_expr(Stock::F.qty);
    let _ = Condition::<Stock>::new().by(Stock::F.qty, Qty(1));
    changes.set_expr(Stock::F.doubled);
    changes.set_expr(Stock::F.next);
    let _ = Condition::<Stock>::new().by(Stock::F.next, Qty(1));
}
