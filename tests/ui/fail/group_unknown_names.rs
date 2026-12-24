// covers: T-0025, R-0272, R-0275
//! A group name that's neither one of the model's `scoped_groups` nor a field
//! of `G` is a compile error where it's written: on a field, on the model,
//! and in a `groups` view.
mod groups {
    morm::groups!(admin, staff);
}

use groups::G;
use morm::model;

#[model(table = "a", base = "common", groups = "staf")]
pub struct A {
    #[col(groups = "admin, admnin")]
    pub x: i32,
    pub y: i32,
}

#[model(table = "b", base = "common", scoped_groups = "billing")]
#[view(pub BView, groups = "billng")]
pub struct B {
    #[col(groups = "billing")]
    pub x: i32,
}

fn main() {
    let _ = G;
}
