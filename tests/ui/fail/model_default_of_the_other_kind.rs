// covers: R-0775, R-0161
// A bare number on a text column, or a quoted literal on a `numeric`
// column, is a compile error at the `default`, on any field (question 6):
// Postgres turns one kind into the other by its own rules, which a field's
// type may not follow. On Postgres 18.6 and 17.11, `text default 1.50`
// stores '1.50', `char(3) default 1` stores '1  ', and `numeric(12,2)
// default '1.005'` stores 1.01.
use morm::model;
use morm_tests::models::{Int8, Text};

#[model]
pub struct Mixed {
    #[col(pk)]
    pub id: Int8,
    #[col(sql = "text", default = "1.50")]
    pub note: Text,
    #[col(sql = "char(3)", default = "1")]
    pub code: Text,
    #[col(sql = "character varying(5)", default = "1.50")]
    pub label: Option<Text>,
    #[col(sql = "numeric(12,2)", default = "'1.005'")]
    pub price: Int8,
    #[col(sql = "numeric", default = "'1'")]
    pub count: Option<Int8>,
    // Each kind on its own column passes.
    #[col(sql = "text", default = "'1.50'")]
    pub quoted: Text,
    #[col(sql = "numeric", default = "1")]
    pub bare: Int8,
}

fn main() {}
