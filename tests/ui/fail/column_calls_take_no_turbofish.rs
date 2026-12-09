// Step 03, owner decision "Step 03's API questions" (4): a call that takes a
// column takes its model from the column, so it has no turbofish.
use morm::Conn;
use morm_tests::contracts::Order;

fn calls<C: Conn>(conn: &C) {
    let _ = conn.get_by::<Order>(Order::F.code, "a");
    let _ = conn.delete_where::<Order>(Order::F.id, "< $1", &[&5_i32]);
}

fn main() {
    let _ = calls::<morm::Db>;
}
