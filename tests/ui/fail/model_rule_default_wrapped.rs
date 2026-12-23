// covers: R-0292, R-0302
// A default is read as Postgres reads its expression (S9-18): comments are
// space and parentheses around the whole default are peeled, so a wrapped
// or commented literal cast, or a wrapped or commented plain literal, is
// checked against the rules like the bare one. A `--` comment ends at a
// carriage return as at a newline (S9-20).
use morm::model;

#[model]
pub struct Wrapped {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "integer", default = "('5'::integer)", min = 10)]
    pub paren_cast: Option<i32>,
    #[col(sql = "integer", default = "(CAST('5' AS integer))", min = 10)]
    pub paren_cast_form: Option<i32>,
    #[col(sql = "integer", default = "CAST('5' AS integer) -- five", min = 10)]
    pub line_comment: Option<i32>,
    #[col(sql = "integer", default = "/* five */ CAST('5' AS integer)", min = 10)]
    pub block_comment: Option<i32>,
    #[col(sql = "integer", default = "integer '5' -- five", min = 10)]
    pub typed_form: Option<i32>,
    #[col(sql = "integer", default = "(5)", min = 10)]
    pub paren_literal: Option<i32>,
    #[col(sql = "integer", default = "5 -- five", min = 10)]
    pub commented_literal: Option<i32>,
    #[col(sql = "integer", default = "5 -- c\r", min = 10)]
    pub carriage_return: Option<i32>,
}

fn main() {}
