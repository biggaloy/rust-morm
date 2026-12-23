// covers: R-0186, R-0166, R-0163, R-0170
// S5-23: nullability is read from the field's type, not from how it's
// spelled, so the rules on `Option` hold through a type alias too: a primary
// key or an identity column can't be an `Option` behind an alias, and
// `not_null` on a type that isn't an `Option` under any spelling is refused,
// each naming the field.
use morm::model;

type OptI = Option<i64>;
type Plain = i64;

#[model]
pub struct AliasKey {
    #[col(pk)]
    pub id: OptI,
}

#[model]
pub struct AliasIdentity {
    #[col(pk)]
    pub id: i64,
    #[col(identity)]
    pub n: OptI,
}

#[model]
pub struct AliasNotNull {
    #[col(pk)]
    pub id: i64,
    #[col(not_null)]
    pub n: Plain,
}

fn main() {}
