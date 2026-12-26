// covers: T-0283, R-1222
// Step 15: every read binds a value through its field, so a value of another
// type doesn't compile: an i64 for an i32 field in .by, .any and .qc, a
// get_where comp value of another type, such as text for a timestamptz
// field, and a bare list in a get_where comp, which goes in morm::List.
use morm::{Conn, Timestamp, model};

#[model(table = "p")]
pub struct P {
    #[col(pk)]
    pub id: i64,
    pub qty: i32,
    pub at: Timestamp,
}

async fn calls<C: Conn>(c: &C, ids: &Vec<i64>) -> morm::Result<()> {
    c.get_q::<P>().by(P::F.qty, &5_i64).one().await?;
    c.get_q::<P>().any(P::F.qty, &vec![5_i64]).one().await?;
    c.select::<P>().filter().qc(P::F.qty, "<", &5_i64).all().fetch().await?;
    c.get_all_by(P::F.qty, &5_i64).all().fetch().await?;
    c.get_by(P::F.qty, &5_i64).await?;
    c.get_where(P::F.at, "> now() - $1", &[&"1 day"]).await?;
    c.get_where(P::F.id, "<> ALL($1)", &[ids]).await?;
    Ok(())
}

fn main() {
    let _ = calls::<morm::Db>;
}
