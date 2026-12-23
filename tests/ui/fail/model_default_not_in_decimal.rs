// covers: R-0367
// S6-17: Postgres 16 and later read an integer written in hex, octal or
// binary, or with `_` between digits; Postgres 15, which morm supports,
// doesn't, and morm's range check reads only decimal. So such a default is
// refused on every field, `Option` or not, with a message to write it in
// decimal: `0x186A0` (past `smallint`), `100_000`, `0o17` and `0b101`.
use morm::model;

#[model]
pub struct NotDecimal {
    #[col(pk)]
    pub id: i64,
    #[col(default = "0x186A0")]
    pub a: Option<i16>,
    #[col(default = "100_000")]
    pub b: Option<i32>,
    #[col(default = "0o17")]
    pub c: Option<i64>,
    #[col(default = "0b101")]
    pub d: Option<i16>,
    #[col(default = "0x10")]
    pub e: i16,
    #[col(default = "1_000")]
    pub f: i32,
    #[col(default = "0O17")]
    pub g: i64,
    #[col(default = "0B101")]
    pub h: i16,
}

fn main() {}
