// Step 03, proofs 3 and 5: masks and hook overrides are typed by their model,
// and a model with no primary key isn't HasPk.
use morm::{HasPk, Hooks, Mask, Overrides};
use morm_tests::contracts::{Event, Line, Order};

fn by_key<M: HasPk>() {}

fn main() {
    let _: Mask<Line> = Mask::<Order>::EMPTY;
    let _: Overrides<Line> = Order::OVERRIDES;
    by_key::<Event>();
}
