//! Type inference (steps 05 and 13): the `SqlType` of every type morm maps
//! (R-0186, R-1298, R-1213), and what the macro reads about a field's type
//! at compile time for the integer table (R-0190 to R-0203) and `identity`
//! (R-1131).
//!
//! The `SqlType` impls give each type its own column type, as cast names
//! (`int8`, `timestamptz`), the list cast `CAST[]`, its carriers, and in
//! `CARRIES` each column type it sits on without loss, spelled as
//! `morm_core::cast::type_key` spells it (R-1213): every integer type also
//! carries every wider integer column and `numeric`, and `u128` `uuid`;
//! `f32` carries `float8`; the instants carry `timestamp` and a naive time
//! `timestamptz`; the string types carry `varchar`, `bpchar`, `citext`,
//! `json` and `jsonb`, with a text form; `char` carries `varchar` and
//! `bpchar`, with none; `serde_json::Value` carries `json` and `IpAddr`
//! `cidr`. `u8`'s list is `bytea`, so `Vec<u8>`, which takes `u8`'s list
//! constants, is `bytea`, and carries the integer arrays too (R-0186).
//! `usize` and `isize` have none, so a field of either, through a type alias
//! too, doesn't compile (R-0200).
//!
//! The rest is hidden. [`Ranged`] is what an integer type, `NonZero*` and
//! `char` hold, and the column they map to; [`Probe`]'s associated consts read
//! it for any field type, falling back to [`NotRanged`] for every other type,
//! so the macro's const assertions and the schema metadata see through a type
//! alias.

use std::borrow::Cow;
use std::net::IpAddr;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};

use morm_core::meta::ConstraintMeta;
use tokio_postgres::types::Type;

use crate::decode::{Elem, Probe};
use crate::model::PkValue;
use crate::numeric::Numeric;
use crate::param::SqlType;
use crate::types::{Range, RangeElem, Timestamp};

macro_rules! sql_type {
    ($($ty:ty: $cast:literal, $carrier:ident, $list_cast:expr, $list:ident, $text_form:literal,
        [$($carries:literal),+], [$($carries_list:literal),+]);* $(;)?) => {$(
        impl SqlType for $ty {
            const CAST: &'static str = $cast;
            const CAST_LIST: &'static str = $list_cast;
            const CARRIER: Type = Type::$carrier;
            const LIST_CARRIER: Type = Type::$list;
            const CARRIES: &'static [&'static str] = &[$($carries),+];
            const CARRIES_LIST: &'static [&'static str] = &[$($carries_list),+];
            const TEXT_FORM: bool = $text_form;
            const READ_AS: &'static str = "";
            const READ_AS_LIST: &'static str = "";
        }
    )*};
}

// R-1213: each type's own column first, then each column it also sits on
// without loss.
sql_type!(
    i8: "int2", INT2, "int2[]", INT2_ARRAY, false,
        ["int2", "int4", "int8", "numeric"], ["int2[]", "int4[]", "int8[]", "numeric[]"];
    i16: "int2", INT2, "int2[]", INT2_ARRAY, false,
        ["int2", "int4", "int8", "numeric"], ["int2[]", "int4[]", "int8[]", "numeric[]"];
    i32: "int4", INT4, "int4[]", INT4_ARRAY, false,
        ["int4", "int8", "numeric"], ["int4[]", "int8[]", "numeric[]"];
    i64: "int8", INT8, "int8[]", INT8_ARRAY, false, ["int8", "numeric"], ["int8[]", "numeric[]"];
    i128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"], ["numeric[]"];
    // A list of u8 is bytea, so Vec<u8> is (R-0186), and on an integer
    // array's `sql` a list of numbers (R-1213).
    u8: "int2", INT2, "bytea", BYTEA, false,
        ["int2", "int4", "int8", "numeric"], ["bytea", "int2[]", "int4[]", "int8[]", "numeric[]"];
    u16: "int4", INT4, "int4[]", INT4_ARRAY, false,
        ["int4", "int8", "numeric"], ["int4[]", "int8[]", "numeric[]"];
    u32: "int8", INT8, "int8[]", INT8_ARRAY, false, ["int8", "numeric"], ["int8[]", "numeric[]"];
    u64: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"], ["numeric[]"];
    u128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false,
        ["numeric", "uuid"], ["numeric[]", "uuid[]"];
    NonZeroI8: "int2", INT2, "int2[]", INT2_ARRAY, false,
        ["int2", "int4", "int8", "numeric"], ["int2[]", "int4[]", "int8[]", "numeric[]"];
    NonZeroI16: "int2", INT2, "int2[]", INT2_ARRAY, false,
        ["int2", "int4", "int8", "numeric"], ["int2[]", "int4[]", "int8[]", "numeric[]"];
    NonZeroI32: "int4", INT4, "int4[]", INT4_ARRAY, false,
        ["int4", "int8", "numeric"], ["int4[]", "int8[]", "numeric[]"];
    NonZeroI64: "int8", INT8, "int8[]", INT8_ARRAY, false,
        ["int8", "numeric"], ["int8[]", "numeric[]"];
    NonZeroI128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"], ["numeric[]"];
    NonZeroU8: "int2", INT2, "int2[]", INT2_ARRAY, false,
        ["int2", "int4", "int8", "numeric"], ["int2[]", "int4[]", "int8[]", "numeric[]"];
    NonZeroU16: "int4", INT4, "int4[]", INT4_ARRAY, false,
        ["int4", "int8", "numeric"], ["int4[]", "int8[]", "numeric[]"];
    NonZeroU32: "int8", INT8, "int8[]", INT8_ARRAY, false,
        ["int8", "numeric"], ["int8[]", "numeric[]"];
    NonZeroU64: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"], ["numeric[]"];
    NonZeroU128: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false,
        ["numeric", "uuid"], ["numeric[]", "uuid[]"];
    f32: "float4", FLOAT4, "float4[]", FLOAT4_ARRAY, false,
        ["float4", "float8"], ["float4[]", "float8[]"];
    f64: "float8", FLOAT8, "float8[]", FLOAT8_ARRAY, false, ["float8"], ["float8[]"];
    bool: "bool", BOOL, "bool[]", BOOL_ARRAY, false, ["bool"], ["bool[]"];
    // `char` sits on a one-character `bpchar` only; step 05's fit check
    // refuses a longer one.
    char: "text", TEXT, "text[]", TEXT_ARRAY, false,
        ["text", "varchar", "bpchar"], ["text[]", "varchar[]", "bpchar[]"];
    String: "text", TEXT, "text[]", TEXT_ARRAY, true,
        ["text", "varchar", "bpchar", "citext", "json", "jsonb"],
        ["text[]", "varchar[]", "bpchar[]", "citext[]", "json[]", "jsonb[]"];
    str: "text", TEXT, "text[]", TEXT_ARRAY, true,
        ["text", "varchar", "bpchar", "citext", "json", "jsonb"],
        ["text[]", "varchar[]", "bpchar[]", "citext[]", "json[]", "jsonb[]"];
    Box<str>: "text", TEXT, "text[]", TEXT_ARRAY, true,
        ["text", "varchar", "bpchar", "citext", "json", "jsonb"],
        ["text[]", "varchar[]", "bpchar[]", "citext[]", "json[]", "jsonb[]"];
    Cow<'_, str>: "text", TEXT, "text[]", TEXT_ARRAY, true,
        ["text", "varchar", "bpchar", "citext", "json", "jsonb"],
        ["text[]", "varchar[]", "bpchar[]", "citext[]", "json[]", "jsonb[]"];
    Timestamp: "timestamptz", TIMESTAMPTZ, "timestamptz[]", TIMESTAMPTZ_ARRAY, false,
        ["timestamptz", "timestamp"], ["timestamptz[]", "timestamp[]"];
    serde_json::Value: "jsonb", JSONB, "jsonb[]", JSONB_ARRAY, false,
        ["jsonb", "json"], ["jsonb[]", "json[]"];
    IpAddr: "inet", INET, "inet[]", INET_ARRAY, false, ["inet", "cidr"], ["inet[]", "cidr[]"];
    Numeric: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"], ["numeric[]"];
);

#[cfg(feature = "chrono")]
sql_type!(
    chrono::DateTime<chrono::Utc>: "timestamptz", TIMESTAMPTZ, "timestamptz[]", TIMESTAMPTZ_ARRAY,
        false, ["timestamptz", "timestamp"], ["timestamptz[]", "timestamp[]"];
    chrono::NaiveDateTime: "timestamp", TIMESTAMP, "timestamp[]", TIMESTAMP_ARRAY, false,
        ["timestamp", "timestamptz"], ["timestamp[]", "timestamptz[]"];
    chrono::NaiveDate: "date", DATE, "date[]", DATE_ARRAY, false, ["date"], ["date[]"];
    chrono::NaiveTime: "time", TIME, "time[]", TIME_ARRAY, false, ["time"], ["time[]"];
);

#[cfg(feature = "uuid")]
sql_type!(uuid::Uuid: "uuid", UUID, "uuid[]", UUID_ARRAY, false, ["uuid"], ["uuid[]"]);

#[cfg(feature = "decimal")]
sql_type!(
    rust_decimal::Decimal: "numeric", NUMERIC, "numeric[]", NUMERIC_ARRAY, false, ["numeric"],
        ["numeric[]"];
);

// R-1213: a range of `T` is `T`'s range type.
impl<T: RangeElem> SqlType for Range<T> {
    const CAST: &'static str = T::RANGE;
    const CAST_LIST: &'static str = T::RANGE_LIST;
    const CARRIER: Type = T::RANGE_TYPE;
    const LIST_CARRIER: Type = T::RANGE_LIST_TYPE;
    const CARRIES: &'static [&'static str] = &[T::RANGE];
    const CARRIES_LIST: &'static [&'static str] = &[T::RANGE_LIST];
    const TEXT_FORM: bool = false;
    const READ_AS: &'static str = "";
    const READ_AS_LIST: &'static str = "";
}

// The types that can be a key, beside their SqlType: every integer and
// NonZero type, text, bool, the times, uuid, bytea, the exact numbers and an
// address. Floats, jsonb and ranges aren't keys: equality on a float isn't a
// reliable key, and jsonb and a range have no meaningful order.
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
    Timestamp,
    Numeric,
    IpAddr,
);

#[cfg(feature = "chrono")]
pk_value!(
    chrono::DateTime<chrono::Utc>,
    chrono::NaiveDateTime,
    chrono::NaiveDate,
    chrono::NaiveTime,
);

#[cfg(feature = "uuid")]
pk_value!(uuid::Uuid);

#[cfg(feature = "decimal")]
pk_value!(rust_decimal::Decimal);

/// A list bound through a `u8` field is a list of numbers, `int2[]`, not
/// `bytea`, so `F`'s column for a `u8` field gives `int2[]` as its list cast
/// and list carrier (R-1213, step 05's question 4).
impl Probe<u8> {
    /// `int2[]`.
    pub const LIST_CAST: &'static str = "int2[]";
    /// `int2[]`.
    pub const LIST_CARRIER: &'static Type = &Type::INT2_ARRAY;
    /// Not a list.
    pub const IS_LIST: bool = false;
    /// No `Option` element.
    pub const NULL_ELEMS: bool = false;
}

/// As for `u8`.
impl Probe<Option<u8>> {
    /// `int2[]`.
    pub const LIST_CAST: &'static str = "int2[]";
    /// `int2[]`.
    pub const LIST_CARRIER: &'static Type = &Type::INT2_ARRAY;
    /// Not a list.
    pub const IS_LIST: bool = false;
    /// No `Option` element.
    pub const NULL_ELEMS: bool = false;
}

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
    /// `numeric(p)` or `numeric(p, 0)`: `whole` is `p`, the digits it holds.
    Numeric {
        /// The digits before the point.
        whole: u32,
    },
    /// `numeric` with no precision: any number, fractions included.
    NumericAny,
    /// `numeric(p, s)` with `s > 0`, which stores fractions (S5-1).
    NumericScaled,
    /// `numeric(p, s)` with `s < 0`, which rounds an integer to a multiple
    /// of `10^-s`, or a `numeric` whose modifiers morm can't read.
    NumericRounds,
    /// `uuid`: 16 bytes, which `u128` fills exactly (R-0203).
    Uuid,
    /// Any other type.
    Other,
}

/// A text column a `char` may sit on, as the macro reads a field's `sql`
/// (R-0199, S5-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextColumn {
    /// `text`, or `varchar` with any length or none: a `char` there needs
    /// the `char_length` CHECK.
    Text,
    /// A one-character `bpchar` (`char`, `character`, `char(1)`): Postgres
    /// holds exactly one character there, so no CHECK.
    Bpchar1,
    /// Any other type, another `bpchar` length among them.
    Other,
}

/// A field's column, from its `sql` or the column its type maps to: what
/// the compile-time rules, the range CHECK and the decoder read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SqlColumn {
    /// The column, or its elements', as an integer column.
    pub int: IntColumn,
    /// The column, or its elements', as a text column.
    pub text: TextColumn,
    /// An array of it.
    pub list: bool,
    /// `bytea`, in a spelling `#[model]` reads: with or without
    /// `pg_catalog.`, quoted or not. A domain over `bytea` isn't, since its
    /// `sql` text doesn't say what it's over (S5-20).
    pub bytea: bool,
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
    /// `Vec<u8>`: `bytea`, or on an integer array's `sql` a list of `u8`.
    Bytes,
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

/// What `u8` holds, for `Vec<u8>` on an integer array's `sql`.
const U8: Kind = <u8 as Ranged>::KIND;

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

// u8 isn't an `Elem`, so `Vec<u8>` isn't a list here: it's bytea.
impl<T: Ranged + Elem> Ranged for Vec<T> {
    const KIND: Kind = T::KIND.list();
    const COLUMN: &'static str = T::COLUMN_LIST;
    const COLUMN_LIST: &'static str = panic!("a list of lists isn't a field type");
}

impl Ranged for Vec<u8> {
    const KIND: Kind = Kind::Bytes;
    const COLUMN: &'static str = "bytea";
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

/// A `TextEnum` field's CHECK, `__CHK_{table}_{column}_enum__` (R-1055):
/// its labels, and whether the field is a list and lets `NULL` elements
/// through, from the type's [`TextEnumCheck`](crate::pg_types::TextEnumCheck).
impl<T: crate::pg_types::TextEnumCheck> Probe<T> {
    /// The labels as SQL literals, joined.
    pub const ENUM_IN: &'static str = T::IN_LIST;
    /// A list.
    pub const ENUM_LIST: bool = T::LIST;
    /// An `Option`, or a list of them.
    pub const ENUM_OPTION: bool = T::OPTION;
}

/// [`Probe`]'s `TextEnum` consts for any other type: no CHECK. `#[model]`
/// brings it into scope, and the inherent consts come first.
pub trait NotTextEnum {
    /// No labels.
    const ENUM_IN: &'static str = "";
    /// Not a list.
    const ENUM_LIST: bool = false;
    /// Not an `Option`.
    const ENUM_OPTION: bool = false;
}

impl<T: ?Sized> NotTextEnum for Probe<T> {}

/// A `PgDomain` field's column as a foreign key compares it: its base
/// type's (R-0961).
impl<T: crate::pg_types::DomainBase> Probe<T> {
    /// The base type's column.
    pub const COMPARED: &'static str = T::BASE;
}

/// [`Probe`]'s `COMPARED` for a type that isn't a domain: `""`, so the
/// column the type maps to is compared. `#[model]` brings it into scope.
pub trait NotDomain {
    /// None.
    const COMPARED: &'static str = "";
}

impl<T: ?Sized> NotDomain for Probe<T> {}

/// The `TextEnum` CHECK's text for the column `q`, quoted as an identifier
/// (R-1055): `CHECK ("c" IN ('A', 'B'))`, or for a list `CHECK ("c"::text[]
/// <@ ARRAY['A', 'B'])`, every element one of the labels, and for a list of
/// `Option`s `CHECK (array_remove("c"::text[], NULL) <@ ARRAY['A', 'B'])`;
/// none when `labels` is empty, a type that isn't a `TextEnum`.
pub const fn enum_text(
    labels: &'static str,
    list: bool,
    nulls: bool,
    q: &'static str,
) -> CheckText {
    let t = CheckText {
        parts: [""; 24],
        len: 0,
    };
    if labels.is_empty() {
        return t;
    }
    if !list {
        return t
            .push("CHECK (")
            .push(q)
            .push(" IN (")
            .push(labels)
            .push("))");
    }
    let t = if nulls {
        t.push("CHECK (array_remove(")
            .push(q)
            .push("::text[], NULL)")
    } else {
        t.push("CHECK (").push(q).push("::text[]")
    };
    t.push(" <@ ARRAY[").push(labels).push("])")
}

/// The list cast and list carrier `F` gives a list field's column: none,
/// since a list of lists isn't a parameter (`SqlType`'s list constants refuse
/// one at compile time), so a list field compiles and its column only binds
/// one list value. `contracts.md`'s `Column` records the convention: `sql!`'s
/// `[]` form and `.any` refuse such a column at compile time.
impl<E: SqlType> Probe<Vec<E>> {
    /// No list cast.
    pub const LIST_CAST: &'static str = "";
    /// No list carrier: `unknown`, which nothing binds.
    pub const LIST_CARRIER: &'static Type = &Type::UNKNOWN;
    /// A list, which gets the shape CHECK on an array column (S5-14).
    pub const IS_LIST: bool = true;
}

impl<E: SqlType> Probe<Option<Vec<E>>> {
    /// No list cast.
    pub const LIST_CAST: &'static str = "";
    /// No list carrier: `unknown`, which nothing binds.
    pub const LIST_CARRIER: &'static Type = &Type::UNKNOWN;
    /// A list, which gets the shape CHECK on an array column (S5-14).
    pub const IS_LIST: bool = true;
}

/// A list whose element is an `Option`: its shape CHECK lets in a `NULL`
/// element (S5-14).
impl<E: SqlType> Probe<Vec<Option<E>>> {
    /// Its element may be `NULL`.
    pub const NULL_ELEMS: bool = true;
}

/// As for `Vec<Option<E>>`.
impl<E: SqlType> Probe<Option<Vec<Option<E>>>> {
    /// Its element may be `NULL`.
    pub const NULL_ELEMS: bool = true;
}

/// An `Option` field's column may hold `NULL`, however its type is spelled:
/// `#[model]` reads this, not the type as written, so an `Option` behind a
/// type alias is nullable too (R-0186, S5-23).
impl<T> Probe<Option<T>> {
    /// The field may be `None`.
    pub const NULLABLE: bool = true;
}

/// [`Probe`]'s nullability for a type that isn't an `Option`: `#[model]`
/// brings it into scope, and the inherent const on `Option<T>` comes first.
pub trait NotNullable {
    /// Not an `Option`.
    const NULLABLE: bool = false;
}

impl<T: ?Sized> NotNullable for Probe<T> {}

/// [`Probe`]'s list consts for a field that isn't a list: its type's own
/// `SqlType::CAST_LIST` and `LIST_CARRIER`. `#[model]` brings it into scope.
pub trait ListOf {
    /// `CAST_LIST`.
    const LIST_CAST: &'static str;
    /// `LIST_CARRIER`.
    const LIST_CARRIER: &'static Type;
    /// Not a list: the inherent const on a `Vec` comes first.
    const IS_LIST: bool = false;
    /// No `Option` element: the inherent const on a `Vec<Option<E>>` comes
    /// first.
    const NULL_ELEMS: bool = false;
}

impl<T: SqlType + ?Sized> ListOf for Probe<T> {
    // R-1241: a `PgDomain` over a list has no list, as a list field has
    // none, so its column gets the same empty list cast.
    const LIST_CAST: &'static str = if crate::pg_types::list_refused(T::CAST_LIST) {
        ""
    } else {
        T::CAST_LIST
    };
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

/// Whether a field's `sql` fits its type, and if not, why: each is a
/// compile error naming the field (R-0201, R-0763, R-0199, S5-1 to S5-3,
/// S5-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// It fits, or it isn't a type these rules read.
    Ok,
    /// An integer type on a column that isn't an integer column, `numeric`
    /// or `uuid`.
    NotInt,
    /// An integer type on a `numeric` that rounds integers.
    Rounds,
    /// An integer type on a `numeric` with a scale above 0, which stores
    /// fractions (S5-1).
    Fraction,
    /// An integer type on an integer column that doesn't hold all of it.
    Narrower,
    /// An integer type other than `u128` on `uuid` (R-0203).
    NotOnUuid,
    /// A scalar field on an array column (S5-2).
    ScalarOnList,
    /// A list field on a scalar column (S5-2).
    ListOnScalar,
    /// `Vec<u8>` on a scalar integer column, `numeric` or `uuid`.
    BytesOnScalar,
    /// `Vec<u8>` on a column that is neither `bytea` nor an integer array
    /// these rules read (`_int2` is `int2[]`, S13-18): a domain, `text`,
    /// `jsonb` and any other, none of which morm reads it from (S5-20).
    BytesNotBytea,
    /// `char` on a column other than `text`, `varchar` or a one-character
    /// `bpchar` (S5-3).
    NotText,
}

/// Whether `column`, a field's explicit `sql`, fits the field's type,
/// `kind`: R-0201's rule that a column holds the whole type, with the list
/// form matching the field's, and for `char`, a column that holds exactly
/// one character or a text column with the `char_length` CHECK.
pub const fn fit(kind: Kind, column: SqlColumn) -> Fit {
    let (info, list) = match kind {
        Kind::Int(info) => (info, false),
        Kind::IntList(info) => (info, true),
        Kind::Bytes => match column.int {
            // bytea, or an integer array these rules read; nothing else
            // (the owner's answer to step 05's check 4).
            IntColumn::Other if column.bytea => return Fit::Ok,
            IntColumn::Other => return Fit::BytesNotBytea,
            _ if !column.list => return Fit::BytesOnScalar,
            _ => match U8 {
                Kind::Int(info) => (info, true),
                _ => panic!("u8 is an integer type"),
            },
        },
        Kind::Char | Kind::CharList => {
            return match (column.text, column.list, matches!(kind, Kind::CharList)) {
                (TextColumn::Other, _, _) => Fit::NotText,
                (_, true, false) => Fit::ScalarOnList,
                (_, false, true) => Fit::ListOnScalar,
                _ => Fit::Ok,
            };
        }
        Kind::Other => return Fit::Ok,
    };
    let fits = match column.int {
        IntColumn::Other => return Fit::NotInt,
        IntColumn::NumericRounds => return Fit::Rounds,
        IntColumn::NumericScaled => return Fit::Fraction,
        IntColumn::NumericAny => true,
        IntColumn::Uuid => {
            if !info.on_uuid {
                return Fit::NotOnUuid;
            }
            true
        }
        IntColumn::Int2 | IntColumn::Int4 | IntColumn::Int8 | IntColumn::Numeric { .. } => {
            match capacity(column.int) {
                Some((below, above)) => info.min.unsigned_abs() <= below && info.max <= above,
                None => true,
            }
        }
    };
    match (column.list, list) {
        (true, false) => Fit::ScalarOnList,
        (false, true) => Fit::ListOnScalar,
        _ if !fits => Fit::Narrower,
        _ => Fit::Ok,
    }
}

/// Whether `kind` is an integer type, or a list of one, on a `uuid`
/// `column`: refused in a composite, where an integer is written as decimal
/// text and `uuid` reads hex digits (S56-15).
pub const fn int_on_uuid(kind: Kind, column: SqlColumn) -> bool {
    matches!(kind, Kind::Int(_) | Kind::IntList(_)) && matches!(column.int, IntColumn::Uuid)
}

/// The column a field of `kind` maps to with no `sql`.
pub const fn own_column(kind: Kind) -> SqlColumn {
    let (int, text, list) = match kind {
        Kind::Int(info) => (info.own, TextColumn::Other, false),
        Kind::IntList(info) => (info.own, TextColumn::Other, true),
        Kind::Char => (IntColumn::Other, TextColumn::Text, false),
        Kind::CharList => (IntColumn::Other, TextColumn::Text, true),
        Kind::Bytes | Kind::Other => (IntColumn::Other, TextColumn::Other, false),
    };
    SqlColumn {
        int,
        text,
        list,
        bytea: matches!(kind, Kind::Bytes),
    }
}

/// The CHECK a column needs so nothing outside its field's type is stored by
/// any client (R-0190, R-0198, R-0199, R-0202), each term on every element
/// for a list (the owner's answer to step 05's question 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// `min <= v AND v <= max`: the column is wider than the type.
    pub range: bool,
    /// `v = trunc(v)`: the column is `numeric` with no precision (S5-1).
    pub whole: bool,
    /// `v <> 0`: a `NonZero*` type.
    pub nonzero: bool,
    /// `v <> '00000000-0000-0000-0000-000000000000'`: `NonZeroU128` on
    /// `uuid`.
    pub nil_uuid: bool,
    /// `char_length(v) = 1`: `char` on `text` or `varchar`.
    pub char_length: bool,
    /// Each element one character, through casts: a list of `char` on a
    /// `text` or `varchar` array (S5-13).
    pub char_list: bool,
    /// Each term on every element, with `ALL`.
    pub list: bool,
    /// The type's smallest value, as SQL text.
    pub min: &'static str,
    /// The type's largest value, as SQL text.
    pub max: &'static str,
}

/// No CHECK.
const NO_CHECK: Check = Check {
    range: false,
    whole: false,
    nonzero: false,
    nil_uuid: false,
    char_length: false,
    char_list: false,
    list: false,
    min: "",
    max: "",
};

/// The CHECK a field of `kind` on `column` needs. A `Vec<char>` on a `text`
/// or `varchar` array gets the cast-based one (S5-13), and on a
/// one-character `bpchar` array none.
pub const fn check(kind: Kind, column: SqlColumn) -> Check {
    let (info, list) = match kind {
        Kind::Int(info) => (info, false),
        Kind::IntList(info) => (info, true),
        Kind::Bytes => match (U8, column.int, column.list) {
            (Kind::Int(info), int, true) if !matches!(int, IntColumn::Other) => (info, true),
            _ => return NO_CHECK,
        },
        Kind::Char => {
            return Check {
                char_length: matches!(column.text, TextColumn::Text),
                ..NO_CHECK
            };
        }
        Kind::CharList => {
            return Check {
                char_list: column.list && matches!(column.text, TextColumn::Text),
                ..NO_CHECK
            };
        }
        Kind::Other => return NO_CHECK,
    };
    if matches!(column.int, IntColumn::Uuid) {
        return Check {
            nil_uuid: info.nonzero,
            list,
            ..NO_CHECK
        };
    }
    let wider = match capacity(column.int) {
        Some((below, above)) => below > info.min.unsigned_abs() || above > info.max,
        None => true,
    };
    Check {
        range: wider,
        whole: wider && matches!(column.int, IntColumn::NumericAny),
        nonzero: info.nonzero,
        list,
        min: info.min_text,
        max: info.max_text,
        ..NO_CHECK
    }
}

/// A CHECK's text in pieces, [`CheckText::parts`] of them, for
/// [`join`](crate::sqltext::join).
#[derive(Clone, Copy, Debug)]
pub struct CheckText {
    parts: [&'static str; 24],
    len: usize,
}

impl CheckText {
    /// The pieces; none when the column needs no CHECK.
    pub const fn parts(&self) -> &[&'static str] {
        self.parts.split_at(self.len).0
    }

    /// The text's length in bytes, 0 for none.
    pub const fn text_len(&self) -> usize {
        crate::sqltext::join_len(self.parts())
    }

    /// The text, as `N` bytes; `N` is [`text_len`](Self::text_len).
    pub const fn text<const N: usize>(&self) -> [u8; N] {
        crate::sqltext::join::<N>(self.parts())
    }

    const fn push(mut self, piece: &'static str) -> CheckText {
        self.parts[self.len] = piece;
        self.len += 1;
        self
    }
}

/// The nil `uuid`, quoted.
const NIL: &str = "'00000000-0000-0000-0000-000000000000'";

/// `c`'s text for the column `q`, quoted as an identifier: `CHECK ("c" >=
/// MIN AND "c" <= MAX AND "c" = trunc("c") AND "c" <> 0)` and its shorter
/// forms, or for a list `CHECK (MIN <= ALL ("c") AND MAX >= ALL ("c") AND
/// "c" = "c"::numeric(1000,0)[] AND 0 <> ALL ("c"))`, since `trunc` takes no
/// array: the cast rounds each element, so it changes the list only when an
/// element isn't whole. A list of `char` gets `CHECK ("c"::text[] =
/// "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))`: the cast cuts each
/// element to its first character, so the list changes only when one is
/// longer, and `''` is the one shorter element (S5-13).
pub const fn check_text(c: Check, q: &'static str) -> CheckText {
    let mut t = CheckText {
        parts: [""; 24],
        len: 0,
    };
    if !(c.range || c.nonzero || c.nil_uuid || c.char_length || c.char_list) {
        return t;
    }
    t = t.push("CHECK (");
    if c.char_length {
        return t.push("char_length(").push(q).push(") = 1)");
    }
    if c.char_list {
        return t
            .push(q)
            .push("::text[] = ")
            .push(q)
            .push("::varchar(1)[]::text[] AND '' <> ALL (")
            .push(q)
            .push("))");
    }
    if c.nil_uuid {
        return if c.list {
            t.push(NIL).push(" <> ALL (").push(q).push("))")
        } else {
            t.push(q).push(" <> ").push(NIL).push(")")
        };
    }
    if c.range {
        t = if c.list {
            t.push(c.min)
                .push(" <= ALL (")
                .push(q)
                .push(") AND ")
                .push(c.max)
                .push(" >= ALL (")
                .push(q)
                .push(")")
        } else {
            t.push(q)
                .push(" >= ")
                .push(c.min)
                .push(" AND ")
                .push(q)
                .push(" <= ")
                .push(c.max)
        };
    }
    if c.whole {
        t = if c.list {
            t.push(" AND ")
                .push(q)
                .push(" = ")
                .push(q)
                .push("::numeric(1000,0)[]")
        } else {
            t.push(" AND ").push(q).push(" = trunc(").push(q).push(")")
        };
    }
    if c.nonzero {
        if c.range {
            t = t.push(" AND ");
        }
        t = if c.list {
            t.push("0 <> ALL (").push(q).push(")")
        } else {
            t.push(q).push(" <> 0")
        };
    }
    t.push(")")
}

/// A list column's shape CHECK, `__CHK_{table}_{column}_shape__`, for the
/// column `q`, quoted as an identifier (S5-14): `CHECK (array_ndims("c") = 1
/// AND array_position("c", NULL) IS NULL)`, or with `null_elems`, a list of
/// `Option`, only `CHECK (array_ndims("c") = 1)`; none when `list` is false.
/// `array_ndims` is `NULL` for an empty list and a `NULL` column, which pass.
pub const fn shape_text(list: bool, null_elems: bool, q: &'static str) -> CheckText {
    let t = CheckText {
        parts: [""; 24],
        len: 0,
    };
    if !list {
        return t;
    }
    let t = t.push("CHECK (array_ndims(").push(q).push(") = 1");
    if null_elems {
        return t.push(")");
    }
    t.push(" AND array_position(")
        .push(q)
        .push(", NULL) IS NULL)")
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

/// Whether `a[from..from + b.len()]` is `b`, with ASCII case folded when
/// `fold`.
const fn eq_at(a: &[u8], from: usize, b: &[u8], fold: bool) -> bool {
    if from + b.len() > a.len() {
        return false;
    }
    let mut i = 0;
    while i < b.len() {
        let x = if fold {
            a[from + i].to_ascii_lowercase()
        } else {
            a[from + i]
        };
        if x != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `a[from..to]` with the spacing around it left out.
const fn trim(a: &[u8], mut from: usize, mut to: usize) -> (usize, usize) {
    while from < to && a[from].is_ascii_whitespace() {
        from += 1;
    }
    while to > from && a[to - 1].is_ascii_whitespace() {
        to -= 1;
    }
    (from, to)
}

/// Whether `a[from..to]`, spacing around it left out, is `name` unquoted in
/// any case, or `"name"` quoted, as Postgres reads an identifier.
const fn ident(a: &[u8], from: usize, to: usize, name: &[u8]) -> bool {
    let (from, to) = trim(a, from, to);
    if to - from == name.len() + 2 && a[from] == b'"' && a[to - 1] == b'"' {
        return eq_at(a, from + 1, name, false);
    }
    to - from == name.len() && eq_at(a, from, name, true)
}

/// Whether `a[from..to]`, spacing around it left out, is the keyword
/// `name`, unquoted in any case.
const fn keyword(a: &[u8], from: usize, to: usize, name: &[u8]) -> bool {
    let (from, to) = trim(a, from, to);
    to - from == name.len() && eq_at(a, from, name, true)
}

/// R-1131: whether `column`, the column a field's type maps to, is one
/// Postgres allows identity on: `smallint`, `integer` or `bigint`, under any
/// of their names, as the macro reads an `sql` (S5-5): the keywords
/// `smallint`, `integer`, `int` and `bigint` in any case, and the names
/// `int2`, `int4` and `int8` in any case or quoted, with or without
/// `pg_catalog.`, also quoted, with spacing around each part.
pub const fn identity_column(column: &str) -> bool {
    let c = column.as_bytes();
    let mut dot = 0;
    while dot < c.len() && c[dot] != b'.' {
        dot += 1;
    }
    let (from, qualified) = if dot < c.len() {
        if !ident(c, 0, dot, b"pg_catalog") {
            return false;
        }
        (dot + 1, true)
    } else {
        (0, false)
    };
    let to = c.len();
    if ident(c, from, to, b"int2") || ident(c, from, to, b"int4") || ident(c, from, to, b"int8") {
        return true;
    }
    // The keywords aren't names in `pg_catalog`.
    !qualified
        && (keyword(c, from, to, b"smallint")
            || keyword(c, from, to, b"integer")
            || keyword(c, from, to, b"int")
            || keyword(c, from, to, b"bigint"))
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

/// R-1208: whether a field of type `T` sits on a column of type `key`, as
/// `morm_core::cast::type_key` spells it, without loss: `T` carries it, or
/// `key` is a type morm doesn't know (`unknown`) and `T` has a text form,
/// sent as `text` cast to it. `#[model]` calls it in a const assertion, so a
/// type alias resolves to its real type.
pub const fn carries<T: SqlType + ?Sized>(key: &str, unknown: bool) -> bool {
    let list = T::CARRIES;
    let mut i = 0;
    while i < list.len() {
        if crate::model_support::same_text(list[i], key) {
            return true;
        }
        i += 1;
    }
    unknown && T::TEXT_FORM
}

/// [`Probe`]'s `DECIMAL` for a type that isn't `Decimal` or a list or
/// `Option` of one: R-0425's precision check reads it; and its
/// `NEEDS_SQL`, for a type that isn't `Decimal` or `morm::Numeric`, which
/// need their precision stated in an explicit `sql` (R-0186).
pub trait NotDecimal {
    /// Not `Decimal`.
    const DECIMAL: bool = false;
    /// Not an exact number that needs its precision stated.
    const NEEDS_SQL: bool = false;
}

impl<T: ?Sized> NotDecimal for Probe<T> {}

macro_rules! decimal_probe {
    ($($ty:ty),*) => {$(
        #[cfg(feature = "decimal")]
        impl Probe<$ty> {
            /// `Decimal`, which holds 28 significant digits (R-0425).
            pub const DECIMAL: bool = true;
            /// Its precision is stated in an explicit `sql` (R-0186).
            pub const NEEDS_SQL: bool = true;
        }
    )*};
}

macro_rules! numeric_probe {
    ($($ty:ty),*) => {$(
        impl Probe<$ty> {
            /// Its precision is stated in an explicit `sql` (R-0186).
            pub const NEEDS_SQL: bool = true;
        }
    )*};
}

numeric_probe!(
    Numeric,
    Option<Numeric>,
    Vec<Numeric>,
    Vec<Option<Numeric>>,
    Option<Vec<Numeric>>,
    Option<Vec<Option<Numeric>>>
);

decimal_probe!(
    rust_decimal::Decimal,
    Option<rust_decimal::Decimal>,
    Vec<rust_decimal::Decimal>,
    Vec<Option<rust_decimal::Decimal>>,
    Option<Vec<rust_decimal::Decimal>>,
    Option<Vec<Option<rust_decimal::Decimal>>>
);

// R-1208: morm's own wrappers take their inner type's.
macro_rules! wrapper_sql_type {
    ($($w:ident),*) => {$(
        impl<T: SqlType> SqlType for crate::values::$w<T> {
            const CAST: &'static str = T::CAST;
            const CAST_LIST: &'static str = T::CAST_LIST;
            const CARRIER: Type = T::CARRIER;
            const LIST_CARRIER: Type = T::LIST_CARRIER;
            const CARRIES: &'static [&'static str] = T::CARRIES;
            const CARRIES_LIST: &'static [&'static str] = T::CARRIES_LIST;
            const TEXT_FORM: bool = T::TEXT_FORM;
            const READ_AS: &'static str = T::READ_AS;
            const READ_AS_LIST: &'static str = T::READ_AS_LIST;
            const LABELS: &'static [&'static str] = T::LABELS;
        }
    )*};
}

wrapper_sql_type!(OrDefault, WriteOnly);

#[cfg(test)]
mod tests {
    use super::*;

    type Small = u8;

    // covers: R-0186, R-1298
    #[cfg(all(feature = "chrono", feature = "uuid"))]
    #[test]
    fn each_inferred_type_has_its_own_column() {
        use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
        use uuid::Uuid;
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
        // R-1298: each lists its own column type first, and reads with no
        // cast; R-1213 adds the columns it also sits on.
        assert_eq!(<u64 as SqlType>::CARRIES, ["numeric"]);
        assert_eq!(<u64 as SqlType>::CARRIES_LIST, ["numeric[]"]);
        assert_eq!(<u8 as SqlType>::CARRIES_LIST[0], "bytea");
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
        let own = |k: Kind| text(k, own_column(k));
        assert_eq!(
            own(Probe::<i8>::KIND),
            r#"CHECK ("c" >= -128 AND "c" <= 127)"#
        );
        assert_eq!(own(Probe::<u8>::KIND), r#"CHECK ("c" >= 0 AND "c" <= 255)"#);
        assert_eq!(
            own(Probe::<u16>::KIND),
            r#"CHECK ("c" >= 0 AND "c" <= 65535)"#
        );
        assert_eq!(
            own(Probe::<u32>::KIND),
            r#"CHECK ("c" >= 0 AND "c" <= 4294967295)"#
        );
        for k in [Probe::<u64>::KIND, Probe::<i128>::KIND, Probe::<u128>::KIND] {
            assert!(check(k, own_column(k)).range);
            assert!(
                !check(k, own_column(k)).whole,
                "numeric(p,0) holds whole numbers"
            );
        }
        for k in [Probe::<i16>::KIND, Probe::<i32>::KIND, Probe::<i64>::KIND] {
            assert_eq!(own(k), "");
        }
        assert_eq!(own(Probe::<NonZeroI64>::KIND), r#"CHECK ("c" <> 0)"#);
        assert_eq!(
            own(Probe::<NonZeroU8>::KIND),
            r#"CHECK ("c" >= 0 AND "c" <= 255 AND "c" <> 0)"#
        );
        assert_eq!(own(Probe::<char>::KIND), r#"CHECK (char_length("c") = 1)"#);
        assert_eq!(own(Probe::<Vec<u8>>::KIND), "");
        assert_eq!(own(Probe::<Option<Vec<u8>>>::KIND), "");
        // The owner's answer to question 2: an integer list gets the same
        // terms on each element; a list of char the cast-based one (S5-13).
        assert_eq!(
            own(Probe::<Vec<u16>>::KIND),
            r#"CHECK (0 <= ALL ("c") AND 65535 >= ALL ("c"))"#
        );
        assert_eq!(
            own(Probe::<Vec<Option<NonZeroU8>>>::KIND),
            r#"CHECK (0 <= ALL ("c") AND 255 >= ALL ("c") AND 0 <> ALL ("c"))"#
        );
        assert_eq!(
            own(Probe::<Vec<NonZeroI64>>::KIND),
            r#"CHECK (0 <> ALL ("c"))"#
        );
        assert_eq!(own(Probe::<Vec<i64>>::KIND), "");
        assert_eq!(
            own(Probe::<Vec<char>>::KIND),
            r#"CHECK ("c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))"#
        );
        assert_eq!(
            own(Probe::<Vec<Option<char>>>::KIND),
            own(Probe::<Vec<char>>::KIND)
        );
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

    /// `kind`'s CHECK on `column`, for a column named `c`.
    fn text(kind: Kind, column: SqlColumn) -> String {
        check_text(check(kind, column), "\"c\"").parts().concat()
    }

    /// A scalar integer column.
    fn int(int: IntColumn) -> SqlColumn {
        SqlColumn {
            int,
            text: TextColumn::Other,
            list: false,
            bytea: false,
        }
    }

    /// An array of an integer column.
    fn ints(column: IntColumn) -> SqlColumn {
        SqlColumn {
            list: true,
            ..int(column)
        }
    }

    /// A text column, scalar or array.
    fn texts(text: TextColumn, list: bool) -> SqlColumn {
        SqlColumn {
            int: IntColumn::Other,
            text,
            list,
            bytea: false,
        }
    }

    // covers: R-0201, R-0202, R-0203, R-0763
    #[test]
    fn an_explicit_column_only_widens() {
        let k = |kind: Kind, column| (fit(kind, column), text(kind, column));
        // u32 on numeric, i32 on bigint: wider, with the range CHECK; on
        // numeric with no precision, whole numbers only (S5-1).
        assert_eq!(
            k(Probe::<u32>::KIND, int(IntColumn::NumericAny)),
            (
                Fit::Ok,
                r#"CHECK ("c" >= 0 AND "c" <= 4294967295 AND "c" = trunc("c"))"#.into()
            )
        );
        assert_eq!(
            text(Probe::<NonZeroU32>::KIND, int(IntColumn::NumericAny)),
            r#"CHECK ("c" >= 0 AND "c" <= 4294967295 AND "c" = trunc("c") AND "c" <> 0)"#
        );
        assert_eq!(
            k(Probe::<i32>::KIND, int(IntColumn::Int8)),
            (
                Fit::Ok,
                r#"CHECK ("c" >= -2147483648 AND "c" <= 2147483647)"#.into()
            )
        );
        assert_eq!(
            fit(Probe::<i64>::KIND, int(IntColumn::Numeric { whole: 19 })),
            Fit::Ok
        );
        // Narrower: u64 on bigint, i64 on integer, u64 on numeric(19,0).
        let narrower = |kind, column| fit(kind, int(column)) == Fit::Narrower;
        assert!(narrower(Probe::<u64>::KIND, IntColumn::Int8));
        assert!(narrower(Probe::<i64>::KIND, IntColumn::Int4));
        assert!(narrower(
            Probe::<u64>::KIND,
            IntColumn::Numeric { whole: 19 }
        ));
        assert_eq!(
            fit(Probe::<u64>::KIND, int(IntColumn::Numeric { whole: 20 })),
            Fit::Ok
        );
        assert!(narrower(
            Probe::<i128>::KIND,
            IntColumn::Numeric { whole: 38 }
        ));
        assert_eq!(
            fit(Probe::<i128>::KIND, int(IntColumn::Numeric { whole: 39 })),
            Fit::Ok
        );
        assert_eq!(fit(Probe::<u16>::KIND, int(IntColumn::Int4)), Fit::Ok);
        assert!(narrower(Probe::<u16>::KIND, IntColumn::Int2));
        assert_eq!(
            fit(Probe::<i8>::KIND, int(IntColumn::NumericRounds)),
            Fit::Rounds
        );
        // S5-1: a scale above 0 stores fractions.
        assert_eq!(
            fit(Probe::<i8>::KIND, int(IntColumn::NumericScaled)),
            Fit::Fraction
        );
        assert_eq!(fit(Probe::<i8>::KIND, int(IntColumn::Other)), Fit::NotInt);
        // Exactly the type: no CHECK.
        assert_eq!(
            k(Probe::<i64>::KIND, int(IntColumn::Int8)),
            (Fit::Ok, String::new())
        );
        assert!(
            check(Probe::<u128>::KIND, int(IntColumn::Numeric { whole: 39 })).range,
            "numeric(39,0) holds more than u128"
        );
        // R-0203: u128 on uuid is 16 bytes, exactly the type; no other
        // integer sits there, and saying it's narrower would be false (S5-6).
        assert_eq!(
            k(Probe::<u128>::KIND, int(IntColumn::Uuid)),
            (Fit::Ok, String::new())
        );
        assert_eq!(
            text(Probe::<NonZeroU128>::KIND, int(IntColumn::Uuid)),
            "CHECK (\"c\" <> '00000000-0000-0000-0000-000000000000')"
        );
        assert_eq!(
            text(Probe::<Vec<NonZeroU128>>::KIND, ints(IntColumn::Uuid)),
            "CHECK ('00000000-0000-0000-0000-000000000000' <> ALL (\"c\"))"
        );
        assert_eq!(
            fit(Probe::<u64>::KIND, int(IntColumn::Uuid)),
            Fit::NotOnUuid
        );
        // A list is checked element by element, and only on a list column
        // (S5-2); a type that isn't one of these isn't checked here.
        assert_eq!(
            fit(Probe::<Vec<u64>>::KIND, ints(IntColumn::Int8)),
            Fit::Narrower
        );
        assert_eq!(
            fit(Probe::<Vec<u16>>::KIND, int(IntColumn::Int4)),
            Fit::ListOnScalar
        );
        assert_eq!(
            fit(Probe::<u16>::KIND, ints(IntColumn::Int4)),
            Fit::ScalarOnList
        );
        assert_eq!(
            k(Probe::<Vec<i16>>::KIND, ints(IntColumn::Int4)),
            (
                Fit::Ok,
                r#"CHECK (-32768 <= ALL ("c") AND 32767 >= ALL ("c"))"#.into()
            )
        );
        assert_eq!(
            text(Probe::<Vec<u32>>::KIND, ints(IntColumn::NumericAny)),
            r#"CHECK (0 <= ALL ("c") AND 4294967295 >= ALL ("c") AND "c" = "c"::numeric(1000,0)[])"#
        );
        assert_eq!(
            fit(Probe::<Vec<u32>>::KIND, ints(IntColumn::NumericScaled)),
            Fit::Fraction
        );
        // Vec<u8>: bytea, or on an integer array a list of u8, each element
        // checked (question 2's note); never on a scalar integer column, and
        // never on any other column: `_int2`, a domain, text (check 4).
        let bytea = SqlColumn {
            bytea: true,
            ..int(IntColumn::Other)
        };
        assert_eq!(k(Probe::<Vec<u8>>::KIND, bytea), (Fit::Ok, String::new()));
        assert_eq!(
            k(Probe::<Option<Vec<u8>>>::KIND, bytea),
            (Fit::Ok, String::new())
        );
        for other in [
            int(IntColumn::Other),
            texts(TextColumn::Text, false),
            texts(TextColumn::Text, true),
            ints(IntColumn::Other),
        ] {
            assert_eq!(fit(Probe::<Vec<u8>>::KIND, other), Fit::BytesNotBytea);
            assert_eq!(
                fit(Probe::<Option<Vec<u8>>>::KIND, other),
                Fit::BytesNotBytea
            );
        }
        assert_eq!(
            fit(Probe::<Vec<u8>>::KIND, own_column(Probe::<Vec<u8>>::KIND)),
            Fit::Ok
        );
        assert_eq!(
            k(Probe::<Vec<u8>>::KIND, ints(IntColumn::Int2)),
            (
                Fit::Ok,
                r#"CHECK (0 <= ALL ("c") AND 255 >= ALL ("c"))"#.into()
            )
        );
        assert_eq!(
            fit(Probe::<Vec<u8>>::KIND, int(IntColumn::Int2)),
            Fit::BytesOnScalar
        );
        assert_eq!(
            fit(Probe::<Vec<u8>>::KIND, ints(IntColumn::NumericScaled)),
            Fit::Fraction
        );
        assert_eq!(fit(Probe::<String>::KIND, int(IntColumn::Int2)), Fit::Ok);
    }

    // covers: R-0199, R-0201
    #[test]
    fn a_char_sits_on_text_varchar_or_one_character_bpchar() {
        let k = |kind: Kind, column| (fit(kind, column), text(kind, column));
        // S5-3: text and varchar need the CHECK; char(1) holds exactly one
        // character already, padding '' to ' '.
        assert_eq!(
            k(Probe::<char>::KIND, texts(TextColumn::Text, false)),
            (Fit::Ok, r#"CHECK (char_length("c") = 1)"#.into())
        );
        assert_eq!(
            k(Probe::<char>::KIND, texts(TextColumn::Bpchar1, false)),
            (Fit::Ok, String::new())
        );
        assert_eq!(
            fit(Probe::<char>::KIND, texts(TextColumn::Other, false)),
            Fit::NotText
        );
        assert_eq!(fit(Probe::<char>::KIND, int(IntColumn::Int4)), Fit::NotText);
        assert_eq!(
            fit(Probe::<char>::KIND, texts(TextColumn::Text, true)),
            Fit::ScalarOnList
        );
        assert_eq!(
            k(Probe::<Vec<char>>::KIND, texts(TextColumn::Bpchar1, true)),
            (Fit::Ok, String::new())
        );
        // S5-13: on a text or varchar array, each element one character,
        // through casts.
        assert_eq!(
            k(Probe::<Vec<char>>::KIND, texts(TextColumn::Text, true)),
            (
                Fit::Ok,
                r#"CHECK ("c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))"#.into()
            )
        );
        assert_eq!(
            fit(Probe::<Vec<char>>::KIND, texts(TextColumn::Text, false)),
            Fit::ListOnScalar
        );
    }

    // covers: R-0190
    #[test]
    fn a_list_gets_the_shape_check() {
        // S5-14: one dimension, and no NULL element unless it's an Option.
        let shape =
            |list: bool, null_elems: bool| shape_text(list, null_elems, "\"c\"").parts().concat();
        assert_eq!(
            shape(true, false),
            r#"CHECK (array_ndims("c") = 1 AND array_position("c", NULL) IS NULL)"#
        );
        assert_eq!(shape(true, true), r#"CHECK (array_ndims("c") = 1)"#);
        assert_eq!(shape(false, false), "");
        // Which a field's type is, through `Probe`.
        #[allow(unused_imports)]
        use super::ListOf as _;
        const FACTS: [(bool, bool); 7] = [
            (Probe::<Vec<u16>>::IS_LIST, Probe::<Vec<u16>>::NULL_ELEMS),
            (
                Probe::<Vec<Option<u16>>>::IS_LIST,
                Probe::<Vec<Option<u16>>>::NULL_ELEMS,
            ),
            (
                Probe::<Option<Vec<String>>>::IS_LIST,
                Probe::<Option<Vec<String>>>::NULL_ELEMS,
            ),
            (
                Probe::<Option<Vec<Option<char>>>>::IS_LIST,
                Probe::<Option<Vec<Option<char>>>>::NULL_ELEMS,
            ),
            (Probe::<Vec<u8>>::IS_LIST, Probe::<Vec<u8>>::NULL_ELEMS),
            (Probe::<u16>::IS_LIST, Probe::<u16>::NULL_ELEMS),
            (
                Probe::<Option<String>>::IS_LIST,
                Probe::<Option<String>>::NULL_ELEMS,
            ),
        ];
        assert_eq!(
            FACTS,
            [
                (true, false),
                (true, true),
                (true, false),
                (true, true),
                (true, false),
                (false, false),
                (false, false),
            ]
        );
    }

    // covers: R-1131
    #[test]
    fn identity_takes_the_three_integer_columns() {
        // S5-5: every name of the three, as a user type's CAST may spell it.
        for c in [
            "int2",
            "int4",
            "int8",
            "INT8",
            "smallint",
            "integer",
            "int",
            "bigint",
            "BigInt",
            " bigint ",
            "\"int8\"",
            "pg_catalog.int4",
            "\"pg_catalog\".\"int2\"",
            "PG_CATALOG . INT8",
        ] {
            assert!(identity_column(c), "{c}");
        }
        for c in [
            "numeric(20,0)",
            "numeric",
            "int16",
            "text",
            "uuid",
            "",
            "\"INT8\"",
            "\"bigint\"",
            "pg_catalog.bigint",
            "public.int8",
            "\"PG_CATALOG\".int8",
            "int8[]",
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
