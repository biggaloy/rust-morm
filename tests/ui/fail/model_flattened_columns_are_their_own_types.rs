// covers: R-0169, T-0336, R-0216
// Each flattened column in `F` has a marker type of its own (proof 8), so
// one embedding's column can't stand in for another's, though both come from
// one set and hold one Rust type.
use morm::model;
use morm_tests::models::{Address, Int8};

#[model]
pub struct Order {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten)]
    pub shipping: Address,
    #[col(flatten)]
    pub billing: Address,
}

fn same<C>(_: C, _: C) {}

fn main() {
    same(Order::F.shipping.city, Order::F.billing.city);
}
