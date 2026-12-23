// covers: R-0186, R-0422
// Step 13: `Decimal` and `morm::Numeric` need their precision stated in an
// explicit `sql`; with none, each is a compile error naming the field.
use morm::{Decimal, Numeric, model};

#[model]
pub struct Bare {
    #[col(pk)]
    pub id: i64,
    pub price: Decimal,
    pub total: Option<Numeric>,
}

fn main() {}
