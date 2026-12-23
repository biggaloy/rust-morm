// covers: T-0020, R-0262
// `#[model]` generates `Serialize` and `Debug`, so a `secret` field is never
// serialized and prints as `***`: deriving either on a model is a compile
// error saying why, by any path, and so is a derive written above
// `#[model]`.
use morm::model;

#[model(table = "logins")]
#[derive(Clone, Debug, serde::Serialize)]
pub struct Login {
    #[col(pk)]
    pub id: i64,
    #[col(secret)]
    pub hash: String,
}

#[derive(Debug)]
#[model(table = "keys")]
pub struct ApiKey {
    #[col(pk)]
    pub id: i64,
    #[col(secret)]
    pub key: String,
}

fn main() {}
