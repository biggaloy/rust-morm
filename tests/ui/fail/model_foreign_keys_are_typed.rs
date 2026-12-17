// covers: R-0167, R-0224, R-0165
// A foreign key is checked at compile time: its column's type must be its
// target's, its target must be a unique key of the target model (a
// deferrable one isn't, as Postgres refuses it), `set null` needs a nullable
// column, an action must be one of the five, and `on_delete` goes with `fk`.
use morm::model;

#[model]
pub struct Parent {
    #[col(pk)]
    pub id: i64,
    pub plain: i64,
    #[col(unique, deferrable)]
    pub later: i64,
}

#[model]
pub struct WrongType {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::id)]
    pub parent: i32,
}

#[model]
pub struct NotUnique {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::plain)]
    pub parent: i64,
}

#[model]
pub struct Deferrable {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::later)]
    pub parent: i64,
}

#[model]
pub struct SetNull {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::id, on_delete = "set null")]
    pub parent: i64,
}

#[model]
pub struct BadAction {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::id, on_delete = "explode", on_update = "cascade")]
    pub parent: i64,
    #[col(on_delete = "cascade")]
    pub loose: i64,
}

fn main() {}
