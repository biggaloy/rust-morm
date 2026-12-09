// Step 03, review 3's S3-10 (owner decision "Step 03's S3-10"):
// morm::field_value!'s generic form takes what an impl header takes, in its
// order: lifetimes, type parameters, const parameters, then a `where` clause
// for the bounds on the type's declaration.
use morm::query::IntoField;
use morm::{Changes, Conn, Fits};
use morm_tests::contracts::{Code, Order};
use tokio_postgres::types::{IsNull, Type};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

// A code made of a prefix and N parts.
#[derive(Clone, Copy)]
struct Parts<'a, T: Copy + ToString, const N: usize>(&'a str, [T; N]);

impl<T: Copy + ToString + Sync, const N: usize> Fits<Code> for Parts<'_, T, N> {
    fn encode(&self, _: &Type, _: &mut bytes::BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

impl<T: Copy + ToString, const N: usize> From<Parts<'_, T, N>> for Code {
    fn from(v: Parts<'_, T, N>) -> Self {
        let mut s = String::from(v.0);
        for part in v.1 {
            s.push_str(&part.to_string());
        }
        Code(s)
    }
}

morm::field_value!(impl<'a, T, const N: usize> Parts<'a, T, N> where T: Copy + ToString);

fn calls<C: Conn>(_conn: &C, code: Parts<'_, u8, 2>) {
    let mut changes = Changes::<Order>::new();
    changes.set(Order::F.code, code);
    changes.set(Order::F.code, &code);
}

fn main() {
    let _ = calls::<morm::Db>;
    let prefix = String::from("p-");
    let code = Parts(prefix.as_str(), [4_u8, 2]);
    assert_eq!(IntoField::<Code>::to_field(&code), Code("p-42".into()));
    assert_eq!(IntoField::<Code>::into_field(&code), Code("p-42".into()));
    assert_eq!(IntoField::<Code>::into_field(code), Code("p-42".into()));
}
