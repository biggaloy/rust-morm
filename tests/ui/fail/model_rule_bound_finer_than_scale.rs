// covers: R-0292, R-0302
// A `min` or `max` finer than a `numeric(p, s)` column's scale is refused
// (S9-14): Postgres rounds a value at the bound to the scale, past the
// bound. Under a negative scale, the column keeps only multiples of
// `10^-s`. A bound the scale keeps compiles.
use morm::model;

#[model]
pub struct Scaled {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(5,1)", max = 0.25, db_check)]
    pub tenths: Option<f64>,
    #[col(sql = "numeric(5,-1)", max = 5.0, db_check)]
    pub tens: Option<f64>,
    #[col(sql = "numeric(5,1)", min = 0.2, max = 9.9, db_check)]
    pub kept: f64,
    #[col(sql = "numeric(5,-1)", max = 50.0)]
    pub kept_tens: f64,
}

fn main() {}
