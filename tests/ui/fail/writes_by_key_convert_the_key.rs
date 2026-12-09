// Step 03, owner decision "Step 03's S3-2": a write by key (update, delete,
// delete_ids) takes a value that fits the key and converts into the key type
// with Into, element by element for a composite key, so the update and delete
// hooks always get the model's own key type. A morm::List fits the key, but
// converts into nothing, so it doesn't compile here (owner decision, "Step
// 03's question 13"); nor does Changes::set given a value that doesn't
// convert into the field's type.
use morm::{Changes, Conn, List};
use morm_tests::contracts::{Code, Id, Line, Order};

fn calls<C: Conn>(conn: &C, ids: &Vec<i32>, codes: &[Code]) {
    let _ = conn.update::<Order>(List(ids));
    let _ = conn.delete::<Order>(List(ids));
    let _ = conn.delete_ids::<Order>(&[List(ids)]);
    let _ = conn.update::<Line>((Id(1), List(ids)));
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, List(codes));
}

fn main() {
    let _ = calls::<morm::Db>;
}
