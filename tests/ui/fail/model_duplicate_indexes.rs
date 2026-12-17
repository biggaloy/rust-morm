// covers: T-0028, R-0317, R-0770
// A second index with the same method and columns, in the same order, as
// another index or the primary key is a compile error naming both: `unique`
// plus `index` on one field, `unique` plus `index(cols = ..)`, a repeated
// `indexes(..)` entry, an index matching the primary key, and one matching a
// base's field's index. `ui/pass/model_indexes.rs` has the ones that differ
// in `using`, `ops`, `filter`, `expr` or `include`, which compile.
use morm::model;

#[model]
pub struct UniqueAndIndex {
    #[col(pk)]
    pub id: i64,
    #[col(unique, index)]
    pub email: String,
}

#[model(indexes(index(cols = "email")))]
pub struct UniqueAndCols {
    #[col(pk)]
    pub id: i64,
    #[col(unique)]
    pub email: String,
}

#[model(indexes(index(cols = "a, b"), index(cols = "a, b DESC")))]
pub struct Repeated {
    #[col(pk)]
    pub id: i64,
    pub a: i32,
    pub b: i32,
}

#[model(indexes(index(cols = "id")))]
pub struct OnThePrimaryKey {
    #[col(pk)]
    pub id: i64,
}

#[morm::base]
pub struct Owned {
    #[col(index)]
    pub owner: i64,
}

#[model(base = Owned, indexes(index(cols = "owner")))]
pub struct Inherited {
    #[col(pk)]
    pub id: i64,
}

fn main() {}
