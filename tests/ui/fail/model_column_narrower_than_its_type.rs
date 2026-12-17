// covers: T-0023, R-0201, R-0763, R-0199
// A column must hold the whole Rust type: an explicit `sql` can only widen.
// Each narrower column is a compile error naming the field, through a type
// alias too; an integer type on a column that isn't an integer one is
// refused as well, and so is one on a `numeric` with a scale above 0, which
// stores fractions (S5-1). A list field needs an array `sql`, and a single
// value one that isn't (S5-2). A `char` sits only on `text`, `varchar` or a
// one-character `bpchar` (S5-3). A non-`u128` on `uuid` is told why, not
// that the column is narrower (S5-6).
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
    #[col(sql = "decimal(5, 1)[]")]
    pub scaled_list: Vec<u8>,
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
    #[col(sql = "int4[]")]
    pub scalar_on_list: u16,
    #[col(sql = "int4")]
    pub list_on_scalar: Vec<u16>,
    #[col(sql = "int2")]
    pub bytes_on_a_number: Vec<u8>,
    #[col(sql = "int4")]
    pub letter_on_int: char,
    #[col(sql = "char(2)")]
    pub letter_padded: char,
    #[col(sql = "bpchar")]
    pub letter_unbounded: char,
    #[col(sql = "citext")]
    pub letter_citext: Option<char>,
    #[col(sql = "text[]")]
    pub letter_on_list: char,
    #[col(sql = "text")]
    pub letters_on_text: Vec<char>,
}

fn main() {}
