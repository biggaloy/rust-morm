//! Step 13's unit tests, in morm's own tests so the schema metadata is
//! compiled in, as in `model_tests.rs`: `SqlType`'s table for every type morm
//! maps (R-1213); every type it maps converts into a field and is a `.set`
//! value and, where it can be one, a key, by value and by reference, with no
//! `morm::field_value!` line here (T-0334); `Decimal` and `Numeric` take a
//! literal default and `min` and `max` exactly, each bound checked at its
//! boundary, and written as a CHECK with `db_check` (R-1299); a value past a
//! `numeric` column's scale is a validation error on write (R-0424); and
//! `Uuid::now_v7` (R-0050).
//!
//! The timestamps are chrono's with its opt-in `chrono` feature, and the
//! `time` crate's, morm's default, without it (R-0049), through the aliases
//! below, so the default build checks `time`'s and a build with `chrono`
//! checks chrono's.
#![allow(
    dead_code,
    reason = "each model's borrowed form is generated and unused here"
)]

use std::net::IpAddr;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};
use std::ops::Bound;

use rust_decimal::Decimal;
use tokio_postgres::types::Type;

use crate::__private::{Rules, carries};
use crate::query::IntoField;
use crate::{Change, Changes, Conn, Numeric, Range, SqlType, Timestamp, Uuid, model};

/// An instant, a wall time, a date and a time of day: chrono's.
#[cfg(feature = "chrono")]
mod times {
    pub type Tstz = chrono::DateTime<chrono::Utc>;
    pub type Ts = chrono::NaiveDateTime;
    pub type Day = chrono::NaiveDate;
    pub type Tod = chrono::NaiveTime;

    pub fn at() -> Tstz {
        chrono::DateTime::from_timestamp_micros(1_777_636_800_250_000).unwrap()
    }
    pub fn wall(at: Tstz) -> Ts {
        at.naive_utc()
    }
    pub fn day(at: Tstz) -> Day {
        at.date_naive()
    }
    pub fn tod(at: Tstz) -> Tod {
        at.time()
    }
}

/// The same, the `time` crate's, morm's default.
#[cfg(not(feature = "chrono"))]
mod times {
    pub type Tstz = time::OffsetDateTime;
    pub type Ts = time::PrimitiveDateTime;
    pub type Day = time::Date;
    pub type Tod = time::Time;

    pub fn at() -> Tstz {
        time::OffsetDateTime::from_unix_timestamp_nanos(1_777_636_800_250_000_000).unwrap()
    }
    pub fn wall(at: Tstz) -> Ts {
        time::PrimitiveDateTime::new(at.date(), at.time())
    }
    pub fn day(at: Tstz) -> Day {
        at.date()
    }
    pub fn tod(at: Tstz) -> Tod {
        at.time()
    }
}

use times::{Day, Tod, Ts, Tstz, at, day, tod, wall};

// covers: R-1213
#[test]
fn sql_type_lists_each_column_each_type_carries() {
    fn of<T: SqlType + ?Sized>() -> (&'static str, Type, &'static [&'static str], bool) {
        (T::CAST, T::CARRIER, T::CARRIES, T::TEXT_FORM)
    }
    // Integers: own column, every wider integer column, and numeric.
    assert_eq!(of::<i8>().2, ["int2", "int4", "int8", "numeric"]);
    assert_eq!(of::<u8>().2, ["int2", "int4", "int8", "numeric"]);
    assert_eq!(of::<u16>().2, ["int4", "int8", "numeric"]);
    assert_eq!(of::<u32>().2, ["int8", "numeric"]);
    assert_eq!(of::<u64>().2, ["numeric"]);
    assert_eq!(of::<i128>().2, ["numeric"]);
    assert_eq!(of::<u128>().2, ["numeric", "uuid"]);
    assert_eq!(of::<NonZeroI64>().2, of::<i64>().2);
    assert_eq!(of::<NonZeroU128>().2, of::<u128>().2);
    assert_eq!(of::<NonZeroU16>().0, "int4");
    // u8's list is bytea, and on an integer array a list of numbers.
    assert_eq!(<Vec<u8> as SqlType>::CAST, "bytea");
    assert_eq!(
        <Vec<u8> as SqlType>::CARRIES,
        ["bytea", "int2[]", "int4[]", "int8[]", "numeric[]"]
    );
    // Floats: f32 also carries float8.
    assert_eq!(of::<f32>().2, ["float4", "float8"]);
    assert_eq!(of::<f64>().2, ["float8"]);
    assert_eq!(of::<bool>().2, ["bool"]);
    // The string types carry the text columns, with a text form; char
    // carries varchar and bpchar, with none.
    let text = ["text", "varchar", "bpchar", "citext", "json", "jsonb"];
    for t in [
        of::<String>(),
        of::<str>(),
        of::<&str>(),
        of::<Box<str>>(),
        of::<std::borrow::Cow<'_, str>>(),
    ] {
        assert_eq!((t.0, t.2, t.3), ("text", &text[..], true));
    }
    assert_eq!(
        of::<char>(),
        (
            "text",
            Type::TEXT,
            &["text", "varchar", "bpchar"][..],
            false
        )
    );
    // The exact numbers, uuid, times, json and addresses.
    assert_eq!(
        of::<Decimal>(),
        ("numeric", Type::NUMERIC, &["numeric"][..], false)
    );
    assert_eq!(
        of::<Numeric>(),
        ("numeric", Type::NUMERIC, &["numeric"][..], false)
    );
    assert_eq!(of::<Uuid>().2, ["uuid"]);
    assert_eq!(of::<Tstz>().2, ["timestamptz", "timestamp"]);
    assert_eq!(of::<Timestamp>().2, ["timestamptz", "timestamp"]);
    assert_eq!(of::<Ts>().2, ["timestamp", "timestamptz"]);
    assert_eq!(of::<Day>().2, ["date"]);
    assert_eq!(of::<Tod>().2, ["time"]);
    assert_eq!(of::<serde_json::Value>().2, ["jsonb", "json"]);
    assert_eq!(
        of::<IpAddr>(),
        ("inet", Type::INET, &["inet", "cidr"][..], false)
    );
    // Ranges, by T.
    assert_eq!(of::<Range<i32>>().0, "int4range");
    assert_eq!(of::<Range<i64>>().1, Type::INT8_RANGE);
    assert_eq!(of::<Range<Decimal>>().0, "numrange");
    assert_eq!(of::<Range<Numeric>>().0, "numrange");
    assert_eq!(of::<Range<Ts>>().0, "tsrange");
    assert_eq!(of::<Range<Tstz>>().0, "tstzrange");
    assert_eq!(of::<Range<Timestamp>>().0, "tstzrange");
    assert_eq!(of::<Range<Day>>().0, "daterange");
    assert_eq!(<Range<i32> as SqlType>::CAST_LIST, "int4range[]");
    // A list carries each of its element's columns with [], and takes its
    // element's text form; Option and &T take T's.
    assert_eq!(
        <Vec<String> as SqlType>::CARRIES,
        [
            "text[]",
            "varchar[]",
            "bpchar[]",
            "citext[]",
            "json[]",
            "jsonb[]"
        ]
    );
    assert_eq!(
        <Vec<i16> as SqlType>::CARRIES,
        ["int2[]", "int4[]", "int8[]", "numeric[]"]
    );
    const { assert!(<Vec<String> as SqlType>::TEXT_FORM) };
    assert_eq!(<Option<u32> as SqlType>::CARRIES, ["int8", "numeric"]);
    assert_eq!(<&u32 as SqlType>::CARRIER, Type::INT8);
    // Every carrier is built in; READ_AS is empty for each of these.
    for read_as in [
        <Decimal as SqlType>::READ_AS,
        <Numeric as SqlType>::READ_AS_LIST,
        <Vec<IpAddr> as SqlType>::READ_AS,
        <Range<i64> as SqlType>::READ_AS,
    ] {
        assert_eq!(read_as, "");
    }
    // morm's wrappers take their inner type's.
    assert_eq!(<crate::OrDefault<u8> as SqlType>::CARRIES, of::<u8>().2);
}

// covers: R-1208
#[test]
fn a_field_sits_on_a_column_its_type_carries() {
    // What #[model]'s const assertion asks.
    const {
        assert!(carries::<u32>("numeric", false));
        assert!(!carries::<u64>("int8", false));
        assert!(carries::<u128>("uuid", false));
        assert!(carries::<String>("citext", false));
        assert!(carries::<String>("ltree", true));
        assert!(!carries::<char>("ltree", true));
        assert!(!carries::<Vec<f32>>("vector", true));
        assert!(carries::<Vec<String>>("bpchar[]", false));
        assert!(carries::<Vec<i16>>("int4[]", false));
        assert!(!carries::<f64>("numeric", false));
        assert!(!carries::<i32>("text", false));
    }
}

/// A sample value of each type morm maps.
macro_rules! samples {
    () => {
        (
            -3_i8,
            -3_i16,
            -3_i32,
            -3_i64,
            -3_i128,
            3_u8,
            3_u16,
            3_u32,
            3_u64,
            3_u128,
            NonZeroI8::new(3).unwrap(),
            NonZeroI16::new(3).unwrap(),
            NonZeroI32::new(3).unwrap(),
            NonZeroI64::new(3).unwrap(),
            NonZeroI128::new(3).unwrap(),
            NonZeroU8::new(3).unwrap(),
            NonZeroU16::new(3).unwrap(),
            NonZeroU32::new(3).unwrap(),
            NonZeroU64::new(3).unwrap(),
            NonZeroU128::new(3).unwrap(),
        )
    };
}

/// One field of each type morm maps, and an `Option` of each.
#[model(table = "every13", no_default)]
pub struct Every13 {
    #[col(pk)]
    pub id: i64,
    pub v_i8: i8,
    pub v_u128: u128,
    pub v_nz: NonZeroU16,
    pub v_f32: f32,
    pub v_f64: f64,
    pub v_bool: bool,
    pub v_char: char,
    pub v_text: String,
    pub v_bytes: Vec<u8>,
    #[col(sql = "numeric(12,2)")]
    pub v_decimal: Decimal,
    #[col(sql = "numeric")]
    pub v_numeric: Numeric,
    pub v_uuid: Uuid,
    pub v_tstz: Tstz,
    pub v_stamp: Timestamp,
    pub v_ts: Ts,
    pub v_date: Day,
    pub v_time: Tod,
    pub v_json: serde_json::Value,
    pub v_ip: IpAddr,
    pub v_range: Range<i32>,
    pub v_list: Vec<i32>,
    #[col(sql = "numeric(12,2)")]
    pub o_decimal: Option<Decimal>,
    #[col(sql = "numeric")]
    pub o_numeric: Option<Numeric>,
    pub o_tstz: Option<Tstz>,
    pub o_ts: Option<Ts>,
    pub o_date: Option<Day>,
    pub o_time: Option<Tod>,
    pub o_json: Option<serde_json::Value>,
    pub o_ip: Option<IpAddr>,
    pub o_range: Option<Range<i32>>,
    pub o_nz: Option<NonZeroU16>,
}

/// Each form converts into the field's type: the value and a reference to
/// it, and `None`, `Some(v)`, `v`, `&v` and `&Some(v)` into an `Option`.
fn converts<T>(v: T)
where
    T: IntoField<T> + IntoField<Option<T>> + Clone + PartialEq,
    for<'a> &'a T: IntoField<T> + IntoField<Option<T>>,
    Option<T>: IntoField<Option<T>> + Clone,
    for<'a> &'a Option<T>: IntoField<Option<T>>,
{
    let by_ref: T = (&v).into_field();
    assert!(by_ref == v);
    let by_value: T = v.clone().into_field();
    assert!(by_value == v);
    let from_slice: T = IntoField::<T>::to_field(&v);
    assert!(from_slice == v);
    let none: Option<T> = None.into_field();
    assert!(none.is_none());
    let some: Option<T> = Some(v.clone()).into_field();
    assert!(some == Some(v.clone()));
    let plain: Option<T> = v.clone().into_field();
    assert!(plain == Some(v.clone()));
    let plain_ref: Option<T> = (&v).into_field();
    assert!(plain_ref == Some(v.clone()));
    let some_ref: Option<T> = (&Some(v.clone())).into_field();
    assert!(some_ref == Some(v));
}

macro_rules! converts {
    ($($v:expr),* $(,)?) => {$(converts($v);)*};
}
/// `Changes::set` takes each form on a field and an `Option` field of it.
macro_rules! sets {
    ($changes:ident, $($field:ident, $opt:ident = $v:expr);* $(;)?) => {$({
        let v = $v;
        $changes.set(Every13::F.$field, v.clone());
        $changes.set(Every13::F.$field, &v);
        assert!(matches!($changes.get(Every13::F.$field), Some(Change::Value(got)) if *got == v));
        $changes.set(Every13::F.$opt, None);
        $changes.set(Every13::F.$opt, Some(v.clone()));
        $changes.set(Every13::F.$opt, v.clone());
        $changes.set(Every13::F.$opt, &v);
        $changes.set(Every13::F.$opt, &Some(v.clone()));
        assert!(matches!($changes.get(Every13::F.$opt), Some(Change::Value(Some(got))) if *got == v));
    })*};
}

// covers: T-0334
#[test]
fn every_type_morm_maps_converts_into_a_field_and_is_a_set_value() {
    let s = samples!();
    converts!(s.0, s.1, s.2, s.3, s.4, s.5, s.6, s.7, s.8, s.9);
    converts!(s.10, s.11, s.12, s.13, s.14, s.15, s.16, s.17, s.18, s.19);
    converts!(
        1.5_f32,
        2.5_f64,
        true,
        'x',
        String::from("s"),
        vec![1_u8, 2],
        Decimal::new(125, 2),
        "1.25".parse::<Numeric>().unwrap(),
        Uuid::nil(),
        at(),
        Timestamp::from_unix_micros(7),
        wall(at()),
        day(at()),
        tod(at()),
        serde_json::json!({"a": 1}),
        "10.0.0.1".parse::<IpAddr>().unwrap(),
        Range::Bounds {
            lower: Bound::Included(1_i32),
            upper: Bound::Unbounded
        },
        vec![1_i32],
    );
    let mut changes = Changes::<Every13>::new();
    sets!(changes,
        v_decimal, o_decimal = Decimal::new(125, 2);
        v_numeric, o_numeric = "1.25".parse::<Numeric>().unwrap();
        v_tstz, o_tstz = at();
        v_ts, o_ts = wall(at());
        v_date, o_date = day(at());
        v_time, o_time = tod(at());
        v_json, o_json = serde_json::json!([1, 2]);
        v_ip, o_ip = "::1".parse::<IpAddr>().unwrap();
        v_range, o_range = Range::<i32>::Empty;
        v_nz, o_nz = NonZeroU16::new(9).unwrap();
    );
    // The rest, on their own fields.
    changes.set(Every13::F.v_i8, -1_i8);
    changes.set(Every13::F.v_u128, u128::MAX);
    changes.set(Every13::F.v_f32, 1.5_f32);
    changes.set(Every13::F.v_f64, 2.5_f64);
    changes.set(Every13::F.v_bool, true);
    changes.set(Every13::F.v_char, 'c');
    changes.set(Every13::F.v_text, "t");
    changes.set(Every13::F.v_bytes, &[1_u8][..]);
    changes.set(Every13::F.v_uuid, Uuid::nil());
    changes.set(Every13::F.v_stamp, Timestamp::from_unix_micros(1));
    changes.set(Every13::F.v_list, vec![1_i32]);
    // A narrower integer converts too.
    changes.set(Every13::F.v_u128, 7_u8);
    assert!(matches!(
        changes.get(Every13::F.v_u128),
        Some(Change::Value(7))
    ));
    assert_eq!(changes.len(), 31);
}

/// A model keyed by `$ty` alone, and one keyed by it beside an `i64`.
macro_rules! keyed {
    ($($one:ident, $two:ident: $ty:ty $(= $sql:literal)?;)*) => {$(
        #[model(no_default)]
        pub struct $one {
            #[col(pk $(, sql = $sql)?)]
            pub id: $ty,
        }

        #[model(no_default)]
        pub struct $two {
            #[col(pk $(, sql = $sql)?)]
            pub id: $ty,
            #[col(pk)]
            pub n: i64,
        }

        // Writes by key need Hooks, which step 24 derives; none here.
        impl crate::Hooks for $one {
            const OVERRIDES: crate::Overrides<Self> = crate::__private::overrides(&[]);
        }

        impl crate::Hooks for $two {
            const OVERRIDES: crate::Overrides<Self> = crate::__private::overrides(&[]);
        }
    )*};
}

keyed!(
    KeyI8, PairI8: i8;
    KeyU128, PairU128: u128;
    KeyNz, PairNz: NonZeroI64;
    KeyBool, PairBool: bool;
    KeyChar, PairChar: char;
    KeyText, PairText: String;
    KeyBytes, PairBytes: Vec<u8>;
    KeyDecimal, PairDecimal: Decimal = "numeric(12,2)";
    KeyNumeric, PairNumeric: Numeric = "numeric";
    KeyUuid, PairUuid: Uuid;
    KeyTstz, PairTstz: Tstz;
    KeyStamp, PairStamp: Timestamp;
    KeyTs, PairTs: Ts;
    KeyDate, PairDate: Day;
    KeyTime, PairTime: Tod;
    KeyIp, PairIp: IpAddr;
);

/// Each key type, by value and by reference, as the key of `update`,
/// `delete` and `delete_ids`, and inside a composite key's tuple: type
/// checked, not run.
macro_rules! keys {
    ($conn:ident, $($one:ident, $two:ident = $v:expr;)*) => {$({
        let v = $v;
        let _ = $conn.update::<$one>(v.clone());
        let _ = $conn.update::<$one>(&v);
        let _ = $conn.delete::<$one>(v.clone());
        let _ = $conn.delete::<$one>(&v);
        let _ = $conn.delete_ids::<$one>(std::slice::from_ref(&v));
        let _ = $conn.delete_ids::<$one>(&[&v]);
        let _ = $conn.update::<$two>((v.clone(), 1_i64));
        let _ = $conn.update::<$two>((&v, &1_i64));
        let _ = $conn.delete::<$two>((&v, 1_i32));
        let _ = $conn.delete_ids::<$two>(&[(&v, 1_i64)]);
    })*};
}

fn keys_on<C: Conn>(conn: &C) {
    keys!(conn,
        KeyI8, PairI8 = -3_i8;
        KeyU128, PairU128 = u128::MAX;
        KeyNz, PairNz = NonZeroI64::new(3).unwrap();
        KeyBool, PairBool = true;
        KeyChar, PairChar = 'x';
        KeyText, PairText = String::from("k");
        KeyBytes, PairBytes = vec![1_u8];
        KeyDecimal, PairDecimal = Decimal::new(125, 2);
        KeyNumeric, PairNumeric = "1.25".parse::<Numeric>().unwrap();
        KeyUuid, PairUuid = Uuid::nil();
        KeyTstz, PairTstz = at();
        KeyStamp, PairStamp = Timestamp::from_unix_micros(5);
        KeyTs, PairTs = wall(at());
        KeyDate, PairDate = day(at());
        KeyTime, PairTime = tod(at());
        KeyIp, PairIp = "10.0.0.1".parse::<IpAddr>().unwrap();
    );
    // A narrower integer and a &str convert into the key type.
    let _ = conn.update::<KeyU128>(7_u8);
    let _ = conn.delete::<KeyText>("k");
}

// covers: T-0334
#[test]
fn each_key_type_is_a_key_by_value_and_by_reference() {
    let _ = keys_on::<crate::Db>;
    let _ = keys_on::<crate::Tx>;
}

/// R-1299's example, with bounds, and R-0424's scale.
#[model(table = "priced13", no_default)]
pub struct Priced13 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(12,2)", default = "0", min = 0, max = 100.5, db_check)]
    pub price: Decimal,
    #[col(sql = "numeric(40,2)", default = "-1.25", min = -1.25, db_check)]
    pub total: Numeric,
    #[col(sql = "numeric(6,2)")]
    pub plain: Option<Decimal>,
    #[col(sql = "numeric(8,-2)")]
    pub hundreds: Numeric,
}

fn priced(price: &str, total: &str) -> Priced13 {
    Priced13 {
        id: 1,
        price: price.parse().unwrap(),
        total: total.parse().unwrap(),
        plain: None,
        hundreds: "100".parse().unwrap(),
    }
}

/// The codes of the row's validation errors, by field.
fn refused(row: &Priced13) -> Vec<(&'static str, &'static str)> {
    let mut errors = crate::ValidationErrors::new();
    row.check_rules(&mut errors);
    errors
        .errors()
        .iter()
        .map(|e| (e.field.unwrap_or(""), e.code))
        .collect()
}

// covers: R-1299
#[test]
fn decimal_and_numeric_take_literal_defaults_and_bounds_exactly() {
    let d = Priced13::new(1, "100".parse().unwrap());
    assert_eq!(d.price, Decimal::ZERO);
    assert_eq!(d.total, "-1.25".parse::<Numeric>().unwrap());
    // Each bound at its boundary, in the app.
    assert!(refused(&priced("0", "-1.25")).is_empty());
    assert!(
        refused(&priced(
            "100.50",
            "99999999999999999999999999999999999999.99"
        ))
        .is_empty()
    );
    assert_eq!(refused(&priced("-0.01", "0")), [("price", "min")]);
    assert_eq!(refused(&priced("100.51", "0")), [("price", "max")]);
    assert_eq!(refused(&priced("1", "-1.26")), [("total", "min")]);
    assert_eq!(refused(&priced("1", "NaN")), [("total", "min")]);
    // With db_check, each as a CHECK Postgres reads as the column's type;
    // tests/tests/types.rs runs them.
    let check = |name: &str| {
        Priced13::__MORM_META
            .constraints
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.definition)
    };
    assert_eq!(
        check("__CHK_priced13_price_rules__"),
        Some("CHECK (\"price\" >= '0' AND \"price\" <= '100.5')")
    );
    assert_eq!(
        check("__CHK_priced13_total_rules__"),
        Some("CHECK (\"total\" >= '-1.25' AND \"total\" <> 'NaN')")
    );
}

// covers: R-0424, R-0772
#[test]
fn a_value_past_the_columns_scale_is_refused_on_write() {
    let mut row = priced("1.005", "1.005");
    // 1.005 into numeric(12,2) and numeric(40,2) would be rounded.
    assert_eq!(refused(&row), [("price", "scale"), ("total", "scale")]);
    row.price = "1.50".parse().unwrap();
    row.total = "1.500000".parse().unwrap();
    assert!(refused(&row).is_empty(), "trailing zeros change nothing");
    row.plain = Some("0.001".parse().unwrap());
    assert_eq!(refused(&row), [("plain", "scale")]);
    row.plain = None;
    // A negative scale: a multiple of 100.
    row.hundreds = "150".parse().unwrap();
    assert_eq!(refused(&row), [("hundreds", "scale")]);
    row.hundreds = "-1200".parse().unwrap();
    assert!(refused(&row).is_empty());
    // rules.rs's check through Hooks' path, as a validation error.
    let mut row = priced("1.005", "1");
    row.total = "1".parse().unwrap();
    assert!(matches!(
        crate::__private::check_rules(&row),
        Err(crate::Error::Validation(_))
    ));
    const { assert!(<Priced13 as Rules>::RULES) };
}

// covers: R-0050, R-0021
#[test]
fn uuid_v7_is_generated_in_the_app() {
    let a = Uuid::now_v7();
    let b = Uuid::now_v7();
    assert_eq!(a.get_version_num(), 7);
    assert!(b > a, "UUIDv7 sorts by time");
}
