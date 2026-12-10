// covers: T-0006, R-0163
// A model with no primary key doesn't implement HasPk, so calls that need a
// key don't compile for it.
use morm::HasPk;
use morm_tests::models::{EventLog, Purchase};

fn needs_a_key<M: HasPk>() {}

fn main() {
    needs_a_key::<Purchase>();
    needs_a_key::<EventLog>();
}
