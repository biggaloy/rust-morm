// covers: R-0168, R-0170
// An `expr` column is read-only and isn't stored, so it can't be written or
// filtered on; a generated column is never written.
use morm::{Column, cap};
use morm_tests::models::Purchase;

fn set<T, C: cap::Set>(_: Column<Purchase, T, C>) {}
fn set_expr<T, C: cap::SetExpr>(_: Column<Purchase, T, C>) {}
fn by<T, C: cap::By>(_: Column<Purchase, T, C>) {}

fn main() {
    set(Purchase::F.no);
    by(Purchase::F.next);
    set(Purchase::F.twice);
    set_expr(Purchase::F.twice);
    by(Purchase::F.twice);
    set(Purchase::F.next);
}
