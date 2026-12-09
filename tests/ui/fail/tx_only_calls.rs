// Step 03: get_for_update, lock and advisory_lock exist only on tx, so on db,
// or on a hook's `&impl Conn`, which may be db, each is a compile error.
use morm::{Conn, Db};
use morm_tests::contracts::{Id, Order};

fn on_db(db: &Db) {
    let _ = db.get_for_update::<Order>(Id(1));
    let _ = db.lock::<Order>(&[Id(1)]);
    let _ = db.advisory_lock(&["billing"]);
}

fn on_any_conn<C: Conn>(conn: &C) {
    let _ = conn.get_for_update::<Order>(Id(1));
    let _ = conn.advisory_lock(&["billing"]);
}

fn main() {
    let _ = on_db;
    let _ = on_any_conn::<Db>;
}
