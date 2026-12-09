// Step 03: the entry points' frozen bounds. A model with no primary key has no
// call by key; update_each writes only columns that take .set(); an upsert
// targets only a unique key; and a key value must fit the key's field.
use morm::Conn;
use morm_tests::contracts::{Event, Id, Order};

fn calls<C: Conn>(conn: &C, rows: &[Order], mut event: Event) {
    let _ = conn.update::<Event>(Id(1));
    let _ = conn.delete::<Event>(Id(1));
    let _ = conn.update_each::<Order>(rows, Order::F.id);
    let _ = conn.upsert(&mut event, Event::F.code);
    let _ = conn.delete::<Order>("one");
}

fn main() {
    let _ = calls::<morm::Db>;
}
