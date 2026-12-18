// covers: R-0176, R-0292
// `clean` names a `fn(T) -> morm::Result<T>`, `T` the field's type, called
// directly by its path: one that takes or returns another type, returns
// another error type, or doesn't exist is a compile error at the `clean`.
use morm::model;

fn to_len(s: String) -> morm::Result<usize> {
    Ok(s.len())
}

fn from_int(n: i32) -> morm::Result<String> {
    Ok(n.to_string())
}

fn own_error(s: String) -> Result<String, String> {
    Ok(s)
}

fn fine(s: String) -> morm::Result<String> {
    Ok(s)
}

#[model]
pub struct Signup {
    #[col(pk)]
    pub id: i64,
    #[col(clean = "to_len")]
    pub a: String,
    #[col(clean = "from_int")]
    pub b: String,
    #[col(clean = "own_error")]
    pub c: String,
    #[col(clean = "no_such_fn", blocking)]
    pub d: String,
    #[col(clean = "fine")]
    pub e: String,
}

fn main() {}
