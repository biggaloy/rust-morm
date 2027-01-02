// covers: R-0398, T-0035
// Step 15: a view's Ref, from fetch_ref, borrows its strings from the rows
// it came from, as a model's does, so it can't outlive them.
use morm::{Conn, model};

#[model(table = "m")]
#[view(pub MOut, read_hide = "token")]
pub struct M {
    #[col(pk)]
    pub id: i64,
    pub name: String,
    #[col(secret)]
    pub token: String,
}

async fn kept<C: Conn>(c: &C) -> morm::Result<&'static str> {
    let rows = c.select::<MOut>().filter().all().fetch_ref().await?;
    let r: MOutRef<'_> = rows.get(0).unwrap()?;
    Ok(r.name)
}

fn main() {
    let _ = kept::<morm::Db>;
}
