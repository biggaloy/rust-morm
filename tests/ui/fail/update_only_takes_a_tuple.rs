// Step 03, owner decision "Step 03's API questions" (6): .update_only takes a
// tuple of columns. Every column is its own type, so an array of two doesn't
// compile, and an array of one, or a bare column, is refused with the same
// message, so the array form never seems to work.
use morm::Conn;
use morm_tests::contracts::Order;

fn calls<C: Conn>(conn: &C, row: &mut Order) {
    let _ = conn.upsert(row, Order::F.code).update_only(&[Order::F.note]);
    let _ = conn.upsert(row, Order::F.code).update_only(Order::F.note);
}

fn main() {
    let _ = calls::<morm::Db>;
}
