// covers: T-0031, R-0425, R-0771, R-0422, R-0035
// Step 13: `Decimal` on a `numeric` whose precision or scale is past its 28
// digits (a negative scale's digits counted with the precision's), and a
// float on `numeric`, are compile errors naming the field.
use morm::{Decimal, model};

#[model]
pub struct Ledger {
    #[col(pk)]
    pub id: i64,
    // Precision past 28.
    #[col(sql = "numeric(40,2)")]
    pub total: Decimal,
    // Scale past 28.
    #[col(sql = "numeric(30,29)")]
    pub rate: Option<Decimal>,
    // S13-3: a negative scale holds 28 + 5 digits before the point.
    #[col(sql = "numeric(28,-5)")]
    pub big: Decimal,
    #[col(sql = "numeric(25, -4)[]")]
    pub bigs: Vec<Decimal>,
    // Floats can't hold decimal fractions exactly.
    #[col(sql = "numeric(12,2)")]
    pub price: f64,
    #[col(sql = "numeric")]
    pub weight: f32,
}

fn main() {}
