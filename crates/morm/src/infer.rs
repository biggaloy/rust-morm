//! Type inference (step 05): the `SqlType` of each type `#[model]` infers a
//! column for (R-0186, R-1298), and what the macro reads about a field's type
//! at compile time for the integer table (R-0190 to R-0203) and `identity`
//! (R-1131).
//!
//! The `SqlType` impls give each type its own column type, as cast names
//! (`int8`, `timestamptz`), the list cast `CAST[]`, its carriers, and
//! `CARRIES` with its own column type; step 13 widens `CARRIES` and adds the
//! conversions. `u8`'s list is `bytea`, so `Vec<u8>`, which takes `u8`'s list
//! constants, is `bytea` (R-0186). `usize` and `isize` have none, so a field
//! of either, through a type alias too, doesn't compile (R-0200).
//!
//! The rest is hidden. [`Ranged`] is what an integer type, `NonZero*` and
//! `char` hold, and the column they map to; [`Probe`]'s associated consts read
//! it for any field type, falling back to [`NotRanged`] for every other type,
//! so the macro's const assertions and the schema metadata see through a type
//! alias.

use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use morm_core::meta::ConstraintMeta;
use tokio_postgres::types::Type;

use crate::decode::{Elem, Probe};
use crate::model::PkValue;
use crate::param::SqlType;
use crate::types::{Timestamp, Uuid};

macro_rules! sql_type {
    ($($ty:ty: $cast:literal, $carrier:ident, $list_cast:expr, $list:ident, $text_form:literal);* $(;)?) => {$(
        impl SqlType for $ty {
            const CAST: &'static str = $cast;
            const CAST_LIST: &'static str = $list_cast;
            const CARRIER: Type = Type::$carrier;
            const LIST_CARRIER: Type = Type::$list;
            const CARRIES: &'static [&'static str] = &[$cast];
            const CARRIES_LIST: &'static [&'static str] = &[$list_cast];
            const TEXT_FORM: bool = $text_form;
            const READ_AS: &'static str = "";
            const READ_AS_LIST: &'static str = "";
        }
    )*};
}

sql_type!(
    i8: "int2", INT2, "int2[]", INT2_ARRAY, false;
    i16: "int2", INT2, "int2[]", INT2_ARRAY, false;
    i32: "int4", INT4, "int4[]", INT4_ARRAY, false;
    i64: "int8", INT8, "int8[]", INT8_ARRAY, false;
    i128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    // A list of u8 is bytea, so Vec<u8> is (R-0186).
    u8: "int2", INT2, "bytea", BYTEA, false;
    u16: "int4", INT4, "int4[]", INT4_ARRAY, false;
    u32: "int8", INT8, "int8[]", INT8_ARRAY, false;
    u64: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    u128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    NonZeroI8: "int2", INT2, "int2[]", INT2_ARRAY, false;
    NonZeroI16: "int2", INT2, "int2[]", INT2_ARRAY, false;
    NonZeroI32: "int4", INT4, "int4[]", INT4_ARRAY, false;
    NonZeroI64: "int8", INT8, "int8[]", INT8_ARRAY, false;
    NonZeroI128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    NonZeroU8: "int2", INT2, "int2[]", INT2_ARRAY, false;
    NonZeroU16: "int4", INT4, "int4[]", INT4_ARRAY, false;
    NonZeroU32: "int8", INT8, "int8[]", INT8_ARRAY, false;
    NonZeroU64: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    NonZeroU128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false;
    f32: "float4", FLOAT4, "float4[]", FLOAT4_ARRAY, false;
    f64: "float8", FLOAT8, "float8[]", FLOAT8_ARRAY, false;
    bool: "bool", BOOL, "bool[]", BOOL_ARRAY, false;
    char: "text", TEXT, "text[]", TEXT_ARRAY, false;
    String: "text", TEXT, "text[]", TEXT_ARRAY, true;
    DateTime<Utc>: "timestamptz", TIMESTAMPTZ, "timestamptz[]", TIMESTAMPTZ_ARRAY, false;
    Timestamp: "timestamptz", TIMESTAMPTZ, "timestamptz[]", TIMESTAMPTZ_ARRAY, false;
    NaiveDateTime: "timestamp", TIMESTAMP, "timestamp[]", TIMESTAMP_ARRAY, false;
    NaiveDate: "date", DATE, "date[]", DATE_ARRAY, false;
    NaiveTime: "time", TIME, "time[]", TIME_ARRAY, false;
    Uuid: "uuid", UUID, "uuid[]", UUID_ARRAY, false;
    serde_json::Value: "jsonb", JSONB, "jsonb[]", JSONB_ARRAY, false;
);

// The types that can be a key, beside their SqlType: every integer and
// NonZero type, text, bool, the times, uuid and bytea. Floats and jsonb
// aren't keys: equality on a float isn't a reliable key, and jsonb has no
// meaningful order.
macro_rules! pk_value {
    ($($ty:ty),* $(,)?) => {$(impl PkValue for $ty {})*};
}

pk_value!(
    i8,
    i16,
    i32,
    i64,
    i128,
    u8,
    u16,
    u32,
    u64,
    u128,
    NonZeroI8,
    NonZeroI16,
    NonZeroI32,
    NonZeroI64,
    NonZeroI128,
    NonZeroU8,
    NonZeroU16,
    NonZeroU32,
    NonZeroU64,
    NonZeroU128,
    bool,
    char,
    String,
    Vec<u8>,
    DateTime<Utc>,
    Timestamp,
    NaiveDateTime,
    NaiveDate,
    NaiveTime,
    Uuid,
);

/// An integer column, as the macro reads a field's `sql`, or the column an
/// integer type maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntColumn {
    /// `smallint`.
    Int2,
    /// `integer`.
    Int4,
    /// `bigint`.
    Int8,
    /// `numeric(p, s)` with `s >= 0`: `whole` is `p - s`, the digits before
    /// the point.
    Numeric {
        /// The digits before the point.
        whole: u32,
    },
    /// `numeric` with no precision: any integer.
    NumericAny,
    /// `numeric(p, s)` with `s < 0`, which rounds an integer to a multiple
    /// of `10^-s`, or a `numeric` whose modifiers morm can't read.
    NumericRounds,
    /// `uuid`: 16 bytes, which `u128` fills exactly (R-0203).
    Uuid,
    /// Any other type.
    Other,
}

/// What an integer type holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntInfo {
    /// The smallest value.
    pub min: i128,
    /// The largest value.
    pub max: u128,
    /// `min`, as SQL text.
    pub min_text: &'static str,
    /// `max`, as SQL text.
    pub max_text: &'static str,
    /// It never holds 0: a `NonZero*` type (R-0198).
    pub nonzero: bool,
    /// The smallest column that holds every value (R-0190).
    pub own: IntColumn,
    /// It may sit on `uuid`: `u128` and `NonZeroU128` (R-0203).
    pub on_uuid: bool,
}

/// What a field's type is, for the integer table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An integer or `NonZero*` type.
    Int(IntInfo),
    /// `char`: a `text` of one character (R-0199).
    Char,
    /// A list of an integer or `NonZero*` type.
    IntList(IntInfo),
    /// A list of `char`.
    CharList,
    /// Any other type.
    Other,
}

impl Kind {
    /// This kind's list.
    const fn list(self) -> Kind {
        match self {
            Kind::Int(info) => Kind::IntList(info),
            Kind::Char => Kind::CharList,
            _ => panic!("a list of lists isn't a field type"),
        }
    }
}

/// What an integer type, `NonZero*` or `char`, or an `Option` or `Vec` of
/// one, holds, and the column it maps to.
pub trait Ranged {
    /// What it holds.
    const KIND: Kind;
    /// The column type it maps to, as morm's DDL writes it (R-0190): the
    /// smallest that holds every value.
    const COLUMN: &'static str;
    /// The column type a list of it maps to.
    const COLUMN_LIST: &'static str;
}

macro_rules! ranged {
    ($($ty:ty: $min:expr, $max:expr, $min_text:literal, $max_text:literal, $own:expr,
        $column:literal, $nonzero:literal, $uuid:literal);* $(;)?) => {$(
        impl Ranged for $ty {
            const KIND: Kind = Kind::Int(IntInfo {
                min: $min,
                max: $max,
                min_text: $min_text,
                max_text: $max_text,
                nonzero: $nonzero,
                own: $own,
                on_uuid: $uuid,
            });
            const COLUMN: &'static str = $column;
            const COLUMN_LIST: &'static str = concat!($column, "[]");
        }
    )*};
}

const NUMERIC_20: IntColumn = IntColumn::Numeric { whole: 20 };
const NUMERIC_39: IntColumn = IntColumn::Numeric { whole: 39 };

// R-0186 and R-0190's table: each type on the smallest column that holds it.
ranged!(
    i8: -128, 127, "-128", "127", IntColumn::Int2, "int2", false, false;
    i16: -32_768, 32_767, "-32768", "32767", IntColumn::Int2, "int2", false, false;
    i32: i32::MIN as i128, i32::MAX as u128, "-2147483648", "2147483647",
        IntColumn::Int4, "int4", false, false;
    i64: i64::MIN as i128, i64::MAX as u128, "-9223372036854775808", "9223372036854775807",
        IntColumn::Int8, "int8", false, false;
    i128: i128::MIN, i128::MAX as u128, "-170141183460469231731687303715884105728",
        "170141183460469231731687303715884105727", NUMERIC_39, "numeric(39,0)", false, false;
    u8: 0, 255, "0", "255", IntColumn::Int2, "int2", false, false;
    u16: 0, 65_535, "0", "65535", IntColumn::Int4, "int4", false, false;
    u32: 0, u32::MAX as u128, "0", "4294967295", IntColumn::Int8, "int8", false, false;
    u64: 0, u64::MAX as u128, "0", "18446744073709551615", NUMERIC_20, "numeric(20,0)",
        false, false;
    u128: 0, u128::MAX, "0", "340282366920938463463374607431768211455", NUMERIC_39,
        "numeric(39,0)", false, true;
    NonZeroI8: -128, 127, "-128", "127", IntColumn::Int2, "int2", true, false;
    NonZeroI16: -32_768, 32_767, "-32768", "32767", IntColumn::Int2, "int2", true, false;
    NonZeroI32: i32::MIN as i128, i32::MAX as u128, "-2147483648", "2147483647",
        IntColumn::Int4, "int4", true, false;
    NonZeroI64: i64::MIN as i128, i64::MAX as u128, "-9223372036854775808",
        "9223372036854775807", IntColumn::Int8, "int8", true, false;
    NonZeroI128: i128::MIN, i128::MAX as u128, "-170141183460469231731687303715884105728",
        "170141183460469231731687303715884105727", NUMERIC_39, "numeric(39,0)", true, false;
    NonZeroU8: 0, 255, "0", "255", IntColumn::Int2, "int2", true, false;
    NonZeroU16: 0, 65_535, "0", "65535", IntColumn::Int4, "int4", true, false;
    NonZeroU32: 0, u32::MAX as u128, "0", "4294967295", IntColumn::Int8, "int8", true, false;
    NonZeroU64: 0, u64::MAX as u128, "0", "18446744073709551615", NUMERIC_20,
        "numeric(20,0)", true, false;
    NonZeroU128: 0, u128::MAX, "0", "340282366920938463463374607431768211455", NUMERIC_39,
        "numeric(39,0)", true, true;
);

impl Ranged for char {
    const KIND: Kind = Kind::Char;
    const COLUMN: &'static str = "text";
    const COLUMN_LIST: &'static str = "text[]";
}

impl<T: Ranged> Ranged for Option<T> {
    const KIND: Kind = T::KIND;
    const COLUMN: &'static str = T::COLUMN;
    const COLUMN_LIST: &'static str = T::COLUMN_LIST;
}

// u8 isn't an `Elem`, so `Vec<u8>` isn't `Ranged`: it's bytea.
impl<T: Ranged + Elem> Ranged for Vec<T> {
    const KIND: Kind = T::KIND.list();
    const COLUMN: &'static str = T::COLUMN_LIST;
    const COLUMN_LIST: &'static str = panic!("a list of lists isn't a field type");
}

impl<T: Ranged> Probe<T> {
    /// What the field's type holds.
    pub const KIND: Kind = T::KIND;
    /// The column the field's type maps to.
    pub const COLUMN: &'static str = T::COLUMN;
}

/// [`Probe`]'s consts for a type that isn't [`Ranged`]: `#[model]` brings it
/// into scope, and the inherent consts come first where they exist.
pub trait NotRanged {
    /// [`Kind::Other`].
    const KIND: Kind;
    /// The type's `SqlType::CAST`, the column it maps to.
    const COLUMN: &'static str;
}

impl<T: SqlType + ?Sized> NotRanged for Probe<T> {
    const KIND: Kind = Kind::Other;
    const COLUMN: &'static str = T::CAST;
}

/// The list cast and list carrier `F` gives a list field's column: none,
/// since a list of lists isn't a parameter (`SqlType`'s list constants refuse
/// one at compile time), so a list field compiles and its column only binds
/// one list value; `.any` on it needs `FitsList`, which no list implements.
impl<E: SqlType> Probe<Vec<E>> {
    /// No list cast.
    pub const LIST_CAST: &'static str = "";
    /// No list carrier: `unknown`, which nothing binds.
    pub const LIST_CARRIER: &'static Type = &Type::UNKNOWN;
}

impl<E: SqlType> Probe<Option<Vec<E>>> {
    /// No list cast.
    pub const LIST_CAST: &'static str = "";
    /// No list carrier: `unknown`, which nothing binds.
    pub const LIST_CARRIER: &'static Type = &Type::UNKNOWN;
}

/// [`Probe`]'s list consts for a field that isn't a list: its type's own
/// `SqlType::CAST_LIST` and `LIST_CARRIER`. `#[model]` brings it into scope.
pub trait ListOf {
    /// `CAST_LIST`.
    const LIST_CAST: &'static str;
    /// `LIST_CARRIER`.
    const LIST_CARRIER: &'static Type;
}

impl<T: SqlType + ?Sized> ListOf for Probe<T> {
    const LIST_CAST: &'static str = T::CAST_LIST;
    const LIST_CARRIER: &'static Type = &T::LIST_CARRIER;
}

/// The largest magnitude `column` holds, below and above zero, or `None`
/// for one past every Rust integer's.
const fn capacity(column: IntColumn) -> Option<(u128, u128)> {
    match column {
        IntColumn::Int2 => Some((32_768, 32_767)),
        IntColumn::Int4 => Some((1 << 31, (1 << 31) - 1)),
        IntColumn::Int8 => Some((1 << 63, (1 << 63) - 1)),
        IntColumn::Numeric { whole } => match 10u128.checked_pow(whole) {
            Some(p) => Some((p - 1, p - 1)),
            None => None,
        },
        _ => None,
    }
}

/// R-0201: whether `column`, a field's explicit `sql`, holds every value of
/// the field's type, `kind`. Only an integer type, or a list of one, is
/// checked here: an integer column that holds its whole range, `numeric`
/// with no precision, or for `u128`, `uuid`.
pub const fn holds(kind: Kind, column: IntColumn) -> bool {
    let info = match kind {
        Kind::Int(info) | Kind::IntList(info) => info,
        _ => return true,
    };
    match column {
        IntColumn::Int2 | IntColumn::Int4 | IntColumn::Int8 | IntColumn::Numeric { .. } => {
            match capacity(column) {
                Some((below, above)) => info.min.unsigned_abs() <= below && info.max <= above,
                None => true,
            }
        }
        IntColumn::NumericAny => true,
        IntColumn::Uuid => info.on_uuid,
        IntColumn::NumericRounds | IntColumn::Other => false,
    }
}

/// Whether `column` is one an integer type can sit on: an integer column or
/// `numeric`, or `uuid` for `u128`.
pub const fn is_int_column(column: IntColumn) -> bool {
    !matches!(column, IntColumn::Other)
}

/// The column a field of `kind` maps to with no `sql`.
pub const fn own_column(kind: Kind) -> IntColumn {
    match kind {
        Kind::Int(info) | Kind::IntList(info) => info.own,
        _ => IntColumn::Other,
    }
}

/// The CHECK a column needs so nothing outside its field's type is stored by
/// any client (R-0190, R-0198, R-0199, R-0202).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckKind {
    /// None: the column holds exactly the type.
    None,
    /// `min <= v AND v <= max`.
    Range,
    /// The range, and `v <> 0`.
    RangeNonZero,
    /// `v <> 0` alone.
    NonZero,
    /// `v <> '00000000-0000-0000-0000-000000000000'`: `NonZeroU128` on
    /// `uuid`.
    NilUuid,
    /// `char_length(v) = 1`.
    CharLength,
}

/// The CHECK a field of `kind` on `column` needs. A list gets none: see the
/// step 05 PR's open question on element CHECKs.
pub const fn check_kind(kind: Kind, column: IntColumn) -> CheckKind {
    let info = match kind {
        Kind::Int(info) => info,
        Kind::Char => return CheckKind::CharLength,
        _ => return CheckKind::None,
    };
    if matches!(column, IntColumn::Uuid) {
        return if info.nonzero {
            CheckKind::NilUuid
        } else {
            CheckKind::None
        };
    }
    let wider = match capacity(column) {
        Some((below, above)) => below > info.min.unsigned_abs() || above > info.max,
        None => true,
    };
    match (wider, info.nonzero) {
        (true, true) => CheckKind::RangeNonZero,
        (true, false) => CheckKind::Range,
        (false, true) => CheckKind::NonZero,
        (false, false) => CheckKind::None,
    }
}

/// The smallest value of `kind`, as SQL text, or `""`.
pub const fn min_text(kind: Kind) -> &'static str {
    match kind {
        Kind::Int(info) | Kind::IntList(info) => info.min_text,
        _ => "",
    }
}

/// The largest value of `kind`, as SQL text, or `""`.
pub const fn max_text(kind: Kind) -> &'static str {
    match kind {
        Kind::Int(info) | Kind::IntList(info) => info.max_text,
        _ => "",
    }
}

/// R-1131: whether `column`, the column a field's type maps to, is one
/// Postgres allows identity on: `smallint`, `integer` or `bigint`.
pub const fn identity_column(column: &str) -> bool {
    let c = column.as_bytes();
    c.len() == 4
        && c[0] == b'i'
        && c[1] == b'n'
        && c[2] == b't'
        && matches!(c[3], b'2' | b'4' | b'8')
}

/// How many of `checks` are `Some`.
pub const fn count_checks(checks: &[Option<ConstraintMeta>]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < checks.len() {
        if checks[i].is_some() {
            n += 1;
        }
        i += 1;
    }
    n
}

/// The `Some` of `checks`, in order; `N` is [`count_checks`] of them.
pub const fn checks<const N: usize>(checks: &[Option<ConstraintMeta>]) -> [ConstraintMeta; N] {
    const EMPTY: ConstraintMeta = ConstraintMeta {
        name: "",
        kind: morm_core::meta::ConstraintKind::Check,
        definition: "",
    };
    let mut out = [EMPTY; N];
    let mut at = 0;
    let mut i = 0;
    while i < checks.len() {
        if let Some(c) = checks[i] {
            out[at] = c;
            at += 1;
        }
        i += 1;
    }
    assert!(at == N, "checks: N isn't the number of checks");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    type Small = u8;

    // covers: R-0186, R-1298
    #[test]
    fn each_inferred_type_has_its_own_column() {
        fn cast<T: SqlType + ?Sized>() -> (&'static str, &'static str, Type, Type) {
            (T::CAST, T::CAST_LIST, T::CARRIER, T::LIST_CARRIER)
        }
        // A list has no list constants of its own.
        fn one<T: SqlType + ?Sized>() -> (&'static str, Type) {
            (T::CAST, T::CARRIER)
        }
        assert_eq!(cast::<i16>().0, "int2");
        assert_eq!(cast::<i32>().0, "int4");
        assert_eq!(
            cast::<i64>(),
            ("int8", "int8[]", Type::INT8, Type::INT8_ARRAY)
        );
        assert_eq!(cast::<f32>().0, "float4");
        assert_eq!(cast::<f64>().0, "float8");
        assert_eq!(cast::<bool>().0, "bool");
        assert_eq!(
            cast::<String>(),
            ("text", "text[]", Type::TEXT, Type::TEXT_ARRAY)
        );
        assert_eq!(one::<Vec<u8>>(), ("bytea", Type::BYTEA));

        assert_eq!(cast::<DateTime<Utc>>().0, "timestamptz");
        assert_eq!(cast::<Timestamp>().2, Type::TIMESTAMPTZ);
        assert_eq!(cast::<NaiveDateTime>().0, "timestamp");
        assert_eq!(cast::<NaiveDate>().0, "date");
        assert_eq!(cast::<NaiveTime>().0, "time");
        assert_eq!(cast::<Uuid>().0, "uuid");
        assert_eq!(
            cast::<serde_json::Value>(),
            ("jsonb", "jsonb[]", Type::JSONB, Type::JSONB_ARRAY)
        );
        // Vec<T> is T's list; Option<T> is T's.
        assert_eq!(one::<Vec<i32>>(), ("int4[]", Type::INT4_ARRAY));

        assert_eq!(cast::<Option<String>>().0, "text");
        // R-1298: each lists its own column type, and reads with no cast.
        assert_eq!(<u64 as SqlType>::CARRIES, ["numeric"]);
        assert_eq!(<u64 as SqlType>::CARRIES_LIST, ["numeric[]"]);
        assert_eq!(<u8 as SqlType>::CARRIES_LIST, ["bytea"]);
        assert_eq!(<char as SqlType>::READ_AS, "");
        assert_eq!(<Vec<u16> as SqlType>::READ_AS, "");
        const { assert!(<String as SqlType>::TEXT_FORM) };
        const { assert!(!<char as SqlType>::TEXT_FORM) };
        // PkValue where it can be a key.
        fn key<K: PkValue>() {}
        key::<u64>();
        key::<NonZeroU32>();
        key::<String>();
        key::<Uuid>();
        key::<Vec<u8>>();
        key::<(i64, Uuid)>();
    }

    // covers: R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196, R-0197, R-0198, R-0199
    #[test]
    fn integers_map_to_the_smallest_column_that_holds_them() {
        #[allow(unused_imports)]
        use NotRanged as _;
        const COLUMNS: [(&str, &str); 12] = [
            (Probe::<i8>::COLUMN, "int2"),
            (Probe::<u8>::COLUMN, "int2"),
            (Probe::<u16>::COLUMN, "int4"),
            (Probe::<u32>::COLUMN, "int8"),
            (Probe::<u64>::COLUMN, "numeric(20,0)"),
            (Probe::<i128>::COLUMN, "numeric(39,0)"),
            (Probe::<u128>::COLUMN, "numeric(39,0)"),
            (Probe::<NonZeroU8>::COLUMN, "int2"),
            (Probe::<char>::COLUMN, "text"),
            (Probe::<Small>::COLUMN, "int2"),
            (Probe::<Vec<u64>>::COLUMN, "numeric(20,0)[]"),
            (Probe::<Option<u32>>::COLUMN, "int8"),
        ];
        for (got, want) in COLUMNS {
            assert_eq!(got, want);
        }
        // A type that isn't Ranged maps to its own cast.
        const OTHER: (&str, Kind) = (Probe::<String>::COLUMN, Probe::<String>::KIND);
        assert_eq!(OTHER, ("text", Kind::Other));
        assert_eq!(Probe::<Vec<u8>>::COLUMN, "bytea");
        assert_eq!(Probe::<i64>::COLUMN, "int8");
        // Each inferred column gets the CHECK its type needs.
        let own = |k: Kind| check_kind(k, own_column(k));
        assert_eq!(own(Probe::<i8>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<u8>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<u16>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<u32>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<u64>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<i128>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<u128>::KIND), CheckKind::Range);
        assert_eq!(own(Probe::<i16>::KIND), CheckKind::None);
        assert_eq!(own(Probe::<i32>::KIND), CheckKind::None);
        assert_eq!(own(Probe::<i64>::KIND), CheckKind::None);
        assert_eq!(own(Probe::<NonZeroI64>::KIND), CheckKind::NonZero);
        assert_eq!(own(Probe::<NonZeroU8>::KIND), CheckKind::RangeNonZero);
        assert_eq!(own(Probe::<char>::KIND), CheckKind::CharLength);
        assert_eq!(own(Probe::<Vec<u8>>::KIND), CheckKind::None);
        assert_eq!(
            (min_text(Probe::<i8>::KIND), max_text(Probe::<i8>::KIND)),
            ("-128", "127")
        );
        assert_eq!(max_text(Probe::<u64>::KIND), u64::MAX.to_string());
        assert_eq!(max_text(Probe::<u128>::KIND), u128::MAX.to_string());
        assert_eq!(min_text(Probe::<i128>::KIND), i128::MIN.to_string());
        assert_eq!(max_text(Probe::<i128>::KIND), i128::MAX.to_string());
        assert_eq!(max_text(Probe::<u32>::KIND), u32::MAX.to_string());
        assert_eq!(min_text(Probe::<i64>::KIND), i64::MIN.to_string());
    }

    // covers: R-0201, R-0202, R-0203, R-0763
    #[test]
    fn an_explicit_column_only_widens() {
        let k = |kind: Kind, column| (holds(kind, column), check_kind(kind, column));
        // u32 on numeric, i32 on bigint: wider, with the range CHECK.
        assert_eq!(
            k(Probe::<u32>::KIND, IntColumn::NumericAny),
            (true, CheckKind::Range)
        );
        assert_eq!(
            k(Probe::<i32>::KIND, IntColumn::Int8),
            (true, CheckKind::Range)
        );
        assert_eq!(
            k(Probe::<i64>::KIND, IntColumn::Numeric { whole: 19 }),
            (true, CheckKind::Range)
        );
        // Narrower: u64 on bigint, i64 on integer, u64 on numeric(19,0).
        assert!(!holds(Probe::<u64>::KIND, IntColumn::Int8));
        assert!(!holds(Probe::<i64>::KIND, IntColumn::Int4));
        assert!(!holds(Probe::<u64>::KIND, IntColumn::Numeric { whole: 19 }));
        assert!(holds(Probe::<u64>::KIND, IntColumn::Numeric { whole: 20 }));
        assert!(!holds(
            Probe::<i128>::KIND,
            IntColumn::Numeric { whole: 38 }
        ));
        assert!(holds(Probe::<i128>::KIND, IntColumn::Numeric { whole: 39 }));
        assert!(holds(Probe::<u16>::KIND, IntColumn::Int4));
        assert!(!holds(Probe::<u16>::KIND, IntColumn::Int2));
        assert!(!holds(Probe::<i8>::KIND, IntColumn::NumericRounds));
        assert!(!holds(Probe::<i8>::KIND, IntColumn::Other));
        // Exactly the type: no CHECK.
        assert_eq!(
            k(Probe::<i64>::KIND, IntColumn::Int8),
            (true, CheckKind::None)
        );
        assert_eq!(
            k(Probe::<u128>::KIND, IntColumn::Numeric { whole: 39 }),
            (true, CheckKind::Range),
            "numeric(39,0) holds more than u128"
        );
        // R-0203: u128 on uuid is 16 bytes, exactly the type; no other
        // integer sits there.
        assert_eq!(
            k(Probe::<u128>::KIND, IntColumn::Uuid),
            (true, CheckKind::None)
        );
        assert_eq!(
            k(Probe::<NonZeroU128>::KIND, IntColumn::Uuid),
            (true, CheckKind::NilUuid)
        );
        assert!(!holds(Probe::<u64>::KIND, IntColumn::Uuid));
        // A list is checked element by element; a type that isn't an
        // integer isn't checked here.
        assert!(!holds(Probe::<Vec<u64>>::KIND, IntColumn::Int8));
        assert!(holds(Probe::<String>::KIND, IntColumn::Int2));
        assert!(holds(Probe::<char>::KIND, IntColumn::Int2));
    }

    // covers: R-1131
    #[test]
    fn identity_takes_the_three_integer_columns() {
        for c in ["int2", "int4", "int8"] {
            assert!(identity_column(c), "{c}");
        }
        for c in [
            "numeric(20,0)",
            "numeric",
            "int",
            "int16",
            "text",
            "uuid",
            "",
        ] {
            assert!(!identity_column(c), "{c}");
        }
        assert!(identity_column(Probe::<u32>::COLUMN));
        assert!(!identity_column(Probe::<u64>::COLUMN));
    }

    #[test]
    fn checks_keep_the_some_in_order() {
        const C: ConstraintMeta = ConstraintMeta {
            name: "a",
            kind: morm_core::meta::ConstraintKind::Check,
            definition: "CHECK (true)",
        };
        const ALL: [Option<ConstraintMeta>; 3] = [None, Some(C), None];
        const N: usize = count_checks(&ALL);
        const LIST: [ConstraintMeta; N] = checks::<N>(&ALL);
        assert_eq!(LIST, [C]);
        assert_eq!(count_checks(&[]), 0);
    }
}
