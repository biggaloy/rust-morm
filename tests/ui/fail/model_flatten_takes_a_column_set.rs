// covers: R-0169, T-0336
// `flatten` takes a `#[morm::columns]` struct: a plain struct has no macro
// to hand its fields over, and an `Option` of a set isn't one.
use morm::model;
use morm_tests::models::{Address, Int8};

pub struct Plain {
    pub city: String,
}

#[model]
pub struct NotASet {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten)]
    pub at: Plain,
}

#[model]
pub struct Optional {
    #[col(pk)]
    pub id: Int8,
    #[col(flatten)]
    pub at: Option<Address>,
}

fn main() {}
