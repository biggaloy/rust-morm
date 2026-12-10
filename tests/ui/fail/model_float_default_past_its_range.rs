// covers: R-0367, R-0775, R-0161
// A float takes a literal default by its value, as Postgres's `real` and
// `double precision` do (S4-11): one past the float's range, which it would
// make infinite, or so small it would be zero, is a compile error at the
// `default`. Postgres 18.6 and 17.11 refuse each of these as out of range.
use morm::model;
use morm_tests::models::{Float4, Float8, Int8};

#[model]
pub struct Readings {
    #[col(pk)]
    pub id: Int8,
    #[col(default = "340282356779733661637539395458142568448")]
    pub infinite: Float4,
    #[col(default = "-1e39")]
    pub below: Float4,
    #[col(default = "1e-46")]
    pub zero: Float4,
    #[col(default = "1.8e308")]
    pub past_f64: Float8,
    #[col(default = "2.4e-324")]
    pub zero_f64: Float8,
}

fn main() {}
