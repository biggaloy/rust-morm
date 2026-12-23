// covers: R-1299, R-0424
// Step 13: a literal `default` or bound with more digits after the point than
// the column's scale is refused for `Decimal` and `morm::Numeric` alike,
// since Postgres would store it rounded.
use morm::{Decimal, Numeric, model};

#[model]
pub struct Price {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(12,2)", default = "1.005")]
    pub price: Decimal,
}

#[model]
pub struct Total {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(40,2)", max = 1.005)]
    pub total: Numeric,
}

fn main() {}
