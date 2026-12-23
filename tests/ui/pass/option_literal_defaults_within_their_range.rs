// covers: R-0367
// Step 06's open question (a): an integer literal default on an `Option`
// field or a `db_set` one at each bound of its type's range compiles, in
// each form Postgres reads as an integer, and so does a fraction, which
// Postgres rounds, and any integer on a numeric or float column wider than
// the field's type, or on a type morm doesn't know.
use morm::model;

type OptS = Option<i16>;

#[model]
pub struct Ranges {
    #[col(pk)]
    pub id: i64,
    #[col(default = "-32768")]
    pub a1: Option<i16>,
    #[col(default = "32767")]
    pub a2: Option<i16>,
    #[col(default = "-2147483648")]
    pub b1: Option<i32>,
    #[col(default = "2147483647")]
    pub b2: Option<i32>,
    #[col(default = "1e9")]
    pub b3: Option<i32>,
    #[col(default = "-9223372036854775808")]
    pub c1: Option<i64>,
    #[col(default = "9223372036854775807")]
    pub c2: Option<i64>,
    #[col(default = "0")]
    pub d1: Option<u8>,
    #[col(default = "255")]
    pub d2: Option<u8>,
    #[col(default = "65535")]
    pub e1: Option<u16>,
    #[col(default = "4294967295")]
    pub f1: Option<u32>,
    #[col(default = "18446744073709551615")]
    pub g1: Option<u64>,
    #[col(default = "-128")]
    pub h1: Option<i8>,
    #[col(default = "127")]
    pub h2: Option<i8>,
    #[col(db_set, default = "-32768")]
    pub i1: i16,
    #[col(db_set, default = "32767")]
    pub i2: i16,
    #[col(default = "32767")]
    pub j1: OptS,
    #[col(default = "1.5")]
    pub k1: Option<i16>,
    #[col(default = "1e10")]
    pub l1: Option<f64>,
    #[col(default = "100000", sql = "my_int_d")]
    pub m1: Option<i16>,
    #[col(default = "1")]
    pub n1: Option<std::num::NonZeroI32>,
}

fn main() {}
