// covers: R-0272, R-0270
//! A scoped group with a global group's name would hide it: a compile error,
//! `sudo` included, which is always global.
mod groups {
    morm::groups!(admin, staff);
}

use groups::G;
use morm::model;

#[model(table = "a", base = "common", scoped_groups = "billing, admin")]
pub struct A {
    #[col(groups = "admin")]
    pub x: i32,
}

#[model(table = "b", base = "common", scoped_groups = "sudo")]
pub struct B {
    pub x: i32,
}

fn main() {
    let _ = G;
}
