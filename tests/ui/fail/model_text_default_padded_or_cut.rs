// covers: R-0775, R-0161
// Postgres pads a quoted default to a `char(n)`'s length and cuts one past a
// `char(n)`'s or `varchar(n)`'s length when only spaces are past it (on
// Postgres 18.6 and 17.11, `char(3) default 'a'` stores `a  `, and
// `varchar(3) default 'abc   '` stores `abc`), so a quoted default it would
// pad or cut is a compile error at the `default`, in any spelling of the
// type, on any field: the model's default would differ from what the
// database holds. Characters are counted, not bytes.
use morm::model;
use morm_tests::models::{Int8, Text};

#[model]
pub struct Codes {
    #[col(pk)]
    pub id: Int8,
    #[col(sql = "char(3)", default = "'a'")]
    pub padded: Text,
    #[col(sql = "character(3)", default = "'abc   '")]
    pub cut: Text,
    #[col(sql = "char", default = "'ab'")]
    pub bare: Option<Text>,
    #[col(sql = "\"pg_catalog\".bpchar(2)", default = "'é'")]
    pub bpchar: Text,
    #[col(sql = "varchar(3)", default = "'abc   '")]
    pub varchar: Text,
    #[col(sql = "national character varying(3)", default = "'abcd'")]
    pub national: Option<Text>,
    #[col(sql = "varchar(n)", default = "'a'")]
    pub unread: Text,
    // What Postgres keeps as written passes.
    #[col(sql = "char(3)", default = "'ab '")]
    pub fits: Text,
    #[col(sql = "char(3)", default = "'ééé'")]
    pub wide: Text,
    #[col(sql = "varchar(3)", default = "'a'")]
    pub short: Text,
    #[col(sql = "varchar", default = "'abc   '")]
    pub unlimited: Text,
}

fn main() {}
