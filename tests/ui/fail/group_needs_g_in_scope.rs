// covers: R-0271, R-0272
//! A model finds `G` through a plain `use`: one that names a global group, or
//! has scoped groups to check against the global ones, doesn't compile
//! without it.
mod groups {
    morm::groups!(admin);
}

use morm::model;

#[model(table = "a", base = "common")]
pub struct A {
    #[col(groups = "admin")]
    pub x: i32,
}

#[model(table = "b", base = "common", scoped_groups = "billing")]
pub struct B {
    #[col(groups = "billing")]
    pub x: i32,
}

fn main() {}
