// covers: R-0292, R-0302
// A literal `default` is checked against the field's `min`, `max` and
// `choices` as Postgres stores it (S9-10): a quoted number as the number,
// `NaN` against any bound, `Infinity` against `max` and `-Infinity` against
// `min`, and a bare number or boolean on a text field as the text Postgres
// writes. Quoted text the macro can't read as a number beside a bound is
// refused, saying why. `choices` over a type that rewrites text (`jsonb`,
// the one-byte `"char"`, `name`) is refused, with or without `db_check`.
use morm::model;

#[model]
pub struct Defaults {
    #[col(pk)]
    pub id: i64,
    #[col(default = "'0'", min = 1, db_check)]
    pub quoted_int: Option<i32>,
    #[col(sql = "integer", default = "'0'", min = 1)]
    pub quoted_on_integer: Option<i32>,
    #[col(default = "'NaN'", min = 0, db_check)]
    pub nan_default: Option<f64>,
    #[col(default = "'Infinity'", max = 10)]
    pub too_high: Option<f64>,
    #[col(default = "'-inf'", min = 0)]
    pub too_low: Option<f64>,
    #[col(default = "'0x10'", min = 1)]
    pub unread: Option<i64>,
    #[col(default = "5", choices = "5.0,6")]
    pub num_text: Option<String>,
    #[col(default = "true", choices = "yes,no")]
    pub flag_text: Option<String>,
    #[col(sql = "jsonb", choices = "a,b")]
    pub doc: String,
    #[col(sql = "\"char\"", choices = "a,b")]
    pub one_byte: String,
    #[col(sql = "name", choices = "a,b", db_check)]
    pub label: String,
}

fn main() {}
