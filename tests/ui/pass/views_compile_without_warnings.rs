// covers: R-0227, R-0239, R-0232
//! The plan's two view examples, in a crate that denies warnings and missing
//! docs, with the full model private to `crate::auth`: nothing `#[model]`
//! generates for a view trips either, and the views are usable outside.
#![deny(warnings, missing_docs)]

/// Users, private to this module but for their views.
pub mod auth {
    use morm::{Timestamp, model};

    /// Every column of a user.
    #[model(table = "users", base = "common")]
    #[view(pub User,
           read_hide  = "password, expires, is_super_user",
           write_hide = "is_super_user, expires")]
    #[view(pub UserOut, fields = "id, name, email")]                 // response body
    #[view(pub UserIn, input = "name, email, password")]             // request body
    #[view(pub UserPatch, patch = "name, email, bio")]               // partial update body
    pub(in crate::auth) struct UserAdmin {
        /// The name.
        pub name: String,
        /// The email address.
        pub email: String,
        /// The password hash.
        #[col(secret)]
        pub password: String,
        /// About the user.
        pub bio: Option<String>,
        /// An administrator.
        #[col(default = "false")]
        pub is_admin: bool,
        /// A superuser.
        #[col(default = "false")]
        pub is_super_user: bool,
        /// When the account expires.
        pub expires: Option<Timestamp>,
    }

    /// Reads one user, narrowed to its public views.
    pub fn find() -> (User, UserOut) {
        let a = UserAdmin::new("a".into(), "b".into(), "c".into());
        let b = UserAdmin::new("a".into(), "b".into(), "c".into());
        (User::from(a), UserOut::from(b))
    }
}

fn main() {
    use auth::{UserIn, UserPatch};
    let (user, out) = auth::find();
    let _ = (format!("{user:?}"), serde_json::to_string(&out).unwrap());
    let _: UserIn = serde_json::from_str(r#"{"name":"a","email":"b","password":"c"}"#).unwrap();
    let _: UserPatch = serde_json::from_str("{}").unwrap();
    let _ = (auth::User::F.name, auth::UserOut::SELECT);
}
