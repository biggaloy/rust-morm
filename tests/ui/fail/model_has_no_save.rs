// covers: R-0209, R-0211
// There is no `save`: a model is a plain struct, a field change only changes
// the local copy, and only an explicit write reaches the database.
use morm_tests::models::{Int8, Slot};

fn main() {
    let mut line = Slot::new(Int8(1), Int8(2), "u".into());
    line.no = Int8(3);
    line.save();
}
