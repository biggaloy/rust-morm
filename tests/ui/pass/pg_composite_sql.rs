// Step 56, S56-12: `#[pg_composite(sql = "..")]` on fields whose types carry
// their attributes' types, beside a field with none, compiles with no
// warning.
// covers: R-1308, T-0346
#![deny(warnings)]

use morm::{PgComposite, PgEnum};

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrderState {
    #[default]
    New,
}

#[derive(PgComposite, Clone, Debug)]
pub struct Stamps {
    #[pg_composite(sql = "timestamptz")]
    pub at: morm::Timestamp,
    #[pg_composite(sql = "timestamptz")]
    pub naive: time::PrimitiveDateTime,
    #[pg_composite(sql = "timestamp")]
    pub plain: time::PrimitiveDateTime,
    #[pg_composite(sql = "date")]
    pub day: Option<time::Date>,
    #[pg_composite(sql = "time")]
    pub clock: time::Time,
    #[pg_composite(sql = "date[]")]
    pub days: Vec<time::Date>,
    #[pg_composite(sql = "bigint")]
    pub n: i32,
    #[pg_composite(sql = "citext")]
    pub name: String,
    #[pg_composite(sql = "order_state")]
    pub state: OrderState,
    #[pg_composite(sql = "numeric")]
    pub big: u128,
    #[pg_composite(sql = "float4")]
    pub small: f32,
    #[pg_composite(sql = "float8")]
    pub ratio: f64,
    pub free: i16,
}

fn main() {}
