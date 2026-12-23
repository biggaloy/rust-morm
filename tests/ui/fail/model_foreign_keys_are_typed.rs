// covers: R-0167, R-0224, R-0165, R-0139, R-0141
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

// S6-2: the columns' SQL types are compared, not the fields' Rust types:
// `numeric` to `bigint` compiles in Rust's eyes (both `i64`), and Postgres
// refuses it ("incompatible types: numeric and bigint").
#[model]
pub struct WrongSqlType {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::id, sql = "numeric")]
    pub parent: i64,
}

// S6-11: a domain is compared as its `sql_base`, so a domain over `bigint`
// to a `text` key is refused. `sql_base` goes with an `sql` morm doesn't
// know, and names a built-in type.
#[model]
pub struct WrongBase {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Parent::id, sql = "label_d", sql_base = "text")]
    pub parent: String,
}

#[model]
pub struct BadBase {
    #[col(pk)]
    pub id: i64,
    #[col(sql_base = "text")]
    pub no_sql: String,
    #[col(sql = "text", sql_base = "text")]
    pub known: String,
    #[col(sql = "label_d", sql_base = "label_base")]
    pub unknown_base: String,
}

// A base's foreign key is checked the same, its target where the base is
// written (S6-1): a column of another type, and a target that isn't a
// unique key.
mod based {
    use super::Parent;

    #[morm::base]
    pub struct Parented {
        #[col(fk = Parent::id)]
        pub parent: i32,
    }

    #[morm::base]
    pub struct Loose {
        #[col(fk = Parent::plain)]
        pub parent: i64,
    }
}

#[model(base = based::Parented)]
pub struct BaseWrongType {
    #[col(pk)]
    pub id: i64,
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
