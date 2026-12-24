// Step 56, S56-2: a byte list is `bytea` everywhere else in morm, and a
// composite has no `bytea` text form, so a `PgComposite` field that is one,
// as written or through an `Option`, is a compile error naming the field and
// `bytea`; `u8` has no text form inside a composite, and neither has any
// other type without one, each a compile error at the field's type.
// covers: R-0961, R-1241
use morm::PgComposite;

#[derive(PgComposite, Clone, Debug, Default)]
struct Blob {
    data: Vec<u8>,
    n: i32,
}

#[derive(PgComposite, Clone, Debug, Default)]
struct MaybeBlob {
    n: i32,
    data: Option<Vec<u8>>,
}

#[derive(PgComposite, Clone, Debug, Default)]
struct Fixed {
    data: [u8; 4],
}

#[derive(PgComposite, Clone, Debug, Default)]
struct Byte {
    b: u8,
}

#[derive(PgComposite, Clone, Debug)]
struct Address {
    ip: std::net::IpAddr,
}

fn main() {}
