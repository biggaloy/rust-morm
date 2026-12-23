// covers: R-0176, R-0292, R-0302
// A text's `len` is refused where Postgres measures the column otherwise
// (a `char(n)` column, S9-2; `jsonb`, which rewrites text, with or without
// `db_check`, review 2's question), where a `db_check` CHECK would be SQL
// Postgres refuses (a type morm doesn't know, S9-3), and where a
// literal `default` breaks it (S9-4). A list's `len` counts elements, which
// every array column measures alike, so `char(3)[]` and `ltree[]` compile.
use morm::model;

#[model]
pub struct Code {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "char(4)", len = "3..=4")]
    pub code: String,
    #[col(sql = "jsonb", len = "..=8", db_check)]
    pub doc: String,
    #[col(sql = "ltree", len = "1..", db_check)]
    pub path: String,
    #[col(default = "'x'", len = "2..")]
    pub word: Option<String>,
    #[col(sql = "char(3)[]", len = "1..=3", db_check)]
    pub codes: Vec<String>,
    #[col(sql = "ltree[]", len = "..=2", db_check)]
    pub paths: Vec<String>,
    #[col(sql = "jsonb", len = "..=8")]
    pub loose: String,
    #[col(sql = "citext", len = "1..=8", db_check)]
    pub name: String,
}

fn main() {}
