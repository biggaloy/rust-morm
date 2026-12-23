//! Step 09, declarative rules and `clean` (R-0291, R-0292, R-0295, R-0302):
//! what `#[model]` writes calls to. Hidden, not public API.
//!
//! `#[col(min = 1, max = 100)]`, `len = "3..=65"`, `choices = "a,b"` and
//! `clean = "path"` (with `blocking` beside it for a slow one) are read by
//! the macro, which writes each model's [`Rules`] impl: one comparison or
//! `match` per rule, written inline in the model's own code, and a direct
//! call of each `clean` function by its path. Nothing is looked up or called
//! through a pointer at run time, and a field with no rules adds no code; a
//! model with none gets an empty impl, whose defaults do nothing.
//!
//! Each column's rules are also reachable on their own, through
//! [`FieldRules`] on the column's marker type, for what checks or cleans one
//! value at a time: an update's `.set()`, `changes.set` and a view.
//!
//! When the rules and `clean` run in a write is step 24's. Here they're
//! functions it calls: [`check`] for the rules, [`Rules::clean`] and
//! [`Rules::clean_blocking`] for `clean`, each the sum of the fields'
//! [`FieldRules`]; [`check_field`] and [`clean_field`] for one value; and
//! [`CleanNow`], which a column whose `clean` is `blocking` lacks, so a call
//! that would run it where the value is set doesn't compile.

use std::borrow::Cow;

use crate::Result;
use crate::column::Column;
use crate::error::ValidationErrors;
use crate::model_support::{DefaultLiteral, FloatFit, takes_decimal, takes_int};
use crate::values::OrDefault;

/// A model's declarative rules and `clean` functions, which `#[model]`
/// implements for every model. Each method's default does nothing, and a
/// model without rules gets the defaults only.
pub trait Rules {
    /// Whether any field has a `min`, `max`, `len` or `choices` rule.
    const RULES: bool = false;
    /// Whether any field has a `clean` without `blocking`.
    const CLEAN: bool = false;
    /// Whether any field has a `clean` marked `blocking`.
    const CLEAN_BLOCKING: bool = false;

    /// Adds a [`FieldError`](crate::FieldError) to `errors` for each rule
    /// the row breaks, in field order and, within a field, in the order
    /// `min`, `max`, `len`, `choices`.
    #[inline]
    fn check_rules(&self, errors: &mut ValidationErrors) {
        let _ = errors;
    }

    /// Runs each `clean` not marked `blocking`, in field order, replacing
    /// each field with what its function returns. The first error is
    /// returned; that field then holds its type's `Default`, because the
    /// function took the value, and the fields after it aren't cleaned.
    #[inline]
    fn clean(&mut self) -> Result<()> {
        Ok(())
    }

    /// [`clean`](Self::clean) for the fields whose `clean` is marked
    /// `blocking`, which step 24 runs off the async threads.
    #[inline]
    fn clean_blocking(&mut self) -> Result<()> {
        Ok(())
    }
}

/// One column's rules and `clean`, which `#[model]` implements on the
/// column's marker type (`C` in `Column<M, T, C>`) for every column `F`
/// holds, `T` the field's type: with every default for a column without
/// them. A model's [`Rules`] is the sum of its columns'.
pub trait FieldRules<T> {
    /// Whether the column has a `min`, `max`, `len` or `choices` rule.
    const RULES: bool = false;
    /// Whether the column has a `clean`.
    const CLEAN: bool = false;
    /// Whether that `clean` is marked `blocking`, to run off the async
    /// threads.
    const BLOCKING: bool = false;

    /// Adds a [`FieldError`](crate::FieldError) to `errors` for each rule
    /// `value` breaks, in the order `min`, `max`, `len`, `choices`.
    #[inline]
    fn check(value: &T, errors: &mut ValidationErrors) {
        let _ = (value, errors);
    }

    /// `value` through the column's `clean` function, blocking or not, or
    /// `value` itself when it has none.
    #[inline]
    fn clean(value: T) -> Result<T> {
        Ok(value)
    }
}

/// A base's field's `clean`, resolved where the base is written, as its
/// type is through [`BaseField`](crate::schema_support::BaseField)
/// (R-0141, S6-21): `#[morm::base]` implements it for each of its fields
/// with a `clean`, inherited ones through its parent's, and a model's
/// [`FieldRules`] for that field calls it. `I` is the field's position in
/// the base.
pub trait BaseClean<const I: usize>: crate::schema_support::BaseField<I> {
    /// `value` through the field's `clean` function.
    fn clean(value: Self::Ty) -> Result<Self::Ty>;
}

/// A column whose `clean`, if it has one, isn't `blocking`, so it may run
/// where a value is set: `#[model]` implements it on every column's marker
/// type but those.
#[diagnostic::on_unimplemented(
    message = "the column `{Self}` has a `blocking` `clean`, which can't run as its value is set",
    label = "a column with a `blocking` `clean`",
    note = "a `blocking` `clean` runs off the async threads: use `changes.set_blocking(..).await`"
)]
pub trait CleanNow {}

/// Adds an error to `errors` for each rule `value` breaks, as `column`'s
/// rules say: for a view's field, or a value set on its own.
#[inline]
pub fn check_field<M, T, C: FieldRules<T>>(
    column: Column<M, T, C>,
    value: &T,
    errors: &mut ValidationErrors,
) {
    let _ = column;
    C::check(value, errors);
}

/// `value` through `column`'s `clean`, or `value` itself when it has none.
#[inline]
pub fn clean_field<M, T, C: FieldRules<T>>(column: Column<M, T, C>, value: T) -> Result<T> {
    let _ = column;
    C::clean(value)
}

/// Checks `row`'s rules: `Ok` when it keeps them all, or else
/// `Error::Validation` with one error per broken rule. Allocates nothing
/// unless a rule is broken.
#[inline]
pub fn check<M: Rules>(row: &M) -> Result<()> {
    if !M::RULES {
        return Ok(());
    }
    let mut errors = ValidationErrors::new();
    row.check_rules(&mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.into())
    }
}

/// A field type rules can read: the value the rules check, or `None` where
/// there's nothing to check, as for `None` and `OrDefault::Default`, which
/// leave the column `NULL` or to the database.
#[diagnostic::on_unimplemented(
    message = "`{Self}` takes no `min`, `max`, `len` or `choices`",
    label = "a rule on this field's type",
    note = "`min` and `max` take Rust's integers and floats, `len` and `choices` text \
            (`String`, `Box<str>`, `Cow<str>`), and `len` a `Vec<T>` too, each also inside \
            `Option` or `morm::OrDefault`; for another type, check it in a `clean` function"
)]
pub trait Ruled {
    /// The value checked.
    type Value: ?Sized;
    /// The value, if there is one to check.
    fn ruled(&self) -> Option<&Self::Value>;
}

macro_rules! ruled_self {
    ($($ty:ty),*) => {$(
        impl Ruled for $ty {
            type Value = $ty;
            #[inline]
            fn ruled(&self) -> Option<&$ty> {
                Some(self)
            }
        }
    )*};
}

ruled_self!(
    i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, f32, f64, str
);

macro_rules! ruled_text {
    ($($ty:ty),*) => {$(
        impl Ruled for $ty {
            type Value = str;
            #[inline]
            fn ruled(&self) -> Option<&str> {
                Some(self)
            }
        }
    )*};
}

ruled_text!(String, Box<str>, Cow<'_, str>);

impl<T> Ruled for [T] {
    type Value = [T];
    #[inline]
    fn ruled(&self) -> Option<&[T]> {
        Some(self)
    }
}

impl<T> Ruled for Vec<T> {
    type Value = [T];
    #[inline]
    fn ruled(&self) -> Option<&[T]> {
        Some(self)
    }
}

impl<T: Ruled + ?Sized> Ruled for &T {
    type Value = T::Value;
    #[inline]
    fn ruled(&self) -> Option<&T::Value> {
        (**self).ruled()
    }
}

impl<T: Ruled> Ruled for Option<T> {
    type Value = T::Value;
    #[inline]
    fn ruled(&self) -> Option<&T::Value> {
        self.as_ref().and_then(Ruled::ruled)
    }
}

impl<T: Ruled> Ruled for OrDefault<T> {
    type Value = T::Value;
    #[inline]
    fn ruled(&self) -> Option<&T::Value> {
        match self {
            OrDefault::Default => None,
            OrDefault::Set(v) => v.ruled(),
        }
    }
}

/// A value `min` and `max` compare: the bound is the literal as this type
/// holds it, checked at compile time to fit it exactly (or for a float, to
/// be a finite value), through [`DefaultLiteral`]'s consts.
#[diagnostic::on_unimplemented(
    message = "`{Self}` takes no `min` or `max`",
    label = "a bound on this field's type",
    note = "`min` and `max` take Rust's integers and floats, also inside `Option` or \
            `morm::OrDefault`; for another type, check it in a `clean` function"
)]
pub trait RuleBound: DefaultLiteral + PartialOrd {
    /// Whether it holds `NaN`, which no bound takes, and which Postgres
    /// orders above every number, so a `db_check` `min` refuses it by name.
    const NAN: bool = false;
    /// The integer `-magnitude` or `magnitude`, already checked to fit.
    fn int(negative: bool, magnitude: u128) -> Self;
    /// A number with digits after the point, already checked to fit: `text`
    /// written out in full, such as `-12.5`, and its nearest `f32` and `f64`
    /// as rustc reads the literal, so a float needs no parsing at run time.
    fn decimal(text: &'static str, as_f32: f32, as_f64: f64) -> Self;
}

macro_rules! int_bound {
    ($($ty:ty),*) => {$(
        impl RuleBound for $ty {
            #[inline]
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            fn int(negative: bool, magnitude: u128) -> Self {
                // Checked to fit, so `-(MIN as u128)` comes back as MIN.
                let v = magnitude as $ty;
                if negative { v.wrapping_neg() } else { v }
            }

            fn decimal(_: &'static str, _: f32, _: f64) -> Self {
                unreachable!("an integer type holds no digits after the point")
            }
        }
    )*};
}

int_bound!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

/// R-0424: a value of an exact number type with more digits after the point
/// than a `numeric(p, s)` column's scale `s`, or under a negative scale one
/// that isn't a multiple of `10^-s`, which Postgres would round without
/// complaint. `#[model]` checks it on write, as a rule of the column.
pub trait Scaled {
    /// Whether the value is past `scale`.
    fn past_scale(&self, scale: i64) -> bool;
}

#[cfg(feature = "decimal")]
impl Scaled for rust_decimal::Decimal {
    fn past_scale(&self, scale: i64) -> bool {
        let exact = self.normalize();
        let after = i64::from(exact.scale());
        if scale >= 0 {
            return after > scale;
        }
        // A whole number, a multiple of 10^-scale.
        after > 0
            || u32::try_from(scale.unsigned_abs())
                .ok()
                .and_then(|z| 10i128.checked_pow(z))
                .is_none_or(|m| exact.mantissa() % m != 0)
    }
}

impl Scaled for crate::numeric::Numeric {
    fn past_scale(&self, scale: i64) -> bool {
        let Some(after) = self.exact_scale() else {
            return false;
        };
        if scale >= 0 {
            return i64::from(after) > scale;
        }
        let text = self.to_string();
        let zeros = text.len() - text.trim_end_matches('0').len();
        after > 0 || (text != "0" && i64::try_from(zeros).unwrap_or(i64::MAX) < -scale)
    }
}

impl<T: Scaled> Scaled for Option<T> {
    fn past_scale(&self, scale: i64) -> bool {
        self.as_ref().is_some_and(|v| v.past_scale(scale))
    }
}

impl<T: Scaled> Scaled for Vec<T> {
    fn past_scale(&self, scale: i64) -> bool {
        self.iter().any(|v| v.past_scale(scale))
    }
}

impl<T: Scaled> Scaled for OrDefault<T> {
    fn past_scale(&self, scale: i64) -> bool {
        match self {
            OrDefault::Default => false,
            OrDefault::Set(v) => v.past_scale(scale),
        }
    }
}

impl<T: Scaled> crate::decode::Probe<T> {
    /// R-0424's check for a field of type `T`: see [`Scaled`].
    #[inline]
    pub fn past_scale(value: &T, scale: i64) -> bool {
        value.past_scale(scale)
    }
}

/// [`Probe`](crate::decode::Probe)'s `past_scale` for a type that isn't
/// [`Scaled`]: an integer, which holds no fraction, or a type of the user's.
pub trait NotScaled<T> {
    /// Never past.
    #[inline]
    fn past_scale(value: &T, scale: i64) -> bool {
        let _ = (value, scale);
        false
    }
}

impl<T> NotScaled<T> for crate::decode::Probe<T> {}

// R-1299: `min` and `max` on `Decimal` and `morm::Numeric`, each bound read
// exactly, checked at compile time as a literal `default` is.
#[cfg(feature = "decimal")]
impl Ruled for rust_decimal::Decimal {
    type Value = rust_decimal::Decimal;
    #[inline]
    fn ruled(&self) -> Option<&rust_decimal::Decimal> {
        Some(self)
    }
}

#[cfg(feature = "decimal")]
impl RuleBound for rust_decimal::Decimal {
    #[inline]
    fn int(negative: bool, magnitude: u128) -> Self {
        crate::model_support::decimal_int(negative, magnitude)
    }

    fn decimal(text: &'static str, _: f32, _: f64) -> Self {
        <Self as crate::model_support::DefaultLiteral>::decimal(text)
    }
}

impl Ruled for crate::numeric::Numeric {
    type Value = crate::numeric::Numeric;
    #[inline]
    fn ruled(&self) -> Option<&crate::numeric::Numeric> {
        Some(self)
    }
}

// `NaN` compares with no number, so a bound refuses it.
impl RuleBound for crate::numeric::Numeric {
    const NAN: bool = true;

    fn int(negative: bool, magnitude: u128) -> Self {
        crate::model_support::numeric_int(negative, magnitude)
    }

    fn decimal(text: &'static str, _: f32, _: f64) -> Self {
        <Self as crate::model_support::DefaultLiteral>::decimal(text)
    }
}

impl RuleBound for f32 {
    const NAN: bool = true;

    #[inline]
    #[allow(clippy::cast_precision_loss)]
    fn int(negative: bool, magnitude: u128) -> Self {
        // `as` rounds to the nearest, as rustc and `float4in` read the literal.
        let v = magnitude as f32;
        if negative { -v } else { v }
    }

    #[inline]
    fn decimal(_: &'static str, as_f32: f32, _: f64) -> Self {
        as_f32
    }
}

impl RuleBound for f64 {
    const NAN: bool = true;

    #[inline]
    #[allow(clippy::cast_precision_loss)]
    fn int(negative: bool, magnitude: u128) -> Self {
        let v = magnitude as f64;
        if negative { -v } else { v }
    }

    #[inline]
    fn decimal(_: &'static str, _: f32, as_f64: f64) -> Self {
        as_f64
    }
}

/// Whether `T`, the value a `min` or `max` compares, holds the integer
/// bound: [`takes_int`] with [`RuleBound`]'s message where `T` takes none.
pub const fn bound_takes_int<T: RuleBound>(negative: bool, magnitude: u128, fit: FloatFit) -> bool {
    takes_int::<T>(negative, magnitude, fit)
}

/// [`bound_takes_int`] for a bound with digits after the point.
pub const fn bound_takes_decimal<T: RuleBound>(
    whole: u32,
    scale: u32,
    total: u32,
    fit: FloatFit,
) -> bool {
    takes_decimal::<T>(whole, scale, total, fit)
}

/// A value `len` measures: text by its characters, as Postgres's
/// `char_length` counts them, and a list by its elements, as `cardinality`
/// does.
#[diagnostic::on_unimplemented(
    message = "`{Self}` takes no `len`",
    label = "a length on this field's type",
    note = "`len` takes text (`String`, `Box<str>`, `Cow<str>`) and lists (`Vec<T>`), also \
            inside `Option` or `morm::OrDefault`"
)]
pub trait RuleLen {
    /// Whether it is text, measured in characters, rather than a list.
    const TEXT: bool;
    /// The Postgres function a `db_check` measures the column with.
    const SQL: &'static str;
    /// Whether the length is `lo` to `hi`, both included.
    fn len_in(&self, lo: usize, hi: usize) -> bool;
}

impl RuleLen for str {
    const TEXT: bool = true;
    const SQL: &'static str = "char_length";

    #[inline]
    fn len_in(&self, lo: usize, hi: usize) -> bool {
        // A character is 1 to 4 bytes, so the byte length bounds the count
        // from both sides: only a string near a bound is counted.
        let bytes = self.len();
        let fewest = bytes.div_ceil(4);
        if bytes < lo || fewest > hi {
            return false;
        }
        if fewest >= lo && bytes <= hi {
            return true;
        }
        let n = self.chars().count();
        lo <= n && n <= hi
    }
}

impl<T> RuleLen for [T] {
    const TEXT: bool = false;
    const SQL: &'static str = "cardinality";

    #[inline]
    fn len_in(&self, lo: usize, hi: usize) -> bool {
        lo <= self.len() && self.len() <= hi
    }
}

/// A value `choices` matches: text.
#[diagnostic::on_unimplemented(
    message = "`{Self}` takes no `choices`",
    label = "choices on this field's type",
    note = "`choices` takes text (`String`, `Box<str>`, `Cow<str>`), also inside `Option` or \
            `morm::OrDefault`"
)]
pub trait RuleText {
    /// The text matched.
    fn rule_text(&self) -> &str;
}

impl RuleText for str {
    #[inline]
    fn rule_text(&self) -> &str {
        self
    }
}

/// Puts a `clean` function's value back into its field, or returns its
/// error: written as a call, so a function that returns another type, or
/// another error, is refused at the `clean` naming both types.
#[inline]
pub fn put_back<T>(cleaned: Result<T>, field: &mut T) -> Result<()> {
    *field = cleaned?;
    Ok(())
}

/// A field `clean` takes the value of: its type's `Default` is left in its
/// place while the function runs.
#[diagnostic::on_unimplemented(
    message = "`{Self}` needs `Default` for `clean`",
    label = "`clean` on this field's type",
    note = "`clean` moves the value into its function and puts back what it returns, so the \
            field holds its type's `Default` meanwhile, and after an error"
)]
pub trait Cleaned: Sized {
    /// The value, leaving the type's `Default` in its place.
    fn take_for_clean(&mut self) -> Self;
}

impl<T: Default> Cleaned for T {
    #[inline]
    fn take_for_clean(&mut self) -> Self {
        std::mem::take(self)
    }
}
