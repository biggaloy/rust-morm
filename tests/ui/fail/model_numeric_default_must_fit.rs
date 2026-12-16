// covers: R-0367, R-0775, R-0161
// A numeric literal default reaches any type through `DefaultLiteral`, and a
// literal the type can't hold exactly is a compile error at the `default`:
// past its range, digits after the point on an integer, or a type that takes
// no number at all.
use morm::model;
use morm_tests::models::{Int8, Moment};

#[model]
pub struct Stock {
    #[col(pk)]
    pub id: Int8,
    #[col(default = "9223372036854775808")]
    pub too_big: Int8,
    #[col(default = "-9223372036854775808")]
    pub smallest: Int8,
    #[col(default = "1.5")]
    pub half: Int8,
    #[col(default = "2.0")]
    pub whole: Int8,
    #[col(default = "1")]
    pub at: Moment,
}

fn main() {}
