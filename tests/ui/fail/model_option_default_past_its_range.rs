// covers: R-0367
// Step 06's open question (a): an integer literal default `Default` and `new`
// don't hold, on an `Option` field or a `db_set` one, is checked against the
// range Postgres stores, in each decimal form (S6-17 refuses the others), since
// the first insert that uses it fails otherwise: `100000` past `smallint`,
// `1e10` past `integer`, `-1` past an `Option<u8>`'s range CHECK (its column
// is `smallint`), and `100000` on a `db_set` `i16`, written out and behind an
// alias; past `bigint`, in full and as an exponent; and `0` on a `NonZero*`
// type, whose range CHECK refuses it; and `40000` on an `Option<i16>` on
// `integer`, past its range CHECK.
use morm::model;

type OptS = Option<i16>;

#[model]
pub struct Ranges {
    #[col(pk)]
    pub id: i64,
    #[col(default = "100000")]
    pub a: Option<i16>,
    #[col(default = "1e10")]
    pub b: Option<i32>,
    #[col(default = "-1")]
    pub c: Option<u8>,
    #[col(db_set, default = "100000")]
    pub d: i16,
    #[col(default = "-32769")]
    pub e: OptS,
    #[col(default = "256")]
    pub f: Option<u8>,
    #[col(default = "9223372036854775808")]
    pub g: Option<i64>,
    #[col(default = "1e40")]
    pub h: Option<i64>,
    #[col(default = "0")]
    pub i: Option<std::num::NonZeroI32>,
    #[col(default = "40000", sql = "integer")]
    pub j: Option<i16>,
}

fn main() {}
