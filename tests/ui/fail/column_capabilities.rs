// Step 03, proof 8: a column whose marker lacks a capability refuses the call
// that needs it: `Order.id` can't be set, `Event.order` can't be filtered on.
use morm::{Changes, Condition};
use morm_tests::contracts::{Event, Id, Order};

fn main() {
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.id, Id(1));
    changes.set_expr(Order::F.code);
    let _ = Condition::<Event>::new().by(Event::F.order, Id(1));
}
