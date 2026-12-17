// covers: T-0237, R-1131
// `identity` needs a `smallint`, `integer` or `bigint` column, the three
// types Postgres allows identity on: on a `u64` field, which maps to
// `numeric(20,0)`, and on an `sql` of `numeric(20,0)`, `text` or `uuid`, each
// fails naming the field and the three types. `ui/pass/model_types.rs` has
// the ones that compile.
use morm::model;

#[model]
pub struct Unsigned {
    #[col(pk, identity)]
    pub id: u64,
}

#[model]
pub struct Numeric {
    #[col(pk, identity, sql = "numeric(20,0)")]
    pub id: i64,
}

#[model]
pub struct Text {
    #[col(pk, identity, sql = "text")]
    pub id: String,
}

#[model]
pub struct Uuid {
    #[col(pk, identity, sql = "uuid")]
    pub id: u128,
}

fn main() {}
