// covers: R-0216, R-0173
// `F` holds one typed column per field: a field that isn't one, a
// deprecated field, or a column of another type is a compile error.
use morm::Column;
use morm_tests::models::{Int8, Purchase};

fn main() {
    let _ = Purchase::F.nope;
    let _ = Purchase::F.old;
    let _: Column<Purchase, Int8, _> = Purchase::F.type_;
}
