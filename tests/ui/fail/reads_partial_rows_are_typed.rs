// covers: R-0389, R-0390, R-0392
// Step 15: filter_cols's rows are tuples of the columns' Rust types, so a
// wrong type doesn't compile and a partial row can't pass for the model; a
// view's F has no column it hides; and order_by_allowed takes a tuple of
// columns, never an array.
use morm::{Conn, model};

#[model(table = "p")]
#[view(pub POut, read_hide = "secret")]
pub struct P {
    #[col(pk)]
    pub id: i64,
    pub name: String,
    pub secret: String,
}

async fn calls<C: Conn>(c: &C) -> morm::Result<()> {
    let _: Vec<(i64, i64)> = c.select::<P>().filter_cols((P::F.id, P::F.name)).all().fetch().await?;
    let _: Vec<P> = c.select::<P>().filter_cols((P::F.id, P::F.name)).all().fetch().await?;
    let _ = c.select::<POut>().filter_cols((POut::F.secret,));
    let _ = c.select::<P>().filter().order_by_allowed("id", [P::F.id, P::F.id]);
    Ok(())
}

fn main() {
    let _ = calls::<morm::Db>;
}
