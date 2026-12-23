// covers: R-0176, R-0292
// A `min` or `max` is the literal as the field's type holds it, so one the
// type can't hold exactly (a float: as a finite value) is a compile error
// at the rule, as a literal `default` is. What fits passes.
use morm::model;

#[model]
pub struct Order {
    #[col(pk)]
    pub id: i64,
    #[col(min = -1)]
    pub small: u8,
    #[col(max = 256)]
    pub byte: u8,
    #[col(min = 0.5)]
    pub whole: i32,
    #[col(max = 1e39)]
    pub single: f32,
    #[col(min = 1e-50)]
    pub tiny: f32,
    #[col(min = 0, max = 255)]
    pub fits: u8,
    #[col(min = -1e300, max = 1e300)]
    pub wide: f64,
}

fn main() {}
