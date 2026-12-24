// Step 56, R-1233 (DJ5): PgEnum, PgDomain, PgComposite and TextEnum have no
// text form, so none sits on a type morm doesn't know: a PgEnum field on
// another enum or on `ltree`, a PgDomain field on another domain, a
// PgComposite on another composite and a TextEnum on `ltree` are compile
// errors naming the field.
// covers: R-1233
use morm::{PgComposite, PgDomain, PgEnum, TextEnum};

#[derive(PgEnum, Clone, Copy, Debug, Default)]
enum OrderState {
    #[default]
    New,
}

#[derive(PgDomain, Clone, Debug, Default)]
struct Email(String);

#[derive(PgComposite, Clone, Debug, Default)]
struct Address {
    street: String,
}

#[derive(TextEnum, Clone, Copy, Debug, Default)]
enum Status {
    #[default]
    Pending,
}

#[morm::model(table = "wrong")]
struct Wrong {
    #[col(sql = "ship_state")]
    other_enum: OrderState,
    #[col(sql = "ltree")]
    tree: OrderState,
    #[col(sql = "dtext")]
    other_domain: Email,
    #[col(sql = "location")]
    other_composite: Address,
    #[col(sql = "ltree")]
    status: Status,
}

fn main() {}
