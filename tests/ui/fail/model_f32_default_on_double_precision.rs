// covers: R-0367, R-0775, R-0161
// An `f32` field may sit on a `double precision` column (R-1213), where
// Postgres rounds a literal default to the nearest `f64`, so a literal
// whose nearest `f32`, widened, isn't its nearest `f64` is a compile error
// at the `default` (S4-17). On Postgres 18.6 and 17.11, `float8 default
// 0.1` stores 0.1, which isn't `0.1::real::float8`, and `float8 default
// 16777217` stores 16777217, where an `f32` holds 16777216. The check runs
// on every field with a literal default, as the scale and length checks do,
// an `Option` or `db_set` one too (S4-22); where the range check doesn't
// run, a literal past `f32`'s range is refused here as well.
use morm::model;
use morm_tests::models::{Float4, Float8, Int8};

#[model]
pub struct Gauges {
    #[col(pk)]
    pub id: Int8,
    #[col(sql = "double precision", default = "0.1")]
    pub tenth: Float4,
    #[col(sql = "float8", default = "16777217")]
    pub big: Float4,
    #[col(sql = "float(53)", default = "0.3")]
    pub third: Float4,
    #[col(sql = "double precision", default = "0.1")]
    pub maybe: Option<Float4>,
    #[col(sql = "double precision", not_null, default = "0.1")]
    pub filled: Option<Float4>,
    #[col(sql = "float8", db_set, default = "0.1")]
    pub set: Float4,
    #[col(sql = "float8", default = "1e39")]
    pub huge: Option<Float4>,
    #[col(sql = "real", default = "1e39")]
    pub past_real: Option<Float8>,
}

fn main() {}
