// Step 12 (R-0700): a held connection discarded straight away warns, through
// #[must_use], since dropping it closes it at once. Denied here, so the
// warning shows as an error.
// covers: R-0700
#![deny(unused_must_use)]

use morm::Db;

async fn calls(db: &Db) -> morm::Result<()> {
    db.hold().await?;
    db.hold_options().hold().await?;
    Ok(())
}

fn main() {
    let _ = calls;
}
