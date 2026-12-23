// covers: R-1214, T-0280
// Step 13 (S13-10): the conversions R-1214 lists go one way only: a plain
// integer doesn't fit a `NonZero*` field, a `Numeric` doesn't fit a
// `Decimal` field, and a `NonZeroI64` doesn't fit a narrower `i32` one.
use std::num::{NonZeroI32, NonZeroI64};

use morm::{Decimal, Fits, Numeric};

fn fits<T, V: Fits<T>>(_: &V) {}

fn main() {
    fits::<NonZeroI32, _>(&5_i32);
    fits::<Decimal, _>(&Numeric::from(1_i32));
    fits::<i32, _>(&NonZeroI64::new(1).unwrap());
}
