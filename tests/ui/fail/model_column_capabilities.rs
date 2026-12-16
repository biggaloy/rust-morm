// covers: R-0924, R-0923
// `F`'s columns carry capability markers the query API checks (R-0924): on a
// model, a `generated` column can't be written with `set_expr`, and an
// `expr` column, computed in SELECT and never stored, can't be filtered on
// with `.by()` or written. A stored column takes all three.
use morm::{Changes, Condition, model};
use morm_tests::contracts::Id;

#[model(no_default)]
pub struct Stock {
    #[col(pk)]
    pub id: Id,
    pub qty: Id,
    #[col(generated = "qty * 2")]
    pub doubled: Id,
    #[col(expr = "qty + 1", sql = "int8")]
    pub next: Id,
}

fn main() {
    let mut changes = Changes::<Stock>::new();
    changes.set_expr(Stock::F.qty);
    let _ = Condition::<Stock>::new().by(Stock::F.qty, Id(1));
    changes.set_expr(Stock::F.doubled);
    changes.set_expr(Stock::F.next);
    let _ = Condition::<Stock>::new().by(Stock::F.next, Id(1));
}
