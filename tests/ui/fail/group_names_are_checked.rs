// covers: R-0270, R-0271, R-0272
//! `groups!` lists plain names once each, without `sudo`, which is always
//! there, and none is `from_names`, `G`'s own function; `groups` and `sudo` on a model or field take names once each; a
//! `groups` view takes no other option.
mod groups {
    morm::groups!(admin, sudo, admin, __morm_x, from_names);
}

mod app {
    morm::groups!(admin);
}

use app::G;
use morm::model;

#[model(table = "a", base = "common", scoped_groups = "billing, billing")]
#[view(pub AView, groups = "admin", fields = "x")]
pub struct A {
    #[col(groups = "admin, admin")]
    pub x: i32,
    #[col(groups = "two words")]
    pub y: i32,
    #[col(groups = "sudo", sudo)]
    pub z: i32,
    #[col(groups = "")]
    pub w: i32,
}

fn main() {
    let _ = G;
}
