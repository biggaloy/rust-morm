// covers: R-0398, R-0390, T-0035
// Step 15: a view's Ref holds only what the view reads: a field it hides,
// write-only in it, isn't there, and a read String is a borrowed &str.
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

async fn read<C: Conn>(c: &C) -> morm::Result<()> {
    let rows = c.select::<MOut>().filter().all().fetch_ref().await?;
    let r = rows.get(0).unwrap()?;
    let _ = r.token;
    let _: String = r.name;
    Ok(())
}

fn main() {
    let _ = read::<morm::Db>;
}
