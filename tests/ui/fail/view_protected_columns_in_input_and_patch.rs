// covers: T-0019, R-0243, R-1307
// `input` and `patch` can't list a primary key, identity, generated, `expr`,
// `auto_now` or `deprecated` column, or `created_at` and `updated_at`: each
// is a compile error naming the field and why, also for a flattened set
// whose column flattens to one of those names.
use morm::model;

#[model(table = "accounts", base = "common")]
#[view(pub InId, input = "id")]
#[view(pub InCreated, input = "created_at")]
#[view(pub PatchUpdated, patch = "updated_at")]
#[view(pub InNext, input = "next")]
#[view(pub PatchTotal, patch = "total")]
#[view(pub InTouched, input = "touched")]
#[view(pub PatchOld, patch = "old")]
#[view(pub InOk, input = "no")]
pub struct Account {
    pub no: i64,
    #[col(generated = "no + 1")]
    pub next: i64,
    #[col(expr = "no * 2")]
    pub total: i64,
    #[col(auto_now, default = "0")]
    pub touched: i64,
    #[col(deprecated)]
    pub old: Option<i64>,
}

#[model(table = "codes")]
#[view(pub CodeIn, input = "code")]
#[view(pub CodePatch, patch = "seq")]
pub struct Code {
    #[col(pk)]
    pub code: String,
    #[col(identity)]
    pub seq: i64,
}

#[morm::columns]
pub struct Stamp {
    pub at: i64,
}

#[model(table = "events")]
#[view(pub EventIn, input = "created")]
#[view(pub EventPatch, patch = "created")]
pub struct Event {
    #[col(pk)]
    pub id: i64,
    #[col(flatten)]
    pub created: Stamp,
}

fn main() {}
