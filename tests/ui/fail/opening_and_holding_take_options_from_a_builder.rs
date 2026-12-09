// Step 03, owner decisions on questions 10 and 14: with no options, opening a
// pool is a plain async fn and holding one a #[track_caller] fn returning the
// future, taking no .min(), .max(), .recycle_when() or .on_connect(); with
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
