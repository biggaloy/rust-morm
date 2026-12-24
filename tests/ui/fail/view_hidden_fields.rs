// covers: T-0005, R-0229, R-0230, R-0753
// Hidden means absent: a field both hide lists name isn't on the view or its
// `F`; a field only `read_hide` names is a `WriteOnly`, which has no reader
// and isn't in `F`; and a field `write_hide` names takes no `.set()`.
use morm::{Column, cap, model};

#[model(table = "users", base = "common")]
#[view(pub User,
       read_hide  = "password, expires, is_super_user",
       write_hide = "is_super_user, expires")]
#[view(pub UserLocked, write_hide = "email")]
pub struct UserAdmin {
    pub name: String,
    pub email: String,
    #[col(secret)]
    pub password: String,
    #[col(default = "false")]
    pub is_super_user: bool,
    pub expires: Option<i64>,
}

fn settable<M, T, C: cap::Set>(_: Column<M, T, C>) {}

fn main() {
    let user = User::from(UserAdmin::new("a".into(), "b".into(), "c".into()));
    let _ = user.expires;
    let _ = user.is_super_user;
    let _ = User::F.password;
    let _ = User::F.expires;
    let hash: String = user.password;
    let _ = user.password.0;
    println!("{:?}", user.password);
    settable(User::F.name);
    settable(UserLocked::F.email);
}
