// Step 03, owner decision "Step 03's API questions" (8): a per-transaction
// limit takes a Duration, so a typo is a compile error, never a string read
// at run time.
use morm::{Db, Tx};

async fn calls(db: &Db, tx: &Tx) {
    let _ = db.lock_timeout("30s");
    let _ = db.retry(1).transaction_timeout("5m");
    let _ = tx.statement_timeout("1s").await;
}

fn main() {
    let _ = calls;
}
