// covers: R-0367
// S6-15: a literal default of its column's kind on an `Option` field
// compiles, written out or behind an alias, and so does one on a type morm
// doesn't know, which Postgres decides.
use morm::model;

type OptS = Option<i16>;

#[model]
pub struct Kinds {
    #[col(pk)]
    pub id: i64,
    #[col(default = "5")]
    pub a: Option<i16>,
    #[col(default = "true")]
    pub b: Option<bool>,
    #[col(default = "'x'")]
    pub c: Option<String>,
    #[col(default = "'{}'")]
    pub d: Option<serde_json::Value>,
    #[col(default = "-1.5")]
    pub e: Option<f64>,
    #[col(default = "7")]
    pub f: OptS,
    #[col(default = "'a@b.c'", sql = "email_d")]
    pub g: Option<String>,
    #[col(default = "'2026-01-01'")]
    pub h: Option<chrono::NaiveDate>,
}

fn main() {}
