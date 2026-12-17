// covers: R-0176, R-0291, R-0292
// A column whose `clean` is `blocking` lacks `CleanNow`, the bound a call
// that runs `clean` where a value is set (`changes.set`, step 24) asks for,
// so it fails to compile and names the form to use; every other column has
// it. Each column's rules and `clean` are reachable on their own through
// `FieldRules` on its marker.
use morm::__private::{CleanNow, FieldRules};
use morm::{Column, model};

fn hash(s: String) -> morm::Result<String> {
    Ok(s)
}

fn trim(s: String) -> morm::Result<String> {
    Ok(s.trim().to_owned())
}

#[model]
pub struct User {
    #[col(pk)]
    pub id: i64,
    #[col(clean = "trim", len = "1..")]
    pub name: String,
    #[col(clean = "hash", blocking)]
    pub password: String,
}

fn set_now<M, T, C: FieldRules<T> + CleanNow>(_: Column<M, T, C>, value: T) -> morm::Result<T> {
    C::clean(value)
}

fn main() {
    let _ = set_now(User::F.id, 1);
    let _ = set_now(User::F.name, " Ann ".to_owned());
    let _ = set_now(User::F.password, "pw".to_owned());
}
