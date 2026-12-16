// covers: R-0156, R-0212
// `no_default` removes Default, so `..Default::default()` can't hide a
// forgotten field, and `new` insists on the required ones.
use morm::model;
use morm_tests::models::{Int8, Text};

#[model(no_default)]
pub struct Invoice {
    #[col(pk)]
    pub id: Int8,
    pub customer: Text,
}

fn main() {
    let _ = Invoice {
        id: Int8(1),
        ..Default::default()
    };
    let _ = Invoice::new(Int8(1));
}
