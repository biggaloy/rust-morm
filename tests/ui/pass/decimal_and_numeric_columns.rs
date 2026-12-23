// covers: R-0422, R-0426, R-0420, R-0421, R-0052, R-1299
//! Step 13: `Decimal` on a `numeric` it holds compiles, and so does `Decimal`
//! on unbounded `numeric`, which existing tables have, a value that doesn't
//! fit failing on read; `morm::Numeric` sits on any `numeric`. A literal
//! default and `min` and `max` take a `Decimal` and a `Numeric` exactly.
#![deny(warnings, missing_docs)]

use morm::{Decimal, Numeric, model};

/// The model R-0422 shows.
#[model]
pub struct Invoice {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// Fits, so checked at compile time.
    #[col(sql = "numeric(12,2)", default = "0", min = 0, max = 9999999999.99)]
    pub price: Decimal,
    /// Too large for `Decimal`.
    #[col(sql = "numeric(40,2)", default = "1.50", min = -1.5)]
    pub total: Numeric,
    /// Unbounded, as an existing table has it.
    #[col(sql = "numeric")]
    pub legacy: Decimal,
    /// Every value, `NaN` included.
    #[col(sql = "numeric")]
    pub any: Option<Numeric>,
    /// Exactly 28 digits.
    #[col(sql = "numeric(28,28)")]
    pub fraction: Decimal,
    /// A negative scale: 23 + 5 = 28 digits, all before the point.
    #[col(sql = "numeric(23,-5)")]
    pub rounded: Decimal,
    /// A list of them.
    #[col(sql = "numeric(10,4)[]")]
    pub rates: Vec<Decimal>,
}

fn main() {
    let i = Invoice::default();
    assert_eq!(i.price, Decimal::ZERO);
    // Equal as Postgres compares them, whatever the display scale.
    assert_eq!(i.total, "1.50".parse::<Numeric>().unwrap());
}
