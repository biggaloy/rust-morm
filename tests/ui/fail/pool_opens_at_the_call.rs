// Step 03, owner decision "Step 03's API questions" (7): db.pool(name) is an
// async fn returning Result<Db>, so the pool opens and its settings are
// checked at the call; it isn't a handle to query on straight away.
use morm::{Conn, Db};
use morm_tests::contracts::Order;

fn calls(db: &Db) {
    let _ = db.pool("replica").select::<Order>();
}

fn main() {
    let _ = calls;
}
