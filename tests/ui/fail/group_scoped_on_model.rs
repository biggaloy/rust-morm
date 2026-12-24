// covers: T-0026, R-0274
//! `#[model(groups = ..)]` takes only global groups: a scoped one applies to
//! the model's fields only.
mod groups {
    morm::groups!(staff);
}

use groups::G;
use morm::model;

#[model(table = "a", base = "common", scoped_groups = "billing, support", groups = "staff, billing")]
pub struct A {
    pub x: i32,
}

fn main() {
    let _ = G;
}
