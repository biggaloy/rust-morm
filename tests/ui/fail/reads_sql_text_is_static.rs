// covers: T-0021, R-0432, R-0751, R-0337
// Step 15: .q() takes only &'static str, so format!-ed input doesn't compile
// (q_unchecked is the visible escape hatch); get_where's comp is
// &'static str, so it can't come from a request; and db.sql() takes only
// sql!'s query.
use morm::{Conn, model};

#[model(table = "p")]
pub struct P {
    #[col(pk)]
    pub id: i64,
    pub name: String,
}

async fn calls<C: Conn>(c: &C, input: String) -> morm::Result<()> {
    c.select::<P>().filter().q(&format!("name = '{input}'")).all().fetch().await?;
    c.select::<P>().filter().q(input.as_str()).all().fetch().await?;
    c.get_where(P::F.id, &input, &[&1_i64]).await?;
    let _ = c.sql("SELECT 1");
    let _ = c.sql(input);
    Ok(())
}

fn main() {
    let _ = calls::<morm::Db>;
}
