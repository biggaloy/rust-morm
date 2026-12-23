//! What `#[model]` and `#[morm::columns]` write calls to: hidden, not public
//! API.
//!
//! - [`DefaultLiteral`]: how a numeric literal default reaches a field's type
//!   (R-0367). The macro reads `default = "0"` as a number and writes it
//!   through this trait, so it isn't limited to Rust's primitive types, and a
//!   const assertion refuses at compile time a literal the type can't hold
//!   exactly.
//! - [`DefaultText`]: how a quoted literal default reaches a field's type.
//!   Only morm's text types take one, as the text the field holds as written,
//!   and with no `sql`, [`keeps_text`] checks that the column the field's type
//!   maps to keeps it as written too (question 7).
//! - [`DefaultForUnsent`] and [`DefaultForModel`]: a field's type's `Default`,
//!   with a message that says why the field needs one.
//! - [`Wrapper`]: the type inside `OrDefault<T>` or `Option<T>`.
//! - [`FlatColumn`]: a `#[morm::columns]` set's field types, by position, so a
//!   model that flattens the set names them without resolving them itself.

use std::borrow::Cow;

use crate::values::OrDefault;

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

    /// Any number of digits: a float's, whose range [`Rounds`] checks.
    pub const ANY: Digits = Digits {
        whole: u32::MAX,
        scale: u32::MAX,
        total: u32::MAX,
    };
}

/// How a type holds a literal: exactly, or rounded to the nearest value of
/// a float, as Postgres rounds the same literal into `real` or `double
/// precision`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounds {
    /// Exactly, within the type's [`DefaultLiteral`] consts.
    Never,
    /// To the nearest `f32`.
    ToF32,
    /// To the nearest `f64`.
    ToF64,
}

/// Whether the literal, rounded to the nearest `f32` and `f64` (as Rust's
/// `parse` and Postgres's `float4in` and `float8in` both round), is a
/// finite value that isn't zero unless the literal is: the macro reads it
/// from the literal's text, so the check compares values, not digits
/// (S4-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatFit {
    /// It's a finite `f32`, not zero unless the literal is.
    pub f32: bool,
    /// It's a finite `f64`, not zero unless the literal is.
    pub f64: bool,
}

/// A type a numeric literal default can be read into: `default = "0"`, as
/// `#[model]` writes it into `Default` and `new` (R-0367).
///
/// An integer literal that fits a `u128` goes through [`int`](Self::int),
/// checked against [`BELOW_ZERO`](Self::BELOW_ZERO) and
/// [`ABOVE_ZERO`](Self::ABOVE_ZERO) at compile time; any other number,
/// written out in full with no exponent (`-12.5`, `0.001`), goes through
/// [`decimal`](Self::decimal), checked against [`DECIMAL`](Self::DECIMAL).
/// A float type sets [`ROUNDS`](Self::ROUNDS) instead, and a literal is
/// checked by its value: past the float's range, or so small it would be
/// zero, it's refused, as Postgres refuses it. morm implements it for Rust's
/// integer and float types; step 13 adds `Decimal` and `morm::Numeric`.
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
    /// Whether it rounds a literal as a float does, in place of the checks
    /// above.
    const ROUNDS: Rounds = Rounds::Never;
    /// The integer `-magnitude` or `magnitude`, already checked to fit.
    fn int(negative: bool, magnitude: u128) -> Self;
    /// The number `text`, such as `-12.5`, already checked to fit.
    fn decimal(text: &'static str) -> Self;
}

/// Whether a float of `rounds` holds a literal that fits as `fit` says.
const fn float_takes(rounds: Rounds, fit: FloatFit) -> Option<bool> {
    match rounds {
        Rounds::Never => None,
        Rounds::ToF32 => Some(fit.f32),
        Rounds::ToF64 => Some(fit.f64),
    }
}

/// Whether `T` holds the integer literal: exactly, or for a float, as a
/// finite value.
pub const fn takes_int<T: DefaultLiteral>(negative: bool, magnitude: u128, fit: FloatFit) -> bool {
    if let Some(takes) = float_takes(T::ROUNDS, fit) {
        return takes;
    }
    magnitude == 0
        || if negative {
            magnitude <= T::BELOW_ZERO
        } else {
            magnitude <= T::ABOVE_ZERO
        }
}

/// Whether `T` holds a number with `whole` digits before the point, `scale`
/// after it and `total` significant ones: exactly, or for a float, as a
/// finite value that isn't zero.
pub const fn takes_decimal<T: DefaultLiteral>(
    whole: u32,
    scale: u32,
    total: u32,
    fit: FloatFit,
) -> bool {
    if let Some(takes) = float_takes(T::ROUNDS, fit) {
        return takes;
    }
    let d = T::DECIMAL;
    whole <= d.whole && scale <= d.scale && total <= d.total
}

/// Whether `T` holds a literal as the column's own float, `column`, does:
/// `same` is the macro's answer to whether the literal's nearest `f32`,
/// widened, is its nearest `f64`. A type that rounds to `f32` on a `double
/// precision` column, which `f32` may sit on (R-1213), or to `f64` on a
/// `real` one, holds the literal rounded differently from the column unless
/// the two roundings agree (S4-17). Any other type is checked as before.
pub const fn rounds_as_column<T: DefaultLiteral>(column: Rounds, same: bool) -> bool {
    rounds_alike(T::ROUNDS, column, same)
}

/// [`rounds_as_column`] for a field that doesn't hold the literal, whose
/// type needn't take a numeric literal: its rounding is read from `cast`,
/// its `SqlType::CAST`, by [`cast_rounds`] (S4-25).
pub const fn cast_rounds_as_column(cast: &str, column: Rounds, same: bool) -> bool {
    rounds_alike(cast_rounds(cast), column, same)
}

/// Whether a type that rounds as `field` holds a literal as the float
/// column `column` does, `same` as for [`rounds_as_column`].
const fn rounds_alike(field: Rounds, column: Rounds, same: bool) -> bool {
    same || !matches!(
        (field, column),
        (Rounds::ToF32, Rounds::ToF64) | (Rounds::ToF64, Rounds::ToF32)
    )
}

/// How a type whose `SqlType::CAST` is `cast` rounds a number: `float4`
/// or `real` to the nearest `f32`, `float8` or `double precision` to the
/// nearest `f64`, and any other type not at all (S4-25).
pub const fn cast_rounds(cast: &str) -> Rounds {
    if same_text(cast, "float4") || same_text(cast, "real") {
        Rounds::ToF32
    } else if same_text(cast, "float8") || same_text(cast, "double precision") {
        Rounds::ToF64
    } else {
        Rounds::Never
    }
}

/// Whether `a` and `b` are the same text, in a const fn.
pub const fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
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
    ($($ty:ty: $rounds:ident);*) => {$(
        // A float rounds a literal to its nearest value, as Postgres rounds
        // the same literal into `real` or `double precision`, so only the
        // range is checked, by value: past it, Rust would give infinity or
        // zero where Postgres refuses the value (S4-11).
        impl DefaultLiteral for $ty {
            const BELOW_ZERO: u128 = u128::MAX;
            const ABOVE_ZERO: u128 = u128::MAX;
            const DECIMAL: Digits = Digits::ANY;
            const ROUNDS: Rounds = Rounds::$rounds;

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

float_literal!(f32: ToF32; f64: ToF64);

/// `Decimal`'s largest mantissa, 2^96 − 1.
#[cfg(feature = "decimal")]
const DECIMAL_MAX: u128 = (1 << 96) - 1;

/// The integer `-magnitude` or `magnitude`, checked to fit `Decimal`.
#[cfg(feature = "decimal")]
pub(crate) fn decimal_int(negative: bool, magnitude: u128) -> rust_decimal::Decimal {
    // At most 2^96 - 1, checked against ABOVE_ZERO and BELOW_ZERO.
    let m = i128::try_from(magnitude).unwrap_or(i128::MAX);
    rust_decimal::Decimal::from_i128_with_scale(if negative { -m } else { m }, 0)
}

/// R-1299: a literal default on `Decimal` is read exactly, and one past its
/// 28 significant digits is a compile error at the `default`, as it is for
/// Rust's own number types.
#[cfg(feature = "decimal")]
impl DefaultLiteral for rust_decimal::Decimal {
    const BELOW_ZERO: u128 = DECIMAL_MAX;
    const ABOVE_ZERO: u128 = DECIMAL_MAX;
    const DECIMAL: Digits = Digits {
        whole: 28,
        scale: 28,
        total: 28,
    };

    fn int(negative: bool, magnitude: u128) -> Self {
        decimal_int(negative, magnitude)
    }

    fn decimal(text: &'static str) -> Self {
        rust_decimal::Decimal::from_str_exact(text)
            .unwrap_or_else(|_| unreachable!("checked to fit at compile time: {text}"))
    }
}

/// R-1299: a literal default on `morm::Numeric` is read exactly; it holds
/// every number Postgres's `numeric` does, 131,072 digits before the point
/// and 16,383 after.
impl DefaultLiteral for crate::numeric::Numeric {
    const BELOW_ZERO: u128 = u128::MAX;
    const ABOVE_ZERO: u128 = u128::MAX;
    const DECIMAL: Digits = Digits {
        whole: 131_072,
        scale: 16_383,
        total: u32::MAX,
    };

    fn int(negative: bool, magnitude: u128) -> Self {
        numeric_int(negative, magnitude)
    }

    fn decimal(text: &'static str) -> Self {
        text.parse()
            .unwrap_or_else(|_| unreachable!("checked to fit at compile time: {text}"))
    }
}

/// The integer `-magnitude` or `magnitude` as a `Numeric`.
pub(crate) fn numeric_int(negative: bool, magnitude: u128) -> crate::numeric::Numeric {
    let n = crate::numeric::Numeric::from(magnitude);
    if negative && magnitude != 0 {
        format!("-{n}")
            .parse()
            .unwrap_or_else(|_| unreachable!("a negated integer is a number"))
    } else {
        n
    }
}

/// A type a quoted literal default can be read into: `default = "'new'"`,
/// as `#[model]` writes it into `Default` and `new` (R-0367). A quoted
/// default is the text the field holds, exactly as written, so only morm's
/// text types implement it: `String`, `&str`, `Box<str>` and `Cow<str>`. A
/// type that reads text as something else doesn't, so a quoted default on
/// it is a compile error: `serde_json::Value`'s `From<&str>` gives a JSON
/// string where the column holds the JSON the text spells, and a `Vec<u8>`
/// would hold `'\x41'` as four bytes where `bytea` decodes it to one
/// (question 7).
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't take a quoted `default`",
    label = "this field's type doesn't hold the quoted text as written",
    note = "a quoted default is text the field holds exactly as written, which only `String`, \
            `&str`, `Box<str>` and `Cow<str>` do; a type such as `serde_json::Value` or \
            `Vec<u8>` reads text as something else, so it wouldn't hold what the column does. \
            Write the field as `Option<T>` with `not_null` or as `morm::OrDefault<T>`, so the \
            database fills it, or mark it `db_set` if Postgres always sets it"
)]
pub trait DefaultText: Sized {
    /// The text, as written.
    fn text(text: &'static str) -> Self;
}

impl DefaultText for String {
    fn text(text: &'static str) -> Self {
        text.to_owned()
    }
}

impl DefaultText for &'static str {
    fn text(text: &'static str) -> Self {
        text
    }
}

impl DefaultText for Box<str> {
    fn text(text: &'static str) -> Self {
        text.into()
    }
}

impl DefaultText for Cow<'static, str> {
    fn text(text: &'static str) -> Self {
        Cow::Borrowed(text)
    }
}

/// Whether `cast`, a field type's `SqlType::CAST`, names a column type
/// Postgres keeps a quoted literal in exactly as written: `text`, `citext`,
/// `json`, or `varchar` or `bpchar` with no length (S4-16). With no `sql`
/// the column is the field type's own, and a quoted default `Default` and
/// `new` hold needs one of these (question 7).
pub const fn keeps_text(cast: &str) -> bool {
    const KEEPS: [&str; 5] = ["text", "citext", "json", "varchar", "bpchar"];
    let cast = cast.as_bytes();
    let mut i = 0;
    while i < KEEPS.len() {
        let name = KEEPS[i].as_bytes();
        if name.len() == cast.len() {
            let mut j = 0;
            while j < name.len() && name[j] == cast[j] {
                j += 1;
            }
            if j == name.len() {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Whether a literal default of `kind` (0 a bare number, 1 `true` or
/// `false`, 2 quoted text) is of the kind of `column`, a column type as
/// Postgres's catalog names it (`int2`, `numeric(20,0)`, `bool`, `text[]`),
/// for a field `Default` and `new` don't write it into (S6-15): a number
/// on a numeric column, a boolean on a `boolean` one, text on neither. A
/// type it doesn't know takes any literal.
pub const fn default_kind_fits(column: &str, kind: u8) -> bool {
    const NUMERIC: [&str; 6] = ["int2", "int4", "int8", "numeric", "float4", "float8"];
    const OTHER: [&str; 20] = [
        "bool",
        "text",
        "varchar",
        "bpchar",
        "\"char\"",
        "uuid",
        "bytea",
        "date",
        "timestamp",
        "timestamptz",
        "time",
        "timetz",
        "interval",
        "json",
        "jsonb",
        "bit",
        "varbit",
        "inet",
        "cidr",
        "macaddr",
    ];
    // The name before any `(..)` or `[]`.
    let bytes = column.as_bytes();
    let mut end = 0;
    while end < bytes.len() && bytes[end] != b'(' && bytes[end] != b'[' {
        end += 1;
    }
    let mut array = false;
    let mut i = end;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            array = true;
        }
        i += 1;
    }
    let (base, _) = bytes.split_at(end);
    let numeric = among(base, &NUMERIC);
    let known = numeric || among(base, &OTHER);
    let boolean = eq(base, b"bool");
    match kind {
        0 => !array && (numeric || !known),
        1 => !array && (boolean || !known),
        _ => array || !(numeric || boolean),
    }
}

/// Whether `name` is one of `names`.
const fn among(name: &[u8], names: &[&str]) -> bool {
    let mut i = 0;
    while i < names.len() {
        if eq(name, names[i].as_bytes()) {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether `a` and `b` are the same bytes.
const fn eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether an integer literal default, `-magnitude` or `magnitude` (`huge`
/// when it's past even a `u128`), is one Postgres stores on a field of
/// `kind` whose column is `column`, as Postgres's catalog names it, for a
/// field `Default` and `new` don't write it into (step 06's open question
/// (a)): within `int2`'s, `int4`'s or `int8`'s range on such a column, and
/// within an integer type's own range and off zero for a `NonZero*` type,
/// as the column's range CHECK holds it (R-0190, R-0198). A column of any
/// other type, or a field of another kind, sets no range here.
pub const fn int_default_fits(
    column: &str,
    kind: crate::infer::Kind,
    negative: bool,
    magnitude: u128,
    huge: bool,
) -> bool {
    /// Whether the literal is within `-below..=above`.
    const fn within(negative: bool, magnitude: u128, huge: bool, below: u128, above: u128) -> bool {
        !huge && magnitude <= if negative { below } else { above }
    }
    let bytes = column.as_bytes();
    let column_fits = if eq(bytes, b"int2") {
        within(negative, magnitude, huge, 1 << 15, (1 << 15) - 1)
    } else if eq(bytes, b"int4") {
        within(negative, magnitude, huge, 1 << 31, (1 << 31) - 1)
    } else if eq(bytes, b"int8") {
        within(negative, magnitude, huge, 1 << 63, (1 << 63) - 1)
    } else {
        true
    };
    let kind_fits = match kind {
        crate::infer::Kind::Int(info) => {
            within(negative, magnitude, huge, info.min.unsigned_abs(), info.max)
                && !(info.nonzero && magnitude == 0)
        }
        _ => true,
    };
    column_fits && kind_fits
}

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

/// An `Option` field leaves a literal default to the database: `Default` and
/// `new` give it `None` (R-0366), whatever the literal, as for `Option<T>`
/// written out. `#[model]` names the type as written, so this reaches an
/// `Option` behind a type alias too, which it can't tell from the spelling
/// (S6-9, S5-23).
impl<T> DefaultLiteral for Option<T> {
    const BELOW_ZERO: u128 = u128::MAX;
    const ABOVE_ZERO: u128 = u128::MAX;
    const DECIMAL: Digits = Digits::ANY;

    fn int(_: bool, _: u128) -> Self {
        None
    }

    fn decimal(_: &'static str) -> Self {
        None
    }
}

/// As for [`DefaultLiteral`]: `None`.
impl<T> DefaultText for Option<T> {
    fn text(_: &'static str) -> Self {
        None
    }
}

/// A type a `true` or `false` default can be read into: `bool`, or an
/// `Option`, which leaves it to the database (`None`), however the `Option`
/// is spelled (S6-9).
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't take a `true` or `false` `default`",
    label = "this field's type isn't `bool`"
)]
pub trait DefaultBool {
    /// The value `Default` and `new` give the field.
    fn boolean(b: bool) -> Self;
}

impl DefaultBool for bool {
    fn boolean(b: bool) -> Self {
        b
    }
}

impl<T> DefaultBool for Option<T> {
    fn boolean(_: bool) -> Self {
        None
    }
}

/// The type inside morm's field wrapper, or inside an `Option`.
pub trait Wrapper {
    /// `T` of `OrDefault<T>` or `Option<T>`.
    type Inner;
}

impl<T> Wrapper for OrDefault<T> {
    type Inner = T;
}

impl<T> Wrapper for Option<T> {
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

    /// What the macro reads from a literal that fits neither float, which
    /// an integer type ignores.
    const NO_FLOAT: FloatFit = FloatFit {
        f32: false,
        f64: false,
    };

    // covers: R-0367, R-0775
    #[test]
    fn integers_take_exactly_what_they_hold() {
        assert!(takes_int::<u8>(false, 255, NO_FLOAT));
        assert!(!takes_int::<u8>(false, 256, NO_FLOAT));
        assert!(!takes_int::<u8>(true, 1, NO_FLOAT));
        assert!(takes_int::<u8>(true, 0, NO_FLOAT), "-0 is 0");
        assert!(takes_int::<i8>(true, 128, NO_FLOAT));
        assert!(!takes_int::<i8>(true, 129, NO_FLOAT));
        assert!(!takes_int::<i8>(false, 128, NO_FLOAT));
        assert_eq!(i8::int(true, 128), i8::MIN);
        assert_eq!(i64::int(true, 5), -5);
        assert_eq!(i128::int(true, 1 << 127), i128::MIN);
        assert_eq!(u128::int(false, u128::MAX), u128::MAX);
        assert!(!takes_int::<u128>(true, 1, NO_FLOAT));
        let both = FloatFit {
            f32: true,
            f64: true,
        };
        assert!(
            !takes_int::<u8>(false, 256, both),
            "a float's fit is ignored"
        );
        assert!(
            !takes_decimal::<i32>(1, 1, 2, both),
            "no digits after the point"
        );
    }

    // covers: R-0367
    #[test]
    fn floats_take_numbers_in_their_range() {
        assert_eq!(f64::int(false, 0), 0.0);
        assert_eq!(f64::int(true, 3), -3.0);
        assert_eq!(f32::decimal("1.5"), 1.5);
        assert_eq!(f64::decimal("-0.001"), -0.001);
        // Each float reads its own fit, whatever the digits.
        let only_f64 = FloatFit {
            f32: false,
            f64: true,
        };
        assert!(takes_decimal::<f64>(309, 0, 309, only_f64));
        assert!(!takes_decimal::<f32>(39, 0, 39, only_f64));
        assert!(takes_int::<f64>(false, u128::MAX, only_f64));
        assert!(!takes_int::<f32>(false, u128::MAX, only_f64));
        assert!(!takes_int::<f64>(false, 1, NO_FLOAT));
    }

    // covers: R-0367, R-0775
    #[test]
    fn a_quoted_default_is_the_text_as_written() {
        assert_eq!(<String as DefaultText>::text(r"\x41 "), r"\x41 ");
        assert_eq!(<&str as DefaultText>::text("{}"), "{}");
        assert_eq!(&*<Box<str> as DefaultText>::text("x"), "x");
        assert!(matches!(
            <Cow<'_, str> as DefaultText>::text("y"),
            Cow::Borrowed("y")
        ));
        // With no `sql`, only a column type that keeps text as written.
        for cast in ["text", "citext", "json", "varchar", "bpchar"] {
            assert!(keeps_text(cast), "{cast}");
        }
        for cast in [
            "jsonb", "bytea", "char", "int8", "texts", "tex", "", "text[]",
        ] {
            assert!(!keeps_text(cast), "{cast}");
        }
    }

    // covers: R-0367, R-0775
    #[test]
    fn a_float_on_the_other_floats_column_needs_both_roundings_to_agree() {
        // S4-17: 0.1 on `double precision` is 0.1, and its nearest f32 is
        // 0.10000000149011612, so an f32 field there can't hold it.
        assert!(!rounds_as_column::<f32>(Rounds::ToF64, false));
        assert!(rounds_as_column::<f32>(Rounds::ToF64, true));
        assert!(!rounds_as_column::<f64>(Rounds::ToF32, false));
        // Each float on its own column, and a type that doesn't round.
        assert!(rounds_as_column::<f32>(Rounds::ToF32, false));
        assert!(rounds_as_column::<f64>(Rounds::ToF64, false));
        assert!(rounds_as_column::<i64>(Rounds::ToF64, false));
    }

    // covers: R-0367, R-0775
    #[test]
    fn a_field_that_doesnt_hold_the_literal_rounds_as_its_cast() {
        // S4-25: a type with no `DefaultLiteral` rounds as its `SqlType`.
        for cast in ["float4", "real"] {
            assert_eq!(cast_rounds(cast), Rounds::ToF32, "{cast}");
        }
        for cast in ["float8", "double precision"] {
            assert_eq!(cast_rounds(cast), Rounds::ToF64, "{cast}");
        }
        for cast in ["int8", "numeric", "float", "float4[]", "real ", "", "text"] {
            assert_eq!(cast_rounds(cast), Rounds::Never, "{cast}");
        }
        assert!(!cast_rounds_as_column("float4", Rounds::ToF64, false));
        assert!(cast_rounds_as_column("float4", Rounds::ToF64, true));
        assert!(!cast_rounds_as_column("float8", Rounds::ToF32, false));
        assert!(cast_rounds_as_column("float8", Rounds::ToF64, false));
        assert!(cast_rounds_as_column("float4", Rounds::ToF32, false));
        assert!(cast_rounds_as_column("int8", Rounds::ToF32, false));
    }

    // covers: R-0367
    #[test]
    fn a_literal_default_is_of_its_columns_kind() {
        const { assert!(!default_kind_fits("bool", 0)) };
        for (column, number, boolean, text) in [
            ("int2", true, false, false),
            ("numeric(20,0)", true, false, false),
            ("float8", true, false, false),
            ("bool", false, true, false),
            ("text", false, false, true),
            ("varchar", false, false, true),
            ("jsonb", false, false, true),
            ("uuid", false, false, true),
            ("timestamptz", false, false, true),
            ("int4[]", false, false, true),
            ("email_d", true, true, true),
            ("hstore", true, true, true),
        ] {
            assert_eq!(default_kind_fits(column, 0), number, "{column} number");
            assert_eq!(default_kind_fits(column, 1), boolean, "{column} bool");
            assert_eq!(default_kind_fits(column, 2), text, "{column} text");
        }
    }

    // covers: R-0367
    #[test]
    fn an_integer_default_is_within_its_columns_range() {
        use crate::infer::{Kind, Ranged};
        use std::num::NonZeroI32;
        const {
            assert!(!int_default_fits(
                "int2",
                Kind::Other,
                false,
                100_000,
                false
            ))
        };
        let fits = |column, kind, value: i128| {
            int_default_fits(column, kind, value < 0, value.unsigned_abs(), false)
        };
        for (column, kind, low, high) in [
            ("int2", <i16 as Ranged>::KIND, -32_768, 32_767),
            (
                "int4",
                <i32 as Ranged>::KIND,
                i128::from(i32::MIN),
                i128::from(i32::MAX),
            ),
            (
                "int8",
                <i64 as Ranged>::KIND,
                i128::from(i64::MIN),
                i128::from(i64::MAX),
            ),
            ("int2", <u8 as Ranged>::KIND, 0, 255),
            ("int4", <i16 as Ranged>::KIND, -32_768, 32_767),
            (
                "int4",
                Kind::Other,
                i128::from(i32::MIN),
                i128::from(i32::MAX),
            ),
            ("int8", <u32 as Ranged>::KIND, 0, i128::from(u32::MAX)),
            (
                "numeric(20,0)",
                <u64 as Ranged>::KIND,
                0,
                i128::from(u64::MAX),
            ),
        ] {
            assert!(fits(column, kind, low), "{column} {low}");
            assert!(fits(column, kind, high), "{column} {high}");
            assert!(!fits(column, kind, low - 1), "{column} {}", low - 1);
            assert!(!fits(column, kind, high + 1), "{column} {}", high + 1);
        }
        // `0` on a `NonZero*` type, which its range CHECK refuses.
        assert!(!fits("int4", <NonZeroI32 as Ranged>::KIND, 0));
        assert!(fits("int4", <NonZeroI32 as Ranged>::KIND, 1));
        // Past a `u128`, on a column or type with a range.
        assert!(!int_default_fits(
            "int8",
            Kind::Other,
            false,
            u128::MAX,
            true
        ));
        assert!(!int_default_fits(
            "float8",
            <u128 as Ranged>::KIND,
            false,
            u128::MAX,
            true
        ));
        // No range: another column type, and a field of another kind.
        for column in ["float8", "numeric", "text", "email_d"] {
            assert!(
                int_default_fits(column, Kind::Other, true, u128::MAX, true),
                "{column}"
            );
        }
    }
}
