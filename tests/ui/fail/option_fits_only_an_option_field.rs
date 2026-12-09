// Step 03, choice K: an Option value fits only an Option field, so NULL is
// bound only through a nullable field.
use morm::convert::Field;
use morm_tests::contracts::{Code, Order};

fn main() {
    let value = Some(Code("a".into()));
    let _ = Field::<Code, Option<Code>>::new(&value, Order::F.code.carrier());
}
