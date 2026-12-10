// covers: R-1300
// A model reads every field, and a `WriteOnly` has no reader, so a
// write-only field belongs in a view: on a model, alone or inside `Option`,
// and on a `#[morm::columns]` set's field, it's a compile error that says so.
use morm::{WriteOnly, model};
use morm_tests::models::{Int8, Text};

#[model]
pub struct Login {
    #[col(pk)]
    pub id: Int8,
    pub hash: WriteOnly<Text>,
    pub old_hash: Option<WriteOnly<Text>>,
}

#[morm::columns]
pub struct Secret {
    pub token: WriteOnly<Text>,
}

fn main() {}
