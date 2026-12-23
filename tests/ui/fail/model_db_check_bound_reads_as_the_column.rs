// covers: R-0302
// With `db_check`, a bound is read by the app as the field's type reads it
// and by the CHECK as the column's type does. An `f32` on `double
// precision` holds `0.7` as `0.699999988..`, below the column's `0.7`, so
// the app would take a value the CHECK refuses: a compile error at the
// bound. A bound both read alike, or one without `db_check`, passes.
use morm::model;

#[model]
pub struct Reading {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "double precision", min = 0.7, db_check)]
    pub level: f32,
    #[col(sql = "double precision", max = -0.1, db_check)]
    pub dip: f32,
    #[col(sql = "double precision", min = 0.5, max = 1e10, db_check)]
    pub alike: f32,
    #[col(sql = "double precision", min = 0.7)]
    pub app_only: f32,
}

fn main() {}
