// Step 12 (R-0690): release takes the held connection by value, so using it
// afterwards is a compile error, by either form of release.
// covers: R-0690, R-0692
use morm::{Conn, Db};

async fn calls(db: &Db) -> morm::Result<()> {
    let held = db.hold().await?;
    held.release().await;
    let _ = held.tx();

    let held = db.hold().await?;
    db.release(held).await;
    held.listen("orders").await?;
    Ok(())
}

fn main() {
    let _ = calls;
}
