// covers: R-0181, R-0218, R-0212
// A field `new` doesn't take is filled with its type's `Default` until
// Postgres sets it, even under `no_default`, and the model's own `Default`
// needs one for every field it has no literal for. A type without `Default`
// is refused at the field, saying why.
use morm::model;
use morm_tests::models::{Int8, Moment};

#[model(no_default)]
pub struct Note {
    #[col(pk, identity)]
    pub id: Int8,
    #[col(db_set, default = "now()")]
    pub created_at: Moment,
    #[col(deprecated)]
    pub old: Moment,
}

#[model]
pub struct Draft {
    #[col(pk)]
    pub id: Int8,
    pub at: Moment,
}

fn main() {}
