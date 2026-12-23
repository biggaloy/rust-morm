#![allow(missing_docs, dead_code)]
use morm::model;
#[model]
pub struct P0 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "integer", default = "'1'::int4 OPERATOR(pg_catalog.+) 2", min = 1)]
    pub f: Option<i32>,
}
