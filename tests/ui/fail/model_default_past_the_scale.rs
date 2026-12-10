// covers: R-0775, R-0161
// Postgres rounds a literal default to the column's scale on the way in
// (`1.005` is stored as `1.01` in `numeric(12,2)`, `150` as `200` in
// `numeric(5,-2)`), so a literal with more digits after the point than the
// scale is a compile error at the `default`, on any field: the model's
// default would differ from what the database holds. What fits passes.
use morm::model;
use morm_tests::models::Int8;

#[model]
pub struct Price {
    #[col(pk)]
    pub id: Int8,
    #[col(sql = "numeric(12,2)", default = "1.005")]
    pub price: Int8,
    #[col(sql = "NUMERIC(4)", default = "2.5")]
    pub whole: Int8,
    #[col(sql = "numeric(5,-2)", default = "150")]
    pub hundreds: Int8,
    #[col(sql = "decimal(6,3)", default = "0.0005")]
    pub fee: Option<Int8>,
    #[col(sql = "numeric(12,2)", default = "1.500")]
    pub fits: Option<Int8>,
    // Every spelling Postgres takes for numeric(p, s) is read (S4-11).
    #[col(sql = "dec(12,2)", default = "1.005")]
    pub dec: Option<Int8>,
    #[col(sql = "\"pg_catalog\".numeric(12,2)", default = "1.005")]
    pub quoted_schema: Option<Int8>,
    #[col(sql = "numeric(12, '2')", default = "1.005")]
    pub string_scale: Option<Int8>,
    // One whose scale morm can't read is refused rather than missed.
    #[col(sql = "numeric(12, two)", default = "1")]
    pub unread: Option<Int8>,
}

fn main() {}
