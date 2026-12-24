// Step 56, question 1 (a): a `PgDomain` whose inner type has no text form
// and no read cast, and whose type isn't a Postgres built-in, would come back
// as that type, which the driver looks up by OID; it's a compile error naming
// the base type.
// covers: R-1241
use morm::__private::bytes::BytesMut;
use morm::__private::tokio_postgres::types::{IsNull, Type};
use morm::{Fits, PgDomain, SqlType};

type BoxError = Box<dyn std::error::Error + Sync + Send>;

/// A hand-written type on an extension's type, `hstore`, with no text form.
#[derive(Clone, Debug, Default)]
struct Hstore(i32);

impl morm::__private::serde::Serialize for Hstore {
    fn serialize<S: morm::__private::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(self.0)
    }
}

impl SqlType for Hstore {
    const CAST: &'static str = "hstore";
    const CAST_LIST: &'static str = "hstore[]";
    const CARRIER: Type = Type::INT4;
    const LIST_CARRIER: Type = Type::INT4_ARRAY;
    const CARRIES: &'static [&'static str] = &["hstore"];
    const CARRIES_LIST: &'static [&'static str] = &["hstore[]"];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

impl Fits<Hstore> for Hstore {
    fn encode(&self, _: &Type, _: &mut BytesMut) -> Result<IsNull, BoxError> {
        Ok(IsNull::No)
    }
}

#[derive(PgDomain, Clone, Debug, Default)]
struct Tags(Hstore);

fn main() {}
