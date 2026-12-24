// covers: R-0269, R-0271
//! The plan's groups example, in a crate that denies warnings and missing
//! docs: `groups!` in its own module, models finding `G` through a plain
//! `use`, and a group view. Nothing the macros generate trips either.
#![deny(warnings, missing_docs)]

/// One declaration for the whole app.
pub mod groups {
    morm::groups!(admin, staff, moderator); // sudo is always included
}

/// Users.
pub mod users {
    use crate::groups::G;
    use morm::model;

    /// Every column of a user.
    #[model(table = "users", base = "common", scoped_groups = "billing, support")]
    #[view(pub Moderator, groups = "moderator")]
    pub struct UserAdmin {
        /// Global.
        #[col(groups = "admin,moderator")]
        pub subscriptions: Vec<i32>,
        /// Scoped to this model.
        #[col(groups = "billing")]
        pub card_token: String,
        /// One of each.
        #[col(groups = "staff,support")]
        pub notes: String,
        /// Sugar for `groups = "sudo"`.
        #[col(sudo)]
        pub password: String,
    }

    /// The audit log, all of it for staff.
    #[model(table = "audit_log", base = "common", groups = "staff")]
    pub struct AuditLog {
        /// What happened.
        pub action: String,
    }

    /// A model with no groups, which needs no `G`.
    #[model(table = "plain", base = "common")]
    pub struct Plain {
        /// A value.
        pub a: i32,
    }

    /// The masks a handler builds.
    pub fn masks() -> (morm::Mask<UserAdmin>, crate::groups::Mask) {
        (
            morm::Mask::<UserAdmin>::new()
                .with(G.moderator)
                .with(UserAdmin::G.billing),
            crate::groups::Mask::new().with(G.staff),
        )
    }
}

fn main() {
    let (user, app) = users::masks();
    let _ = (user, app, users::Moderator::groups(), users::AuditLog::groups());
    let _ = users::Plain::groups();
}
