// Step 03, owner decision "Step 03's questions 10 to 12" (10): opening a pool
// and holding a connection are plain async fns with no options, so their
// futures take no .min(), .max(), .recycle_when() or .on_connect(); with
// options, Db::options() and db.hold_options() start a builder that isn't a
// future and ends in the verb itself, so nothing is boxed.
use morm::Db;

async fn calls(db: &Db, url: &str) -> morm::Result<()> {
    let _ = Db::connect_to(url).min(10).max(90).await?;
    let _ = Db::connect().recycle_when(|_| false).await?;
    let _ = Db::connect_as("jobs").max(4).await?;
    let _ = db.hold().on_connect(|_| ()).await?;
    let _ = Db::options().await?;
    let _ = db.hold_options().await?;
    Ok(())
}

fn main() {
    let _ = calls;
}
