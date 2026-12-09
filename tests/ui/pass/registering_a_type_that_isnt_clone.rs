// Step 03, owner decision "Step 03's question 17": a concrete type that isn't
// Clone registers with morm::field_value!'s plain form, and is then a `.set`
// value by value. A reference to it still needs Clone, as for any type (see
// ui/fail/a_reference_needs_clone.rs).
use morm::query::IntoField;
use morm::{Changes, Fits};
use morm_tests::contracts::{Code, Order};
use tokio_postgres::types::{IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

// Neither Clone nor Copy.
struct Plain(i64);

impl Fits<Code> for Plain {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl From<Plain> for Code {
    fn from(v: Plain) -> Self {
        Code(v.0.to_string())
    }
}

morm::field_value!(Plain);

fn main() {
    assert_eq!(IntoField::<Code>::into_field(Plain(7)), Code("7".into()));
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, Plain(7));
}
