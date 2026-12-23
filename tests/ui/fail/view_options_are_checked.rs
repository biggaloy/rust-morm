// covers: R-0226, R-0240, R-0241, R-0247
// Each view's options are checked at compile time, each mistake an error
// at its own name: a field the model doesn't have, one listed twice, an
// allow-list mixed with a hide list or with another allow-list, an option
// views don't take (`groups` is step 08's), an empty list, a view that
// hides every field, a name taken by the model or another view, a
// flattened set in `input` or `patch` or under `#[model(deserialize)]`,
// and `#[view]` anywhere but below `#[model]`.
use morm::{model, view};

#[morm::columns]
pub struct Address {
    pub city: String,
}

#[model(table = "users", deserialize)]
#[view(pub Typo, fields = "id, nmae")]
#[view(pub Twice, fields = "id, name, id")]
#[view(pub Mixed, fields = "id", read_hide = "name")]
#[view(pub TwoLists, fields = "id", input = "name")]
#[view(pub Staff, groups = "staff")]
#[view(pub Empty, fields = "")]
#[view(pub Nothing, read_hide = "id, name, home", write_hide = "id, name, home")]
#[view(pub User)]
#[view(pub UserAdmin)]
#[view(pub User)]
#[view(pub HomeIn, input = "home")]
#[view(pub HomePatch, patch = "home")]
#[view(Headless = "x")]
pub struct UserAdmin {
    #[col(pk)]
    pub id: i64,
    pub name: String,
    #[col(flatten)]
    pub home: Address,
}

#[view(pub Above, fields = "id")]
#[model(table = "notes")]
pub struct Note {
    #[col(pk)]
    pub id: i64,
}

fn main() {}
