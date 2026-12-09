// Step 03, owner decision "Step 03's question 17": a registered type that
// isn't Clone is a `.set` value by value (ui/pass/registering_a_type_that_isnt_clone.rs),
// but not by reference: a reference converts by cloning the value, and the
// compiler says Clone is missing.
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
    let plain = Plain(7);
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, &plain);
    let _ = IntoField::<Code>::to_field(&plain);
}
