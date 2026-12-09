// Step 03, review 3's S3-10 (owner decision "Step 03's S3-10"): a type with
// a const parameter registers with morm::field_value!'s generic form, and is
// then a key in a write by key and a `.set` value, by value and by reference.
use morm::query::IntoField;
use morm::{Changes, Conn, Fits};
use morm_tests::contracts::{Code, Id, Order};
use tokio_postgres::types::{IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

// A key of N decimal digits.
#[derive(Clone, Copy)]
struct Digits<const N: usize>([u8; N]);

impl<const N: usize> Fits<Id> for Digits<N> {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl<const N: usize> From<Digits<N>> for Id {
    fn from(v: Digits<N>) -> Self {
        Id(v.0.iter().fold(0, |n, &d| n * 10 + i64::from(d)))
    }
}

morm::field_value!(impl<const N: usize> Digits<N>);

// A code of N letters.
#[derive(Clone, Copy)]
struct Letters<const N: usize>([char; N]);

impl<const N: usize> Fits<Code> for Letters<N> {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl<const N: usize> From<Letters<N>> for Code {
    fn from(v: Letters<N>) -> Self {
        Code(v.0.iter().collect())
    }
}

// A trailing comma.
morm::field_value!(impl<const N: usize,> Letters<N>);

fn calls<C: Conn>(conn: &C, no: Digits<3>, code: Letters<2>) {
    let _ = conn.update::<Order>(no);
    let _ = conn.update::<Order>(&no);
    let _ = conn.delete::<Order>(&no);
    let _ = conn.delete_ids::<Order>(&[no]);
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, code);
    changes.set(Order::F.code, &code);
}

fn main() {
    let _ = calls::<morm::Db>;
    let no = Digits([1, 2, 3]);
    assert_eq!(IntoField::<Id>::into_field(no), Id(123));
    assert_eq!(IntoField::<Id>::into_field(&no), Id(123));
    let code = Letters(['a', 'b']);
    assert_eq!(IntoField::<Code>::to_field(&code), Code("ab".into()));
    assert_eq!(IntoField::<Code>::into_field(code), Code("ab".into()));
}
