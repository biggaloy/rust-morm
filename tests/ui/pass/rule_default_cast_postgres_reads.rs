// covers: R-0292, R-0302
//! Cast defaults beside a rule that Postgres reads as the rules do compile.
//! A default that only contains a cast, in a call or beside an operator, is
//! no cast and stays unchecked, as `now()` does (S9-15): a sequence default
//! as Postgres writes it, `nextval('seq'::regclass)`, and `'a'::text ||
//! 'b'`, and one using the explicit operator syntax, `OPERATOR(..)`
//! (S9-17). Postgres's own name for a list of a built-in type, `_text`, is
//! read as that list, `text[]` (S9-16), with an `sql` and without one,
//! where the column is the one a `Vec<String>` maps to. A `--` comment
//! ends at a carriage return, so what follows it is read (S9-20): `5 -- c`,
//! a carriage return, `+ 100` is an expression and stays unchecked.
#![deny(warnings, missing_docs)]

use morm::model;

/// Defaults that only contain a cast, and casts to `_text`.
#[model]
pub struct CastsPostgresReads {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// A sequence default, as Postgres writes it.
    #[col(sql = "bigint", default = "nextval('p1_seq'::regclass)", min = 1)]
    pub from_seq: Option<i64>,
    /// The same with no `sql`.
    #[col(default = "nextval('p1_seq'::regclass)", min = 1)]
    pub from_seq_own: Option<i64>,
    /// A cast as one operand of `||`.
    #[col(sql = "text", default = "'a'::text || 'b'", len = "1..")]
    pub joined: Option<String>,
    /// A cast inside a call, with `db_check`.
    #[col(sql = "integer", default = "coalesce('5'::integer, 1)", min = 1, db_check)]
    pub in_a_call: Option<i32>,
    /// A cast beside Postgres's explicit operator syntax (S9-17).
    #[col(sql = "integer", default = "'1'::int4 OPERATOR(pg_catalog.+) 2", min = 1)]
    pub explicit_operator: Option<i32>,
    /// A `--` comment ended by a carriage return, then more expression
    /// (S9-20): Postgres stores 105.
    #[col(sql = "integer", default = "5 -- c\r+ 100", min = 10)]
    pub after_carriage_return: Option<i32>,
    /// The same, where the first literal alone would pass: Postgres stores 5.
    #[col(sql = "integer", default = "50 -- c\r- 45", min = 10)]
    pub after_carriage_return_minus: Option<i32>,
    /// `_text` on a `Vec<String>` with no `sql`.
    #[col(default = "'{}'::_text", len = "..=3")]
    pub underscore_list: Option<Vec<String>>,
    /// `pg_catalog._text` on a `text[]` column, with `db_check`.
    #[col(sql = "text[]", default = "'{a}'::pg_catalog._text", len = "1..", db_check)]
    pub underscore_on_text_list: Option<Vec<String>>,
}

fn main() {}
