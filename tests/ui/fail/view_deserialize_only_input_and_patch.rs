// covers: T-0018, R-0241, R-0754
// Only views with `input` or `patch` have `Deserialize`: parsing a request
// body into a model, or into a view without either, is a compile error, and
// so is deriving `Deserialize` on a model, or implementing it by hand on a
// model or such a view, where `#[model]` can't see it.
use morm::model;

#[model(table = "users")]
#[view(pub User, read_hide = "password")]
#[view(pub UserOut, fields = "id, name")]
#[view(pub UserIn, input = "name, password")]
pub struct UserAdmin {
    #[col(pk)]
    pub id: i64,
    pub name: String,
    #[col(secret)]
    pub password: String,
    #[col(default = "false")]
    pub is_admin: bool,
}

#[model(table = "notes")]
#[derive(serde::Deserialize)]
pub struct Note {
    #[col(pk)]
    pub id: i64,
}

#[model(table = "tags")]
#[view(pub TagOut, fields = "name")]
pub struct Tag {
    #[col(pk)]
    pub id: i64,
    pub name: String,
}

impl<'de> serde::Deserialize<'de> for Tag {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Ok(Tag::new(1, String::new()))
    }
}

impl<'de> serde::Deserialize<'de> for TagOut {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Ok(TagOut::from(Tag::new(1, String::new())))
    }
}

fn main() {
    let body = r#"{"name": "a", "password": "b"}"#;
    let _: UserIn = serde_json::from_str(body).unwrap();
    let _: UserAdmin = serde_json::from_str(body).unwrap();
    let _: User = serde_json::from_str(body).unwrap();
    let _: UserOut = serde_json::from_str(body).unwrap();
}
