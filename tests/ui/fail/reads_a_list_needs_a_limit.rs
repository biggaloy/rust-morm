// covers: T-0009, R-0752, R-0394
// Step 15: a list needs .limit(n), .all() or stream(), so a list with no
// limit doesn't compile.
use morm::{Conn, model};

#[model(table = "p")]
pub struct P {
    #[col(pk)]
    pub id: i64,
    pub vendor_id: i64,
}

async fn calls<C: Conn>(c: &C) -> morm::Result<()> {
    c.select::<P>().filter().fetch().await?;
    c.select::<P>().filter_cols((P::F.id,)).fetch_ref().await?;
    c.select::<P>().filter().by(P::F.vendor_id, &7).fetch_json().await?;
    c.get_all_by(P::F.vendor_id, &7).fetch().await?;
    Ok(())
}

fn main() {
    let _ = calls::<morm::Db>;
}
