// covers: R-0398
// Step 15: `<name>Ref` is each model's and view's borrowed form, so a view
// can't take that name.
use morm::model;

#[model(table = "m")]
#[view(pub MRef, fields = "id")]
#[view(pub MOut, fields = "id")]
#[view(pub MOutRef, fields = "id")]
pub struct M {
    #[col(pk)]
    pub id: i64,
}

fn main() {}
