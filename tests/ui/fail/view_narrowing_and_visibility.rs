// covers: R-0232, R-0233
// Privilege follows Rust visibility: with the full model private to
// `crate::auth`, no other module can name it or reach its password, while
// its public view is usable everywhere. Narrowing is one-way: a model
// converts into its view, and nothing converts a view back into the model.
mod auth {
    use morm::model;

    #[model(table = "users")]
    #[view(pub User, read_hide = "password")]
    pub(in crate::auth) struct UserAdmin {
        #[col(pk)]
        pub id: i64,
        pub name: String,
        #[col(secret)]
        pub password: String,
    }

    pub fn find() -> User {
        User::from(UserAdmin::new(1, "a".into(), "b".into()))
    }

    pub fn widen(user: User) {
        let _ = UserAdmin::from(user);
        let _: UserAdmin = user.into();
    }
}

fn main() {
    let user: auth::User = auth::find();
    println!("{}", user.name);
    let _ = auth::UserAdmin::new(1, "a".into(), "b".into());
}
