// Step 03, owner decision "Step 03's questions 10 to 12" (12): a list inside
// get_where's or delete_where's comp is passed as morm::List(&ids). A bare
// list fits a field only element by element, so it isn't a comp value, and a
// list of values can't be mistaken for an array value.
use morm::Conn;
use morm_tests::contracts::{Line, Order};

fn calls<C: Conn>(conn: &C, ids: &Vec<i32>) {
    let _ = conn.get_where(Order::F.id, "<> ALL($1)", &[ids]);
    let _ = conn.delete_where(Line::F.line, "= ANY($1)", &[&0_i32, ids]);
}

fn main() {
    let _ = calls::<morm::Db>;
}
