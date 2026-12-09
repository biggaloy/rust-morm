// Step 03, proof 8: a column with no unique key isn't a conflict target, and
// the error says so.
use morm_tests::contracts::{Order, conflict};

fn main() {
    let _ = conflict::<Order, _>(Order::F.note);
}
