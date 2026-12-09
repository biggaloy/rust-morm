// Step 03, owner decision "Step 03's question 16": a write by key and `.set`
// take a value type registered once with morm::field_value!, or a reference
// to one. A hand-written type that fits the field and converts into it with
// Into, but isn't registered, doesn't compile there, and the message names
// the macro.
use morm::{Changes, Conn, Fits};
use morm_tests::contracts::{Code, Id, Order};
use tokio_postgres::types::{IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

// A key and a code by hand, each with Fits and From, and no field_value! line.
#[derive(Clone, Copy)]
struct OrderNo(i64);

impl Fits<Id> for OrderNo {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl From<OrderNo> for Id {
    fn from(v: OrderNo) -> Self {
        Id(v.0)
    }
}

#[derive(Clone)]
struct Label(String);

impl Fits<Code> for Label {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl From<Label> for Code {
    fn from(v: Label) -> Self {
        Code(v.0)
    }
}

fn calls<C: Conn>(conn: &C, no: OrderNo, label: Label) {
    let _ = conn.update::<Order>(no);
    let _ = conn.delete::<Order>(&no);
    let _ = conn.delete_ids::<Order>(&[no]);
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, label.clone());
    changes.set(Order::F.code, &label);
}

fn main() {
    let _ = calls::<morm::Db>;
}
