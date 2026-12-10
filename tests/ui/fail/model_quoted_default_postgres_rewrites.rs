// covers: R-0775, R-0367, T-0011
// A quoted default is read into `Default` and `new` only on a column that
// keeps text as written (`text`, `citext`, `json`, `varchar`, `bpchar`,
// `char(n)`, `varchar(n)`) or with no `sql` (S4-16). On any other type it's
// a non-literal default, so on a non-`Option` field it's a compile error.
// On Postgres 18.6 and 17.11: `jsonb default '{"b":1,  "a":2}'` stores
// `{"a": 2, "b": 1}`; `"char" default 'ab'` stores `a`; `hstore default
// 'a=>1, b=>x'` stores `"a"=>"1", "b"=>"x"`; and a domain over `char(3)`
// stores 'a' as 'a  '.
use morm::model;
use morm_tests::models::{Int8, Text};

#[model]
pub struct Rewritten {
    #[col(pk)]
    pub id: Int8,
    #[col(sql = "jsonb", default = r#"'{"b":1,  "a":2}'"#)]
    pub doc: Text,
    #[col(sql = "\"char\"", default = "'ab'")]
    pub flag: Text,
    #[col(sql = "hstore", default = "'a=>1, b=>x'")]
    pub pairs: Text,
    #[col(sql = "code3", default = "'a'")]
    pub code: Text,
    // An `Option` field leaves the default to the column, so it passes.
    #[col(sql = "jsonb", default = "'{}'")]
    pub extra: Option<Text>,
}

fn main() {}
