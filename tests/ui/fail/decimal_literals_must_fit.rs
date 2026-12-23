// covers: R-1299
// Step 13: a literal `default` or bound `Decimal` can't hold exactly, past
// its 28 significant digits, is a compile error at it, as it is for Rust's
// own number types (`decimal_literals_past_the_scale.rs` has the scale).
use morm::{Decimal, model};

#[model]
pub struct Literals {
    #[col(pk)]
    pub id: i64,
    // 30 significant digits.
    #[col(sql = "numeric", default = "1.23456789012345678901234567891")]
    pub long: Decimal,
    #[col(sql = "numeric", min = 1.23456789012345678901234567891)]
    pub bound: Decimal,
}

fn main() {}
