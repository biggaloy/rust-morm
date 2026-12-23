// covers: R-0330, T-0030
// S6-13: Postgres 18 names each NOT NULL column's constraint
// `{table}_{column}_not_null`, so a foreign key, CHECK or unique constraint
// of that name is refused, on a column whose type is written as `Option`
// with `not_null` (in the macro) or isn't written as one (in a const
// assertion, since an alias may hide an `Option`). A nullable column, an
// `Option` behind an alias included, has none, so `b`'s CHECK compiles.
use morm::model;

type OptI = Option<i32>;

#[model(table = "nn")]
pub struct Nn {
    #[col(pk)]
    pub id: i64,
    #[col(fk = Nn::id, fk_name = "nn_a_not_null")]
    pub a: i64,
    #[col(check = "b > 0", check_name = "nn_b_not_null")]
    pub b: OptI,
}

#[model(table = "nn2")]
pub struct Nn2 {
    #[col(pk)]
    pub id: i64,
    #[col(not_null, default = "1", check = "c > 0", check_name = "nn2_c_not_null")]
    pub c: Option<i32>,
}

fn main() {}
