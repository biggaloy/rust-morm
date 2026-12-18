// covers: T-0029, R-0142
// A field defined in both the base and the model is a compile error, and so
// is one a base defines that the base it extends has, built-in bases
// included.
use morm::model;

#[morm::base]
pub struct Audited {
    pub note: String,
}

#[model(base = Audited)]
pub struct Twice {
    #[col(pk)]
    pub id: i64,
    pub note: String,
}

#[model(base = "common")]
pub struct OwnId {
    pub id: i64,
}

#[morm::base(base = "pk_only")]
pub struct Again {
    pub id: i64,
}

fn main() {}
