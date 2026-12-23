// covers: R-0167, R-0224
// S6-11 and S6-12: a foreign key between a domain and its base type
// compiles, as Postgres takes it. With `sql_base` the check compares the
// domain as its base type; with none, a type morm doesn't know isn't
// compared here, and Postgres decides when step 30 builds the table. A
// quoted name Postgres would give unquoted is the same type.
use morm::model;

#[model]
pub struct Parent {
    #[col(pk)]
    pub id: i64,
    #[col(unique)]
    pub label: String,
    #[col(unique, sql = "email_d", sql_base = "text")]
    pub em: String,
    #[col(unique, sql = "email_d")]
    pub bare: String,
}

#[model]
pub struct Child {
    #[col(pk)]
    pub id: i64,
    // A domain over `text` to a `text` key, and the reverse.
    #[col(fk = Parent::label, sql = "email_d", sql_base = "text")]
    pub a: String,
    #[col(fk = Parent::em)]
    pub b: String,
    // With no `sql_base`, either side.
    #[col(fk = Parent::label, sql = "email_d")]
    pub c: String,
    #[col(fk = Parent::bare)]
    pub d: String,
    // Quoted and unquoted, or folded.
    #[col(fk = Parent::bare, sql = "\"email_d\"")]
    pub e: String,
    #[col(fk = Parent::em, sql = "EMAIL_D", sql_base = "TEXT")]
    pub f: String,
}

fn main() {}
