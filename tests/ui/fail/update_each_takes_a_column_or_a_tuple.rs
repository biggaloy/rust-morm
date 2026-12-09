// Step 03, owner decision "Step 03's questions 10 to 12" (11): update_each
// takes one column or a tuple, as .update_only takes a tuple. Every column is
// its own type, so an array of two doesn't compile, and an array of one is
// refused with the tuple message, so the array form never seems to work.
use morm::Conn;
use morm_tests::contracts::Order;

fn calls<C: Conn>(conn: &C, rows: &[Order]) {
    let _ = conn.update_each::<Order>(rows, &[Order::F.note]);
    let _ = conn.update_each::<Order>(rows, [Order::F.code]);
}

fn main() {
    let _ = calls::<morm::Db>;
}
