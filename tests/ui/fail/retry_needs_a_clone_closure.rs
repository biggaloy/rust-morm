// Step 03, proof 4 (DA): with .retry(n), a closure that mutates a capture
// holds a &mut, which isn't Clone, so it doesn't compile.
use morm::{Db, Isolation, Tx};

async fn retried(db: &Db) -> morm::Result<()> {
    let mut log = String::new();
    db.isolation(Isolation::Serializable)
        .retry(3)
        .transaction(async |_tx: &Tx| {
            log.push('x');
            Ok(())
        })
        .await
}

fn main() {
    let _ = retried;
}
