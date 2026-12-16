// covers: T-0023, R-0201, R-0763
// A column must hold the whole Rust type: an explicit `sql` can only widen.
// Each narrower column is a compile error naming the field, through a type
// alias too; an integer type on a column that isn't an integer one is
// refused as well.
use morm::model;

type Big = u64;

#[model(no_default)]
pub struct Narrow {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "bigint")]
    pub huge: u64,
    #[col(sql = "integer")]
    pub wide: i64,
    #[col(sql = "smallint")]
    pub port: u16,
    #[col(sql = "int4")]
    pub count: u32,
    #[col(sql = "numeric(19, 0)")]
    pub almost: u64,
    #[col(sql = "numeric(39, 2)")]
    pub scaled: i128,
    #[col(sql = "numeric(10, -2)")]
    pub rounded: i32,
    #[col(sql = "int8")]
    pub aliased: Big,
    #[col(sql = "smallint[]")]
    pub list: Vec<i32>,
    #[col(sql = "uuid")]
    pub not_u128: u64,
    #[col(sql = "text")]
    pub not_int: i32,
}

fn main() {}
