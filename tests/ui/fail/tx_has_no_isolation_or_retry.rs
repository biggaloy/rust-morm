// Step 03, DH5: tx has no isolation(..) or retry(n), because the isolation
// level is fixed before a transaction's first query and a savepoint can't
// recover from 40001 or 40P01.
use morm::{Isolation, Tx};

fn inside(tx: &Tx) {
    let _ = tx.isolation(Isolation::Serializable);
    let _ = tx.retry(3);
}

fn main() {
    let _ = inside;
}
