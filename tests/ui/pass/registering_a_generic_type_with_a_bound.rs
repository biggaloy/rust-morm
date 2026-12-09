// Step 03, review 3's S3-10 (owner decision "Step 03's S3-10"): a generic
// type with a bound on its declaration registers with morm::field_value!'s
// trailing `where` clause, and is then a key in a write by key and a `.set`
// value, by value and by reference.
use morm::query::IntoField;
use morm::{Changes, Conn, Fits};
use morm_tests::contracts::{Code, Id, Order};
use tokio_postgres::types::{IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

#[derive(Clone, Copy)]
struct OrderNo<T: Copy>(T);

impl<T: Copy + Sync> Fits<Id> for OrderNo<T> {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl<T: Copy + Into<i64>> From<OrderNo<T>> for Id {
    fn from(v: OrderNo<T>) -> Self {
        Id(v.0.into())
    }
}

morm::field_value!(impl<T> OrderNo<T> where T: Copy);

#[derive(Clone)]
struct Label<S: Clone>(S);

impl<S: Clone + Sync> Fits<Code> for Label<S> {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl<S: Clone + Into<String>> From<Label<S>> for Code {
    fn from(v: Label<S>) -> Self {
        Code(v.0.into())
    }
}

// Several bounds, and a trailing comma.
morm::field_value!(impl<S> Label<S> where S: Clone + Into<String>,);

fn calls<C: Conn>(conn: &C, no: OrderNo<i32>, label: Label<String>) {
    let _ = conn.update::<Order>(no);
    let _ = conn.update::<Order>(&no);
    let _ = conn.delete::<Order>(&no);
    let _ = conn.delete_ids::<Order>(&[no]);
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, label.clone());
    changes.set(Order::F.code, &label);
}

fn main() {
    let _ = calls::<morm::Db>;
    let no = OrderNo(7_i32);
    assert_eq!(IntoField::<Id>::into_field(no), Id(7));
    assert_eq!(IntoField::<Id>::into_field(&no), Id(7));
    let label = Label(String::from("a"));
    assert_eq!(IntoField::<Code>::to_field(&label), Code("a".into()));
    assert_eq!(IntoField::<Code>::into_field(&label), Code("a".into()));
    assert_eq!(IntoField::<Code>::into_field(label), Code("a".into()));
}
