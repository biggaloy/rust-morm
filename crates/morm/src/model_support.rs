//! What `#[model]` and `#[morm::columns]` write calls to: hidden, not public
//! API.
//!
//! - [`DefaultLiteral`]: how a numeric literal default reaches a field's type
//!   (R-0367). The macro reads `default = "0"` as a number and writes it
//!   through this trait, so it isn't limited to Rust's primitive types, and a
//!   const assertion refuses at compile time a literal the type can't hold
//!   exactly.
//! - [`DefaultForUnsent`] and [`DefaultForModel`]: a field's type's `Default`,
//!   with a message that says why the field needs one.
//! - [`Wrapper`]: the type inside `OrDefault<T>` and `WriteOnly<T>`.
//! - [`FlatColumn`]: a `#[morm::columns]` set's field types, by position, so a
//!   model that flattens the set names them without resolving them itself.

use crate::values::{OrDefault, WriteOnly};

/// The digits a type holds exactly in a literal default with a point or an
/// exponent, counted after the macro writes it out in full (`1.50e2` is
/// `150`, `0.050` is `0.05`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digits {
    /// The most digits before the point, leading zeros left out.
    pub whole: u32,
    /// The most digits after the point, trailing zeros left out.
    pub scale: u32,
    /// The most significant digits in all, from the first that isn't zero
    /// to the last that isn't zero.
    pub total: u32,
}

impl Digits {
    /// No literal with digits after the point: an integer type's.
    pub const NONE: Digits = Digits {
        whole: 0,
        scale: 0,
        total: 0,
    };
}

/// A type a numeric literal default can be read into: `default = "0"`, as
/// `#[model]` writes it into `Default` and `new` (R-0367).
///
/// An integer literal that fits a `u128` goes through [`int`](Self::int),
/// checked against [`BELOW_ZERO`](Self::BELOW_ZERO) and
/// [`ABOVE_ZERO`](Self::ABOVE_ZERO) at compile time; any other number,
/// written out in full with no exponent (`-12.5`, `0.001`), goes through
/// [`decimal`](Self::decimal), checked against [`DECIMAL`](Self::DECIMAL).
/// morm implements it for Rust's integer and float types; step 13 adds
/// `Decimal` and `morm::Numeric`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't take a numeric literal `default`",
    label = "this field's type has no way to read the number",
    note = "Rust's integers and floats take one, and so do `Decimal` and `morm::Numeric`; for \
            another type, write the column's default without a literal, as `Option<T>` with \
            `not_null` or as `morm::OrDefault<T>`, so the database fills it"
)]
pub trait DefaultLiteral: Sized {
    /// The largest magnitude of a negative integer it holds exactly.
    const BELOW_ZERO: u128;
    /// The largest integer it holds exactly.
    const ABOVE_ZERO: u128;
    /// What it holds of a number with digits after the point.
    const DECIMAL: Digits;
    /// The integer `-magnitude` or `magnitude`, already checked to fit.
    fn int(negative: bool, magnitude: u128) -> Self;
    /// The number `text`, such as `-12.5`, already checked to fit.
    fn decimal(text: &'static str) -> Self;
}

/// Whether `T` holds the integer literal exactly.
pub const fn takes_int<T: DefaultLiteral>(negative: bool, magnitude: u128) -> bool {
    magnitude == 0
        || if negative {
            magnitude <= T::BELOW_ZERO
        } else {
            magnitude <= T::ABOVE_ZERO
        }
}

/// Whether `T` holds a number with `whole` digits before the point, `scale`
/// after it and `total` significant ones.
pub const fn takes_decimal<T: DefaultLiteral>(whole: u32, scale: u32, total: u32) -> bool {
    let d = T::DECIMAL;
    whole <= d.whole && scale <= d.scale && total <= d.total
}

macro_rules! int_literal {
    ($($ty:ty),*) => {$(
        impl DefaultLiteral for $ty {
            const BELOW_ZERO: u128 = (<$ty>::MIN as i128).unsigned_abs();
            const ABOVE_ZERO: u128 = <$ty>::MAX as u128;
            const DECIMAL: Digits = Digits::NONE;

            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            fn int(negative: bool, magnitude: u128) -> Self {
                // Checked to fit, so `-(MIN as u128)` comes back as MIN.
                let v = magnitude as $ty;
                if negative { v.wrapping_neg() } else { v }
            }

            fn decimal(_: &'static str) -> Self {
                unreachable!("an integer type holds no digits after the point")
            }
        }
    )*};
}

int_literal!(i8, i16, i32, i64, i128, u8, u16, u32, u64);

impl DefaultLiteral for u128 {
    const BELOW_ZERO: u128 = 0;
    const ABOVE_ZERO: u128 = u128::MAX;
    const DECIMAL: Digits = Digits::NONE;

    fn int(_: bool, magnitude: u128) -> Self {
        magnitude
    }

    fn decimal(_: &'static str) -> Self {
        unreachable!("an integer type holds no digits after the point")
    }
}

macro_rules! float_literal {
    ($($ty:ty: $whole:literal, $scale:literal);*) => {$(
        // A float rounds a literal to its nearest value, as Postgres rounds
        // the same literal into `real` or `double precision`, so only the
        // range is checked: past it, Rust would give infinity or zero where
        // Postgres refuses the value.
        impl DefaultLiteral for $ty {
            const BELOW_ZERO: u128 = u128::MAX;
            const ABOVE_ZERO: u128 = u128::MAX;
            const DECIMAL: Digits = Digits { whole: $whole, scale: $scale, total: u32::MAX };

            #[allow(clippy::cast_precision_loss)]
            fn int(negative: bool, magnitude: u128) -> Self {
                let v = magnitude as $ty;
                if negative { -v } else { v }
            }

            fn decimal(text: &'static str) -> Self {
                text.parse().expect("#[model] writes a number")
            }
        }
    )*};
}

float_literal!(f32: 38, 45; f64: 308, 324);

/// The type's `Default`, for a field `#[model]` fills itself: one `new`
/// doesn't take, or a `deprecated` one it never reads.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no `Default`, which `#[model]` needs for this field",
    label = "this field's type needs `Default`",
    note = "`new` and `Default` fill a `db_set`, `identity`, `generated` or `expr` field with \
            its type's `Default` until Postgres sets it, and reads fill a `deprecated` field \
            with it; implement `Default` for the type, as `morm::Timestamp` has the epoch"
)]
pub trait DefaultForUnsent: Sized {
    /// `Default::default()`.
    fn unsent() -> Self;
}

impl<T: Default> DefaultForUnsent for T {
    fn unsent() -> Self {
        T::default()
    }
}

/// The type's `Default`, for a field the model's generated `Default` fills
/// and `new` takes as an argument.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no `Default`, which the model's generated `Default` needs for this field",
    label = "this field's type needs `Default`",
    note = "add `no_default` to the model, so it has no `Default` and `new` takes this field, \
            or give the column a literal default"
)]
pub trait DefaultForModel: Sized {
    /// `Default::default()`.
    fn model_default() -> Self;
}

impl<T: Default> DefaultForModel for T {
    fn model_default() -> Self {
        T::default()
    }
}

/// The type inside one of morm's field wrappers.
pub trait Wrapper {
    /// `T` of `OrDefault<T>` or `WriteOnly<T>`.
    type Inner;
}

impl<T> Wrapper for OrDefault<T> {
    type Inner = T;
}

impl<T> Wrapper for WriteOnly<T> {
    type Inner = T;
}

/// The type of a `#[morm::columns]` set's field number `I`, counting from 0.
pub trait FlatColumn<const I: usize> {
    /// The field's type.
    type Ty;
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0367, R-0775
    #[test]
    fn integers_take_exactly_what_they_hold() {
        assert!(takes_int::<u8>(false, 255));
        assert!(!takes_int::<u8>(false, 256));
        assert!(!takes_int::<u8>(true, 1));
        assert!(takes_int::<u8>(true, 0), "-0 is 0");
        assert!(takes_int::<i8>(true, 128));
        assert!(!takes_int::<i8>(true, 129));
        assert!(!takes_int::<i8>(false, 128));
        assert_eq!(i8::int(true, 128), i8::MIN);
        assert_eq!(i64::int(true, 5), -5);
        assert_eq!(i128::int(true, 1 << 127), i128::MIN);
        assert_eq!(u128::int(false, u128::MAX), u128::MAX);
        assert!(!takes_int::<u128>(true, 1));
        assert!(!takes_decimal::<i32>(1, 1, 2), "no digits after the point");
    }

    // covers: R-0367
    #[test]
    fn floats_take_numbers_in_their_range() {
        assert_eq!(f64::int(false, 0), 0.0);
        assert_eq!(f64::int(true, 3), -3.0);
        assert_eq!(f32::decimal("1.5"), 1.5);
        assert_eq!(f64::decimal("-0.001"), -0.001);
        assert!(takes_decimal::<f64>(3, 2, 5));
        assert!(!takes_decimal::<f64>(309, 0, 309), "past f64::MAX");
        assert!(!takes_decimal::<f32>(39, 0, 39), "past f32::MAX");
        assert!(takes_decimal::<f32>(38, 0, 1));
    }
}
