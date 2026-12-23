// covers: R-0367
// S6-15: a literal default on an `Option` field, written out or behind an
// alias, on an `OrDefault` field or a `db_set` one, is checked to be of its
// column's kind, as the field written without `Option` is, since Postgres
// refuses the table otherwise: `true` on `smallint`, `5` on `boolean`, `'x'`
// on `smallint`.
use morm::model;

type OptS = Option<i16>;
type OptB = Option<bool>;

#[model]
pub struct Kinds {
    #[col(pk)]
    pub id: i64,
    #[col(default = "true")]
    pub a: Option<i16>,
    #[col(default = "5")]
    pub c: Option<bool>,
    #[col(default = "'x'")]
    pub e: Option<i16>,
    #[col(default = "true")]
    pub f: OptS,
    #[col(default = "5")]
    pub g: OptB,
    #[col(default = "'x'")]
    pub h: OptS,
    #[col(default = "true")]
    pub i: morm::OrDefault<i32>,
    #[col(db_set, default = "1")]
    pub j: bool,
}

fn main() {}
