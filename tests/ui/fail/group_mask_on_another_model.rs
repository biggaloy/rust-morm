// covers: R-0268, R-0220, R-0267
//! A scoped mask works on its own model only, and a global group from another
//! `groups!` isn't the app's: both are type errors.
mod groups {
    morm::groups!(admin);
    pub mod other {
        morm::groups!(admin);
    }
}

use groups::G;
use morm::{Mask, model};

#[model(table = "users", base = "common", scoped_groups = "billing")]
pub struct User {
    #[col(groups = "billing, admin")]
    pub card: String,
}

#[model(table = "orders", base = "common", scoped_groups = "billing")]
pub struct Order {
    #[col(groups = "billing, admin")]
    pub total: i64,
}

fn main() {
    let _: Mask<Order> = User::G.billing;
    let _ = Mask::<Order>::new().with(User::G.billing);
    let _ = groups::Mask::new().with(groups::other::G.admin);
    let _ = Mask::<User>::new().with(groups::other::G.admin);
    let _ = groups::other::G.admin | User::G.billing;
    let _ = User::G.billing | groups::other::G.admin;
    let _ = groups::other::Mask::new().with(groups::other::G.admin) | User::G.billing;
    let _ = G;
}
