// Step 03, owner decision "Step 03's API questions" (5): a builder isn't a
// future and has no IntoFuture, so it isn't awaited directly; it ends in a
// method that returns one, such as .run() or .fetch(), and nothing is boxed.
use morm::Conn;
use morm_tests::contracts::{Id, Line, Order};

async fn calls<C: Conn>(conn: &C, one: &mut Line, rows: &[Order]) -> morm::Result<()> {
    conn.insert(one).await?;
    conn.delete::<Order>(Id(1)).await?;
    conn.update_each::<Order>(rows, Order::F.note).await?;
    conn.get_all_by(Order::F.code, "a").await?;
    Ok(())
}

fn main() {
    let _ = calls::<morm::Db>;
}
