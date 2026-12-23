//! Step 05's end-to-end check on Postgres: a model with every inferred type
//! decodes rows from a table created by hand, owned (`from_row`,
//! `from_row_named`, `from_row_as`) and borrowed (`EveryRef`), except the
//! types steps 13 and 56 own. The range CHECKs `#[model]` writes into the
//! metadata (checked word for word in morm's `model_types_tests.rs`) refuse
//! what the field can't hold, and a value that still arrives, because a CHECK
//! was removed outside morm, is `Error::OutOfRange` naming the column.

use std::num::{NonZeroI64, NonZeroU32};

use morm::{DecodeSlot, Decoders, Error, Model, Timestamp, Uuid};
use morm_tests::{connect, simple_rows};
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};
use tokio_postgres::Client;

/// Every type R-0186 and R-0190 infer a column for, but those steps 13 and
/// 56 own, and `u128` on `uuid` and `i32` on `bigint`. The timestamps are
/// the `time` crate's, morm's default; chrono's, behind its opt-in feature,
/// are in `tests/types.rs`.
#[morm::model(table = "every", no_default)]
#[derive(Clone, PartialEq)]
pub struct Every {
    #[col(pk)]
    pub id: i64,
    pub a_i16: i16,
    pub a_i32: i32,
    pub a_f32: f32,
    pub a_f64: f64,
    pub a_bool: bool,
    pub a_text: String,
    pub a_bytes: Vec<u8>,
    pub a_tstz: OffsetDateTime,
    pub a_stamp: Timestamp,
    pub a_ts: PrimitiveDateTime,
    pub a_date: Date,
    pub a_time: Time,
    pub a_uuid: Uuid,
    pub a_json: serde_json::Value,
    pub a_ints: Vec<i32>,
    pub a_texts: Vec<String>,
    pub a_u16s: Vec<Option<u16>>,
    pub a_i8: i8,
    pub a_u8: u8,
    pub a_u16: u16,
    pub a_u32: u32,
    pub a_u64: u64,
    pub a_i128: i128,
    pub a_u128: u128,
    pub a_nz: NonZeroU32,
    pub a_nz64: NonZeroI64,
    pub a_char: char,
    pub n_text: Option<String>,
    pub n_u64: Option<u64>,
    pub n_bytes: Option<Vec<u8>>,
    #[col(sql = "uuid")]
    pub key128: u128,
    #[col(sql = "bigint")]
    pub wide: i32,
}

/// The table as morm's DDL will write it from `Every`'s metadata, CHECKs
/// included.
const EVERY: &str = "CREATE TABLE every (
    id int8 PRIMARY KEY,
    a_i16 int2 NOT NULL,
    a_i32 int4 NOT NULL,
    a_f32 float4 NOT NULL,
    a_f64 float8 NOT NULL,
    a_bool bool NOT NULL,
    a_text text NOT NULL,
    a_bytes bytea NOT NULL,
    a_tstz timestamptz NOT NULL,
    a_stamp timestamptz NOT NULL,
    a_ts timestamp NOT NULL,
    a_date date NOT NULL,
    a_time time NOT NULL,
    a_uuid uuid NOT NULL,
    a_json jsonb NOT NULL,
    a_ints int4[] NOT NULL,
    a_texts text[] NOT NULL,
    a_u16s int4[] NOT NULL,
    a_i8 int2 NOT NULL,
    a_u8 int2 NOT NULL,
    a_u16 int4 NOT NULL,
    a_u32 int8 NOT NULL,
    a_u64 numeric(20,0) NOT NULL,
    a_i128 numeric(39,0) NOT NULL,
    a_u128 numeric(39,0) NOT NULL,
    a_nz int8 NOT NULL,
    a_nz64 int8 NOT NULL,
    a_char text NOT NULL,
    n_text text,
    n_u64 numeric(20,0),
    n_bytes bytea,
    key128 uuid NOT NULL,
    wide bigint NOT NULL,
    CONSTRAINT \"__CHK_every_a_i8_range__\" CHECK (\"a_i8\" >= -128 AND \"a_i8\" <= 127),
    CONSTRAINT \"__CHK_every_a_u8_range__\" CHECK (\"a_u8\" >= 0 AND \"a_u8\" <= 255),
    CONSTRAINT \"__CHK_every_a_u16_range__\" CHECK (\"a_u16\" >= 0 AND \"a_u16\" <= 65535),
    CONSTRAINT \"__CHK_every_a_u32_range__\" CHECK (\"a_u32\" >= 0 AND \"a_u32\" <= 4294967295),
    CONSTRAINT \"__CHK_every_a_u64_range__\"
        CHECK (\"a_u64\" >= 0 AND \"a_u64\" <= 18446744073709551615),
    CONSTRAINT \"__CHK_every_a_i128_range__\"
        CHECK (\"a_i128\" >= -170141183460469231731687303715884105728
            AND \"a_i128\" <= 170141183460469231731687303715884105727),
    CONSTRAINT \"__CHK_every_a_u128_range__\"
        CHECK (\"a_u128\" >= 0 AND \"a_u128\" <= 340282366920938463463374607431768211455),
    CONSTRAINT \"__CHK_every_a_nz_range__\"
        CHECK (\"a_nz\" >= 0 AND \"a_nz\" <= 4294967295 AND \"a_nz\" <> 0),
    CONSTRAINT \"__CHK_every_a_nz64_range__\" CHECK (\"a_nz64\" <> 0),
    CONSTRAINT \"__CHK_every_a_char_range__\" CHECK (char_length(\"a_char\") = 1),
    CONSTRAINT \"__CHK_every_n_u64_range__\"
        CHECK (\"n_u64\" >= 0 AND \"n_u64\" <= 18446744073709551615),
    CONSTRAINT \"__CHK_every_wide_range__\"
        CHECK (\"wide\" >= -2147483648 AND \"wide\" <= 2147483647),
    CONSTRAINT \"__CHK_every_a_u16s_range__\" CHECK (0 <= ALL (\"a_u16s\") AND 65535 >= ALL (\"a_u16s\")),
    CONSTRAINT \"__CHK_every_a_ints_shape__\"
        CHECK (array_ndims(\"a_ints\") = 1 AND array_position(\"a_ints\", NULL) IS NULL),
    CONSTRAINT \"__CHK_every_a_texts_shape__\"
        CHECK (array_ndims(\"a_texts\") = 1 AND array_position(\"a_texts\", NULL) IS NULL),
    CONSTRAINT \"__CHK_every_a_u16s_shape__\" CHECK (array_ndims(\"a_u16s\") = 1)
)";

/// Each row's values, as SQL literals in `Every`'s column order.
const HIGH: &str = "1, 32767, 2147483647, 1.5, -2.25, true, 'héllo', '\\x00ff',
    '2026-05-01 12:00:00.25+00', '2026-05-01 12:00:00.25+00', '2026-05-01 12:00:00.25',
    '2026-05-01', '12:34:56.789', '01234567-89ab-cdef-0123-456789abcdef', '{\"a\": [1, 2]}',
    '{1,-2,3}', '{\"x\",\"y z\"}', '{1,NULL,65535}', 127, 255, 65535, 4294967295,
    18446744073709551615, 170141183460469231731687303715884105727,
    340282366920938463463374607431768211455, 4294967295, -9223372036854775808, 'é', 'n', 5,
    '\\x01', 'ffffffff-ffff-ffff-ffff-ffffffffffff', 2147483647";
const LOW: &str = "2, -32768, -2147483648, 0, 0, false, '', '\\x',
    '1970-01-01 00:00:00+00', '1970-01-01 00:00:00+00', '2000-01-01 00:00:00', '1999-12-31',
    '00:00:00', '00000000-0000-0000-0000-000000000000', 'null', '{}', '{}', '{}', -128, 0, 0, 0,
    0, -170141183460469231731687303715884105728, 0, 1, 1, ' ', NULL, NULL, NULL,
    '00000000-0000-0000-0000-000000000001', -2147483648";

fn high() -> Every {
    let at = OffsetDateTime::from_unix_timestamp_nanos(1_777_636_800_250_000_000).unwrap();
    Every {
        id: 1,
        a_i16: i16::MAX,
        a_i32: i32::MAX,
        a_f32: 1.5,
        a_f64: -2.25,
        a_bool: true,
        a_text: "héllo".into(),
        a_bytes: vec![0, 255],
        a_tstz: at,
        a_stamp: Timestamp::from_unix_micros(1_777_636_800_250_000),
        a_ts: PrimitiveDateTime::new(at.date(), at.time()),
        a_date: Date::from_calendar_date(2026, Month::May, 1).unwrap(),
        a_time: Time::from_hms_milli(12, 34, 56, 789).unwrap(),
        a_uuid: Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef),
        a_json: serde_json::json!({"a": [1, 2]}),
        a_ints: vec![1, -2, 3],
        a_texts: vec!["x".into(), "y z".into()],
        a_u16s: vec![Some(1), None, Some(u16::MAX)],
        a_i8: i8::MAX,
        a_u8: u8::MAX,
        a_u16: u16::MAX,
        a_u32: u32::MAX,
        a_u64: u64::MAX,
        a_i128: i128::MAX,
        a_u128: u128::MAX,
        a_nz: NonZeroU32::MAX,
        a_nz64: NonZeroI64::MIN,
        a_char: 'é',
        n_text: Some("n".into()),
        n_u64: Some(5),
        n_bytes: Some(vec![1]),
        key128: u128::MAX,
        wide: i32::MAX,
    }
}

fn low() -> Every {
    Every {
        id: 2,
        a_i16: i16::MIN,
        a_i32: i32::MIN,
        a_f32: 0.0,
        a_f64: 0.0,
        a_bool: false,
        a_text: String::new(),
        a_bytes: Vec::new(),
        a_tstz: OffsetDateTime::UNIX_EPOCH,
        a_stamp: Timestamp::default(),
        a_ts: PrimitiveDateTime::new(
            Date::from_calendar_date(2000, Month::January, 1).unwrap(),
            Time::MIDNIGHT,
        ),
        a_date: Date::from_calendar_date(1999, Month::December, 31).unwrap(),
        a_time: Time::MIDNIGHT,
        a_uuid: Uuid::nil(),
        a_json: serde_json::Value::Null,
        a_ints: Vec::new(),
        a_texts: Vec::new(),
        a_u16s: Vec::new(),
        a_i8: i8::MIN,
        a_u8: 0,
        a_u16: 0,
        a_u32: 0,
        a_u64: 0,
        a_i128: i128::MIN,
        a_u128: 0,
        a_nz: NonZeroU32::MIN,
        a_nz64: NonZeroI64::new(1).unwrap(),
        a_char: ' ',
        n_text: None,
        n_u64: None,
        n_bytes: None,
        key128: 1,
        wide: i32::MIN,
    }
}

/// A schema of its own, so runs on one server don't meet.
async fn schema(client: &Client, name: &str) {
    for sql in [
        format!("DROP SCHEMA IF EXISTS {name} CASCADE"),
        format!("CREATE SCHEMA {name}"),
        format!("SET search_path TO {name}"),
    ] {
        simple_rows(client, &sql).await;
    }
}

/// `Every`'s columns, quoted, in field order.
fn names() -> Vec<String> {
    Every::SELECT.split(", ").map(str::to_owned).collect()
}

// covers: R-0186, R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196, R-0197
// covers: R-0198, R-0199, R-0203, R-0215, R-0925, R-0923, R-1298
#[tokio::test]
async fn every_inferred_type_decodes_owned_and_borrowed() {
    let client = connect().await;
    schema(&client, "morm_step05_every").await;
    simple_rows(&client, EVERY).await;
    for row in [HIGH, LOW] {
        simple_rows(&client, &format!("INSERT INTO every VALUES ({row})")).await;
    }
    let want = [high(), low()];

    // Owned, by position, from SELECT's own column list.
    let sql = format!("SELECT {} FROM every ORDER BY id", Every::SELECT);
    let rows = client.query(&sql, &[]).await.unwrap();
    let got: Vec<Every> = rows.iter().map(|r| Every::from_row(r).unwrap()).collect();
    assert!(got == want, "{got:?}");

    // Borrowed: the same values, with text and bytes pointing into the row,
    // so it serializes as the owned model does.
    for (row, want) in rows.iter().zip(&want) {
        let r = EveryRef::from_row(row).unwrap();
        assert_eq!(r.a_text, want.a_text);
        assert_eq!(r.a_bytes, want.a_bytes);
        assert_eq!(r.n_text, want.n_text.as_deref());
        assert_eq!(r.n_bytes, want.n_bytes.as_deref());
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            serde_json::to_string(want).unwrap()
        );
    }

    // By name, with the columns in the other order, as a raw query's are.
    let reversed: Vec<String> = names().into_iter().rev().collect();
    let sql = format!("SELECT {} FROM every ORDER BY id", reversed.join(", "));
    let rows = client.query(&sql, &[]).await.unwrap();
    for (row, want) in rows.iter().zip(&want) {
        assert!(Every::from_row_named(row).unwrap() == *want);
        let r = EveryRef::from_row_named(row).unwrap();
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            serde_json::to_string(want).unwrap()
        );
    }

    // Through the decoders a statement chose, once, from its columns' real
    // types, each field from the position its slot names: here every type is
    // the one the binary was built against (R-0925).
    let n = rows[0].columns().len();
    let slots: Vec<DecodeSlot> = (0..n)
        .map(|field| {
            let column = n - 1 - field;
            DecodeSlot {
                column,
                ty: rows[0].columns()[column].type_().clone(),
            }
        })
        .collect();
    let decoders = Decoders::<Every>::from_slots(slots.into_boxed_slice());
    for (row, want) in rows.iter().zip(&want) {
        assert!(Every::from_row_as(row, &decoders).unwrap() == *want);
        let r = EveryRef::from_row_as(row, &decoders).unwrap();
        assert_eq!(r.a_text, want.a_text);
    }
}

// covers: R-0190, R-0191, R-0192, R-0193, R-0194, R-0195, R-0196, R-0197, R-0198
// covers: R-0199, R-0202
#[tokio::test]
async fn the_range_checks_refuse_what_the_field_cant_hold() {
    let client = connect().await;
    schema(&client, "morm_step05_checks").await;
    simple_rows(&client, EVERY).await;
    // Each column one past its field's range, the rest as in LOW.
    let low: Vec<&str> = LOW.split(',').map(str::trim).collect();
    let mut column_names: Vec<String> = names();
    for n in &mut column_names {
        *n = n.trim_matches('"').to_owned();
    }
    let at = |name: &str| column_names.iter().position(|n| n == name).unwrap();
    // LOW splits on commas; none of its values hold one.
    assert_eq!(low.len(), column_names.len());
    for (column, past) in [
        ("a_i8", "128"),
        ("a_i8", "-129"),
        ("a_u8", "256"),
        ("a_u8", "-1"),
        ("a_u16", "65536"),
        ("a_u32", "4294967296"),
        ("a_u64", "18446744073709551616"),
        ("a_u64", "-1"),
        ("a_i128", "170141183460469231731687303715884105728"),
        ("a_i128", "-170141183460469231731687303715884105729"),
        ("a_u128", "340282366920938463463374607431768211456"),
        ("a_nz", "0"),
        ("a_nz64", "0"),
        ("a_char", "'ab'"),
        ("a_char", "''"),
        ("wide", "2147483648"),
    ] {
        let mut values = low.clone();
        values[at(column)] = past;
        let sql = format!("INSERT INTO every VALUES ({})", values.join(", "));
        let err = client.batch_execute(&sql).await.unwrap_err();
        let db = err.as_db_error().unwrap_or_else(|| panic!("{sql}: {err}"));
        assert_eq!(db.code().code(), "23514", "{column} = {past}: {db}");
        assert_eq!(
            db.constraint(),
            Some(format!("__CHK_every_{column}_range__").as_str()),
            "{column} = {past}"
        );
    }
    // The edges themselves go in.
    simple_rows(&client, &format!("INSERT INTO every VALUES ({HIGH})")).await;
    simple_rows(&client, &format!("INSERT INTO every VALUES ({LOW})")).await;
}

/// The model of a table whose CHECKs were removed outside morm.
#[morm::model(table = "loose", no_default)]
pub struct Loose {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "bigint")]
    pub wide: i32,
    pub small: u8,
    pub big: u64,
    pub letter: char,
    pub never: NonZeroU32,
    pub list: Vec<u16>,
}

// covers: R-0202, R-0925
#[tokio::test]
async fn a_value_past_the_field_is_out_of_range_naming_the_column() {
    let client = connect().await;
    schema(&client, "morm_step05_loose").await;
    simple_rows(
        &client,
        "CREATE TABLE loose (id int8 PRIMARY KEY, wide bigint NOT NULL, small int2 NOT NULL,
            big numeric(20,0) NOT NULL, letter text NOT NULL, never int8 NOT NULL,
            list int4[] NOT NULL)",
    )
    .await;
    let fine = ["1", "5", "6", "7", "'x'", "8", "'{9}'"];
    let mut rows = vec![fine];
    for (i, past) in [
        (1, "2147483648"),
        (2, "-1"),
        (3, "18446744073709551616"),
        (4, "'xy'"),
        (5, "0"),
        (6, "'{1,70000}'"),
    ] {
        let mut row = fine;
        row[0] = ["2", "3", "4", "5", "6", "7"][i - 1];
        row[i] = past;
        rows.push(row);
    }
    // numeric(20,0) holds one past u64::MAX; a fraction needs a wider scale,
    // in a numeric of its own.
    for row in &rows {
        simple_rows(
            &client,
            &format!("INSERT INTO loose VALUES ({})", row.join(", ")),
        )
        .await;
    }
    let sql = format!("SELECT {} FROM loose ORDER BY id", Loose::SELECT);
    let got = client.query(&sql, &[]).await.unwrap();
    let first = Loose::from_row(&got[0]).unwrap();
    assert_eq!(
        (
            first.wide,
            first.small,
            first.big,
            first.letter,
            first.never.get()
        ),
        (5, 6, 7, 'x', 8)
    );
    assert_eq!(first.list, [9]);
    for (row, column) in got[1..]
        .iter()
        .zip(["wide", "small", "big", "letter", "never", "list"])
    {
        match Loose::from_row(row) {
            Err(Error::OutOfRange { field }) => assert_eq!(field, Some(column)),
            other => panic!("{column}: {:?}", other.map(|_| ())),
        }
        // Never a wrapped value, read any way.
        assert!(matches!(
            Loose::from_row_named(row),
            Err(Error::OutOfRange { field: Some(f) }) if f == column
        ));
        assert!(matches!(
            LooseRef::from_row(row),
            Err(Error::OutOfRange { field: Some(f) }) if f == column
        ));
    }
    // A fraction or NaN in a numeric isn't an integer either.
    for value in ["1.5", "'NaN'"] {
        let row = client
            .query_one(
                &format!(
                    "SELECT 1::int8, 1::int8, 1::int2, ({value})::numeric, 'x', 1::int8, \
                     '{{}}'::int4[]"
                ),
                &[],
            )
            .await
            .unwrap();
        assert!(matches!(
            Loose::from_row(&row),
            Err(Error::OutOfRange { field: Some("big") })
        ));
    }
    // A column of another type is the driver's error, not a range error.
    let row = client
        .query_one(
            "SELECT 1::int8, 1::int4, 1::int2, 1::numeric, 'x', 1::int8, '{}'::int4[]",
            &[],
        )
        .await
        .unwrap();
    assert!(matches!(Loose::from_row(&row), Err(Error::Postgres(_))));
}

/// Fix round 1's columns: integer lists with an element CHECK each (the
/// owner's answer to question 2), `Vec<u8>` on an integer array among them,
/// whole numbers on `numeric` with no precision (S5-1), and `char` on a
/// one-character `bpchar`, which needs no CHECK (S5-3).
#[morm::model(table = "lists", no_default)]
#[derive(Clone, PartialEq)]
pub struct Lists {
    #[col(pk)]
    pub id: i64,
    pub u16s: Vec<u16>,
    #[col(sql = "numeric")]
    pub num: u32,
    #[col(sql = "numeric[]")]
    pub nums: Vec<u32>,
    pub nz: Vec<Option<NonZeroI64>>,
    #[col(sql = "int2[]")]
    pub small: Vec<u8>,
    #[col(sql = "char")]
    pub one: char,
    #[col(sql = "char[]")]
    pub ones: Vec<char>,
}

/// The table as morm's DDL will write it from `Lists`'s metadata, the CHECK
/// texts as `model_types_tests.rs` pins them.
const LISTS: &str = "CREATE TABLE lists (
    id int8 PRIMARY KEY,
    u16s int4[] NOT NULL,
    num numeric NOT NULL,
    nums numeric[] NOT NULL,
    nz int8[] NOT NULL,
    small int2[] NOT NULL,
    one char NOT NULL,
    ones char[] NOT NULL,
    CONSTRAINT \"__CHK_lists_u16s_range__\" CHECK (0 <= ALL (\"u16s\") AND 65535 >= ALL (\"u16s\")),
    CONSTRAINT \"__CHK_lists_num_range__\"
        CHECK (\"num\" >= 0 AND \"num\" <= 4294967295 AND \"num\" = trunc(\"num\")),
    CONSTRAINT \"__CHK_lists_nums_range__\"
        CHECK (0 <= ALL (\"nums\") AND 4294967295 >= ALL (\"nums\")
            AND \"nums\" = \"nums\"::numeric(1000,0)[]),
    CONSTRAINT \"__CHK_lists_nz_range__\" CHECK (0 <> ALL (\"nz\")),
    CONSTRAINT \"__CHK_lists_small_range__\" CHECK (0 <= ALL (\"small\") AND 255 >= ALL (\"small\")),
    CONSTRAINT \"__CHK_lists_u16s_shape__\"
        CHECK (array_ndims(\"u16s\") = 1 AND array_position(\"u16s\", NULL) IS NULL),
    CONSTRAINT \"__CHK_lists_nums_shape__\"
        CHECK (array_ndims(\"nums\") = 1 AND array_position(\"nums\", NULL) IS NULL),
    CONSTRAINT \"__CHK_lists_nz_shape__\" CHECK (array_ndims(\"nz\") = 1),
    CONSTRAINT \"__CHK_lists_small_shape__\"
        CHECK (array_ndims(\"small\") = 1 AND array_position(\"small\", NULL) IS NULL),
    CONSTRAINT \"__CHK_lists_ones_shape__\"
        CHECK (array_ndims(\"ones\") = 1 AND array_position(\"ones\", NULL) IS NULL)
)";

// covers: R-0190, R-0193, R-0198, R-0199, R-0201, R-0202, R-0215
#[tokio::test]
async fn list_and_numeric_checks_and_one_character_bpchar_hold() {
    let client = connect().await;
    schema(&client, "morm_step05_lists").await;
    simple_rows(&client, LISTS).await;
    // Each column's edges go in: whole numbers however written, NULL
    // elements (which no element CHECK refuses), and '' into char(1), which
    // Postgres pads to ' '.
    let fine = [
        "1",
        "'{0,65535}'",
        "4294967295.000",
        "'{0,4294967295,3.00}'",
        "'{-9223372036854775808,NULL,9223372036854775807}'",
        "'{0,255}'",
        "''",
        "'{x,\" \"}'",
    ];
    simple_rows(
        &client,
        &format!("INSERT INTO lists VALUES ({})", fine.join(", ")),
    )
    .await;
    let want = Lists {
        id: 1,
        u16s: vec![0, u16::MAX],
        num: u32::MAX,
        nums: vec![0, u32::MAX, 3],
        nz: vec![NonZeroI64::new(i64::MIN), None, NonZeroI64::new(i64::MAX)],
        small: vec![0, 255],
        one: ' ',
        ones: vec!['x', ' '],
    };
    let sql = format!("SELECT {} FROM lists", Lists::SELECT);
    let row = client.query_one(&sql, &[]).await.unwrap();
    assert!(Lists::from_row(&row).unwrap() == want);
    assert!(Lists::from_row_named(&row).unwrap() == want);
    // Question 4's note: a Vec<u8> on an integer array is read owned in the
    // borrowed row too.
    let r = ListsRef::from_row(&row).unwrap();
    assert_eq!(r.small, want.small);
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        serde_json::to_string(&want).unwrap()
    );

    // One past each column's field, each refused by its CHECK.
    for (i, column, past) in [
        (1, "u16s", "'{1,65536}'"),
        (1, "u16s", "'{-1}'"),
        (2, "num", "1.5"),
        (2, "num", "4294967296"),
        (2, "num", "'NaN'"),
        (3, "nums", "'{1,2.5}'"),
        (3, "nums", "'{1e50}'"),
        (3, "nums", "'{-1}'"),
        (4, "nz", "'{1,0}'"),
        (5, "small", "'{256}'"),
        (5, "small", "'{-1,1}'"),
    ] {
        let mut row = fine;
        row[0] = "2";
        row[i] = past;
        let sql = format!("INSERT INTO lists VALUES ({})", row.join(", "));
        let err = client.batch_execute(&sql).await.unwrap_err();
        let db = err.as_db_error().unwrap_or_else(|| panic!("{sql}: {err}"));
        assert_eq!(db.code().code(), "23514", "{column} = {past}: {db}");
        assert_eq!(
            db.constraint(),
            Some(format!("__CHK_lists_{column}_range__").as_str()),
            "{column} = {past}"
        );
    }
    // char(1) holds one character, so it needs no CHECK: Postgres itself
    // refuses a longer one.
    let mut row = fine;
    row[0] = "3";
    row[6] = "'ab'";
    let err = client
        .batch_execute(&format!("INSERT INTO lists VALUES ({})", row.join(", ")))
        .await
        .unwrap_err();
    assert_eq!(err.as_db_error().unwrap().code().code(), "22001");
}

/// Lists of every kind (S5-13, S5-14): `char` on `text`, on `varchar` with
/// `Option` elements and on `char(1)`, integers with and without `Option`
/// elements, text, `Vec<u8>` on `int2[]`, and text on arrays spelled by
/// Postgres's `_` names (S5-16).
#[morm::model(table = "shapes", no_default)]
#[derive(Clone, PartialEq)]
pub struct Shapes {
    #[col(pk)]
    pub id: i64,
    pub letters: Vec<char>,
    #[col(sql = "varchar(5)[]")]
    pub maybe_letters: Vec<Option<char>>,
    #[col(sql = "char(1)[]")]
    pub ones: Vec<char>,
    pub u16s: Vec<u16>,
    pub maybe_u16s: Option<Vec<Option<u16>>>,
    pub tags: Vec<String>,
    #[col(sql = "text ARRAY")]
    pub more_tags: Option<Vec<String>>,
    #[col(sql = "int2[]")]
    pub small: Vec<u8>,
    #[col(sql = "_text")]
    pub named: Vec<String>,
    #[col(sql = "\"_text\"")]
    pub quoted_named: Option<Vec<String>>,
    #[col(sql = "pg_catalog._text")]
    pub catalog_named: Vec<Option<String>>,
}

/// The table as morm's DDL will write it from `Shapes`'s metadata, the
/// CHECK texts as `model_types_tests.rs` pins them for the same model.
const SHAPES: &str = "CREATE TABLE shapes (
    id int8 PRIMARY KEY,
    letters text[] NOT NULL,
    maybe_letters varchar(5)[] NOT NULL,
    ones char(1)[] NOT NULL,
    u16s int4[] NOT NULL,
    maybe_u16s int4[],
    tags text[] NOT NULL,
    more_tags text ARRAY,
    small int2[] NOT NULL,
    named _text NOT NULL,
    quoted_named \"_text\",
    catalog_named pg_catalog._text NOT NULL,
    CONSTRAINT \"__CHK_shapes_letters_range__\"
        CHECK (\"letters\"::text[] = \"letters\"::varchar(1)[]::text[] AND '' <> ALL (\"letters\")),
    CONSTRAINT \"__CHK_shapes_letters_shape__\"
        CHECK (array_ndims(\"letters\") = 1 AND array_position(\"letters\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_maybe_letters_range__\"
        CHECK (\"maybe_letters\"::text[] = \"maybe_letters\"::varchar(1)[]::text[]
            AND '' <> ALL (\"maybe_letters\")),
    CONSTRAINT \"__CHK_shapes_maybe_letters_shape__\" CHECK (array_ndims(\"maybe_letters\") = 1),
    CONSTRAINT \"__CHK_shapes_ones_shape__\"
        CHECK (array_ndims(\"ones\") = 1 AND array_position(\"ones\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_u16s_range__\" CHECK (0 <= ALL (\"u16s\") AND 65535 >= ALL (\"u16s\")),
    CONSTRAINT \"__CHK_shapes_u16s_shape__\"
        CHECK (array_ndims(\"u16s\") = 1 AND array_position(\"u16s\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_maybe_u16s_range__\"
        CHECK (0 <= ALL (\"maybe_u16s\") AND 65535 >= ALL (\"maybe_u16s\")),
    CONSTRAINT \"__CHK_shapes_maybe_u16s_shape__\" CHECK (array_ndims(\"maybe_u16s\") = 1),
    CONSTRAINT \"__CHK_shapes_tags_shape__\"
        CHECK (array_ndims(\"tags\") = 1 AND array_position(\"tags\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_more_tags_shape__\"
        CHECK (array_ndims(\"more_tags\") = 1 AND array_position(\"more_tags\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_small_range__\" CHECK (0 <= ALL (\"small\") AND 255 >= ALL (\"small\")),
    CONSTRAINT \"__CHK_shapes_small_shape__\"
        CHECK (array_ndims(\"small\") = 1 AND array_position(\"small\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_named_shape__\"
        CHECK (array_ndims(\"named\") = 1 AND array_position(\"named\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_quoted_named_shape__\"
        CHECK (array_ndims(\"quoted_named\") = 1
            AND array_position(\"quoted_named\", NULL) IS NULL),
    CONSTRAINT \"__CHK_shapes_catalog_named_shape__\" CHECK (array_ndims(\"catalog_named\") = 1)
)";

/// What a value does: goes in, or is refused by the column's CHECK of that
/// kind (`range` or `shape`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Takes {
    Yes,
    No(&'static str),
}

// covers: R-0190, R-0199
#[tokio::test]
async fn each_list_check_refuses_exactly_what_morm_refuses_to_read() {
    use Takes::{No, Yes};
    let client = connect().await;
    schema(&client, "morm_step05_shapes").await;
    simple_rows(&client, SHAPES).await;
    // The same columns with no CHECK, as another client might leave them.
    simple_rows(&client, "CREATE TABLE loose_shapes (LIKE shapes)").await;

    let fine = [
        "1",
        "'{x,é,\" \",😀}'",
        "'{x,NULL}'",
        "'{x,\" \"}'",
        "'{0,65535}'",
        "'{1,NULL}'",
        "'{a,\"\"}'",
        "NULL",
        "'{0,255}'",
        "'{a}'",
        "NULL",
        "'{a,NULL}'",
    ];
    let cases: &[(usize, &str, Takes)] = &[
        (0, "1", Yes),
        // A list of char on text: each element exactly one character.
        (1, "'{ab}'", No("range")),
        (1, "'{x,\"\"}'", No("range")),
        (1, "'{\"x \"}'", No("range")),
        (1, "'{\"e\u{301}\"}'", No("range")),
        (1, "'{x,NULL}'", No("shape")),
        (1, "'{{a,b},{c,d}}'", No("shape")),
        (1, "'{}'", Yes),
        (1, "'[0:1]={a,b}'", Yes),
        // On varchar, with Option elements: NULL is a value of the field.
        (2, "'{xy,NULL}'", No("range")),
        (2, "'{\"\"}'", No("range")),
        (2, "'{NULL,NULL}'", Yes),
        (2, "'{{a},{NULL}}'", No("shape")),
        // On char(1): Postgres holds one character, so only the shape.
        (3, "'{x,NULL}'", No("shape")),
        (3, "'{{a},{b}}'", No("shape")),
        // Integers.
        (4, "'{1,NULL}'", No("shape")),
        (4, "'{{1,2},{3,4}}'", No("shape")),
        (4, "'{{1,NULL},{3,4}}'", No("shape")),
        (4, "'{70000}'", No("range")),
        (4, "'{}'", Yes),
        (4, "'[0:1]={5,6}'", Yes),
        (5, "NULL", Yes),
        (5, "'{NULL}'", Yes),
        (5, "'{{1,2},{3,4}}'", No("shape")),
        // Text.
        (6, "'{a,NULL}'", No("shape")),
        (6, "'{{a,b},{c,d}}'", No("shape")),
        (6, "'{}'", Yes),
        (7, "'{a}'", Yes),
        (7, "'{{a}}'", No("shape")),
        // Vec<u8> on int2[].
        (8, "'{1,NULL}'", No("shape")),
        (8, "'{{1,2},{3,4}}'", No("shape")),
        (8, "'{256}'", No("range")),
        // Text on `_text`, `"_text"` and `pg_catalog._text` (S5-16).
        (9, "'{a,NULL}'", No("shape")),
        (9, "'{NULL}'", No("shape")),
        (9, "'{{a,b},{c,d}}'", No("shape")),
        (9, "'{}'", Yes),
        (10, "'{a,NULL}'", No("shape")),
        (10, "'{{a}}'", No("shape")),
        (10, "'{b,c}'", Yes),
        (11, "'{NULL,b}'", Yes),
        (11, "'{{a},{NULL}}'", No("shape")),
    ];
    let column = |i: usize| {
        [
            "id",
            "letters",
            "maybe_letters",
            "ones",
            "u16s",
            "maybe_u16s",
            "tags",
            "more_tags",
            "small",
            "named",
            "quoted_named",
            "catalog_named",
        ][i]
    };
    for (n, &(i, value, takes)) in cases.iter().enumerate() {
        let mut row = fine;
        let id = (n + 1).to_string();
        row[0] = &id;
        if i > 0 {
            row[i] = value;
        }
        let values = row.join(", ");
        let at = format!("{} = {value}", column(i));
        // The CHECKs.
        let got = client
            .batch_execute(&format!("INSERT INTO shapes VALUES ({values})"))
            .await;
        match (takes, got) {
            (Yes, Ok(())) => {}
            (No(what), Err(e)) => {
                let db = e.as_db_error().unwrap_or_else(|| panic!("{at}: {e}"));
                assert_eq!(db.code().code(), "23514", "{at}: {db}");
                assert_eq!(
                    db.constraint(),
                    Some(format!("__CHK_shapes_{}_{what}__", column(i)).as_str()),
                    "{at}"
                );
            }
            (takes, got) => panic!("{at}: expected {takes:?}, got {got:?}"),
        }
        // morm, reading the same value where nothing refused it.
        simple_rows(
            &client,
            &format!("INSERT INTO loose_shapes VALUES ({values})"),
        )
        .await;
        let sql = format!(
            "SELECT {} FROM loose_shapes WHERE id = {id}",
            Shapes::SELECT
        );
        let read = client.query_one(&sql, &[]).await.unwrap();
        let owned = Shapes::from_row(&read);
        assert_eq!(
            owned.is_ok(),
            takes == Yes,
            "{at}: {:?}",
            owned.as_ref().err()
        );
        assert_eq!(ShapesRef::from_row(&read).is_ok(), takes == Yes, "{at}");
        if takes == Yes {
            // What went in is what comes out.
            let sql = format!("SELECT {} FROM shapes WHERE id = {id}", Shapes::SELECT);
            let back = client.query_one(&sql, &[]).await.unwrap();
            assert!(Shapes::from_row(&back).unwrap() == owned.unwrap(), "{at}");
        }
    }
    let sql = format!("SELECT {} FROM shapes WHERE id = 1", Shapes::SELECT);
    let first = Shapes::from_row(&client.query_one(&sql, &[]).await.unwrap()).unwrap();
    assert_eq!(first.letters, ['x', 'é', ' ', '😀']);
    assert_eq!(first.maybe_letters, [Some('x'), None]);
    assert_eq!(first.maybe_u16s, Some(vec![Some(1), None]));
    assert_eq!(first.more_tags, None);
}

/// Every form a `Vec<u8>` compiles on (the owner's answer to step 05's
/// check 4, S5-20 and S5-21): `bytea` in each spelling `#[model]` reads, and
/// integer arrays the integer rules read. Any other `sql` is a compile error
/// (`ui/fail/model_bytes_only_on_bytea_or_an_integer_array.rs`). The CHECKs
/// these columns get are pinned in morm's `model_types_tests.rs` and run in
/// the test above; this one reads values back.
#[morm::model(table = "byte_forms", no_default)]
#[derive(Clone, PartialEq)]
pub struct ByteForms {
    #[col(pk)]
    pub id: i64,
    pub own: Vec<u8>,
    #[col(sql = "BYTEA")]
    pub upper: Vec<u8>,
    #[col(sql = "\"bytea\"")]
    pub quoted: Vec<u8>,
    #[col(sql = "pg_catalog.bytea")]
    pub catalog: Option<Vec<u8>>,
    #[col(sql = "int2[]")]
    pub int2s: Vec<u8>,
    #[col(sql = "smallint ARRAY")]
    pub smallints: Vec<u8>,
    #[col(sql = "int4[]")]
    pub int4s: Option<Vec<u8>>,
    #[col(sql = "int8[]")]
    pub int8s: Vec<u8>,
    #[col(sql = "numeric[]")]
    pub numerics: Vec<u8>,
    #[col(sql = "numeric(3)[]")]
    pub numeric3s: Vec<u8>,
}

// covers: R-0201
#[tokio::test]
async fn a_byte_list_reads_back_on_each_form_it_compiles_on() {
    let client = connect().await;
    schema(&client, "morm_step05_byte_forms").await;
    simple_rows(
        &client,
        "CREATE TABLE byte_forms (
            id int8 PRIMARY KEY,
            own bytea NOT NULL,
            upper BYTEA NOT NULL,
            quoted \"bytea\" NOT NULL,
            catalog pg_catalog.bytea,
            int2s int2[] NOT NULL,
            smallints smallint ARRAY NOT NULL,
            int4s int4[],
            int8s int8[] NOT NULL,
            numerics numeric[] NOT NULL,
            numeric3s numeric(3)[] NOT NULL
        )",
    )
    .await;
    let bytes = "'\\x0102'";
    let list = "'{1,2}'";
    let row = |id: i64, b: &str, l: &str| {
        format!(
            "INSERT INTO byte_forms VALUES ({id}, {b}, {b}, {b}, {b}, {l}, {l}, {l}, {l}, {l}, {l})"
        )
    };
    simple_rows(&client, &row(1, bytes, list)).await;
    simple_rows(&client, &row(2, "''", "'{}'")).await;
    simple_rows(&client, &row(3, "''", "'{}'")).await;
    simple_rows(
        &client,
        "UPDATE byte_forms SET catalog = NULL, int4s = NULL WHERE id = 3",
    )
    .await;
    let form = |id: i64, v: &[u8], maybe: Option<&[u8]>| ByteForms {
        id,
        own: v.to_vec(),
        upper: v.to_vec(),
        quoted: v.to_vec(),
        catalog: maybe.map(<[u8]>::to_vec),
        int2s: v.to_vec(),
        smallints: v.to_vec(),
        int4s: maybe.map(<[u8]>::to_vec),
        int8s: v.to_vec(),
        numerics: v.to_vec(),
        numeric3s: v.to_vec(),
    };
    let want = [
        form(1, &[1, 2], Some(&[1, 2])),
        form(2, &[], Some(&[])),
        form(3, &[], None),
    ];
    let sql = format!("SELECT {} FROM byte_forms ORDER BY id", ByteForms::SELECT);
    let rows = client.query(&sql, &[]).await.unwrap();
    assert_eq!(rows.len(), want.len());
    for (row, want) in rows.iter().zip(&want) {
        assert_eq!(&ByteForms::from_row(row).unwrap(), want);
        assert_eq!(&ByteForms::from_row_named(row).unwrap(), want);
        let r = ByteFormsRef::from_row(row).unwrap();
        assert_eq!(r.own, &want.own[..]);
        assert_eq!(r.quoted, &want.quoted[..]);
        assert_eq!(&r.int2s[..], &want.int2s[..]);
        assert_eq!(&r.numeric3s[..], &want.numeric3s[..]);
    }
}

/// A `Vec<u8>` on Postgres's own `_` names for the integer arrays, in each
/// spelling the integer check reads (bare, quoted, after `pg_catalog.`), is
/// taken exactly as on `int2[]` (step 13's open question 3, R-0201): the same
/// cast and carrier, the same CHECKs, and the same reads.
#[morm::model(table = "underscore_bytes", no_default)]
#[derive(Clone, PartialEq)]
pub struct UnderscoreBytes {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "_int2")]
    pub two: Vec<u8>,
    #[col(sql = "\"_int4\"")]
    pub four: Option<Vec<u8>>,
    #[col(sql = "pg_catalog._int8")]
    pub eight: Vec<u8>,
    #[col(sql = "int2[]")]
    pub bracket: Vec<u8>,
}

/// `UnderscoreBytes`'s table, with the CHECKs morm's DDL writes from its
/// metadata (pinned word for word in morm's `model_types_tests.rs`, where
/// each is `int2[]`'s), or with none, as another client might leave it.
fn underscore_bytes_ddl(table: &str, checks: bool) -> String {
    let mut parts = vec![
        "id int8 PRIMARY KEY".to_owned(),
        "two _int2 NOT NULL".to_owned(),
        "four \"_int4\"".to_owned(),
        "eight pg_catalog._int8 NOT NULL".to_owned(),
        "bracket int2[] NOT NULL".to_owned(),
    ];
    if checks {
        for c in ["two", "four", "eight", "bracket"] {
            parts.push(format!(
                "CONSTRAINT \"__CHK_{table}_{c}_range__\" \
                 CHECK (0 <= ALL (\"{c}\") AND 255 >= ALL (\"{c}\"))"
            ));
            parts.push(format!(
                "CONSTRAINT \"__CHK_{table}_{c}_shape__\" \
                 CHECK (array_ndims(\"{c}\") = 1 AND array_position(\"{c}\", NULL) IS NULL)"
            ));
        }
    }
    format!("CREATE TABLE {table} ({})", parts.join(", "))
}

// covers: R-0201
#[tokio::test]
async fn a_byte_list_on_an_underscore_integer_array_round_trips_as_on_int2_brackets() {
    use morm::convert::{Arg, Field};
    use tokio_postgres::types::{ToSql, Type};

    let client = connect().await;
    schema(&client, "morm_step13_underscore_bytes").await;
    // The carrier of the `[]` spelling of each, and a cast in the column's
    // own spelling, which Postgres reads as that array.
    let f = UnderscoreBytes::F;
    assert_eq!(
        [f.two.carrier(), f.four.carrier(), f.eight.carrier()],
        [f.bracket.carrier(), &Type::INT4_ARRAY, &Type::INT8_ARRAY]
    );
    assert_eq!(
        [f.two.cast(), f.four.cast(), f.eight.cast()],
        ["_int2", "\"_int4\"", "pg_catalog._int8"]
    );

    simple_rows(&client, &underscore_bytes_ddl("underscore_bytes", true)).await;
    simple_rows(
        &client,
        &underscore_bytes_ddl("loose_underscore_bytes", false),
    )
    .await;

    // Written through each field as its column's carrier and cast, at u8's
    // limits, empty and NULL, through query_typed and a prepared statement,
    // and read back owned, by name and borrowed.
    let insert = format!(
        "INSERT INTO underscore_bytes VALUES ($1, ($2::{}), ($3::{}), ($4::{}), ($5::{}))",
        f.two.cast(),
        f.four.cast(),
        f.eight.cast(),
        f.bracket.cast()
    );
    let values = [
        UnderscoreBytes {
            id: 1,
            two: vec![0, 255],
            four: Some(vec![255, 0, 1]),
            eight: vec![255],
            bracket: vec![0, 255],
        },
        UnderscoreBytes {
            id: 2,
            two: vec![],
            four: None,
            eight: vec![0],
            bracket: vec![],
        },
        UnderscoreBytes {
            id: 3,
            two: vec![255; 3],
            four: Some(vec![]),
            eight: vec![],
            bracket: vec![255; 3],
        },
    ];
    for (n, v) in values.iter().enumerate() {
        let two = Field::<Vec<u8>, Vec<u8>>::new(&v.two, f.two.carrier());
        let four = Field::<Option<Vec<u8>>, Option<Vec<u8>>>::new(&v.four, f.four.carrier());
        let eight = Field::<Vec<u8>, Vec<u8>>::new(&v.eight, f.eight.carrier());
        let bracket = Field::<Vec<u8>, Vec<u8>>::new(&v.bracket, f.bracket.carrier());
        let params: Vec<(&(dyn ToSql + Sync), Type)> = vec![
            (&v.id, Type::INT8),
            two.arg(),
            four.arg(),
            eight.arg(),
            bracket.arg(),
        ];
        if n % 2 == 0 {
            client.query_typed(&insert, &params).await.unwrap();
        } else {
            let types: Vec<Type> = params.iter().map(|p| p.1.clone()).collect();
            let stmt = client.prepare_typed(&insert, &types).await.unwrap();
            let values: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.0).collect();
            client.query(&stmt, &values).await.unwrap();
        }
    }
    let text = client
        .query_one(
            "SELECT two::text, four::text, eight::text FROM underscore_bytes WHERE id = 1",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        (text.get(0), text.get(1), text.get(2)),
        ("{0,255}", "{255,0,1}", "{255}")
    );
    let sql = format!(
        "SELECT {} FROM underscore_bytes ORDER BY id",
        UnderscoreBytes::SELECT
    );
    let rows = client.query(&sql, &[]).await.unwrap();
    assert_eq!(rows.len(), values.len());
    for (row, want) in rows.iter().zip(&values) {
        assert!(UnderscoreBytes::from_row(row).unwrap() == *want);
        assert!(UnderscoreBytes::from_row_named(row).unwrap() == *want);
        let r = UnderscoreBytesRef::from_row(row).unwrap();
        assert_eq!(&r.two[..], &want.two[..]);
        assert_eq!(&r.eight[..], &want.eight[..]);
    }

    // What the CHECKs refuse from another client, and what morm refuses to
    // read where nothing refused it: a NULL element (the field's elements
    // aren't `Option`), a second dimension, a value past u8, and each
    // column's element type at its own limits.
    let cases: &[(&str, &str, &str, Option<&str>)] = &[
        ("two", "'{1,NULL}'", "shape", None),
        ("two", "'{{1,2},{3,4}}'", "shape", None),
        ("two", "'{256}'", "range", Some("two")),
        ("two", "'{-1}'", "range", Some("two")),
        ("two", "'{-32768}'", "range", Some("two")),
        ("two", "'{32767}'", "range", Some("two")),
        ("four", "'{NULL}'", "shape", None),
        ("four", "'{0,256}'", "range", Some("four")),
        ("four", "'{-2147483648}'", "range", Some("four")),
        ("four", "'{2147483647}'", "range", Some("four")),
        ("eight", "'{255,NULL}'", "shape", None),
        ("eight", "'{-9223372036854775808}'", "range", Some("eight")),
        ("eight", "'{9223372036854775807}'", "range", Some("eight")),
    ];
    for (n, &(column, value, what, out_of_range)) in cases.iter().enumerate() {
        let id = 100 + n as i64;
        let mut row = [
            id.to_string(),
            "'{1}'".to_owned(),
            "'{1}'".to_owned(),
            "'{1}'".to_owned(),
            "'{1}'".to_owned(),
        ];
        let at = ["two", "four", "eight"]
            .iter()
            .position(|c| *c == column)
            .unwrap();
        row[at + 1] = value.to_owned();
        let row = row.join(", ");
        let at = format!("{column} = {value}");
        let err = client
            .batch_execute(&format!("INSERT INTO underscore_bytes VALUES ({row})"))
            .await
            .unwrap_err();
        let db = err.as_db_error().unwrap_or_else(|| panic!("{at}: {err}"));
        assert_eq!(db.code().code(), "23514", "{at}: {db}");
        assert_eq!(
            db.constraint(),
            Some(format!("__CHK_underscore_bytes_{column}_{what}__").as_str()),
            "{at}"
        );
        simple_rows(
            &client,
            &format!("INSERT INTO loose_underscore_bytes VALUES ({row})"),
        )
        .await;
        let sql = format!(
            "SELECT {} FROM loose_underscore_bytes WHERE id = {id}",
            UnderscoreBytes::SELECT
        );
        let read = client.query_one(&sql, &[]).await.unwrap();
        let owned = UnderscoreBytes::from_row(&read).map(|_| ());
        let named = UnderscoreBytes::from_row_named(&read).map(|_| ());
        let borrowed = UnderscoreBytesRef::from_row(&read).map(|_| ());
        for got in [owned, named, borrowed] {
            match out_of_range {
                Some(field) => assert!(
                    matches!(&got, Err(Error::OutOfRange { field: Some(f) }) if *f == field),
                    "{at}: {got:?}"
                ),
                // A NULL element or a second dimension: never read as a
                // list it isn't.
                None => assert!(got.is_err(), "{at}"),
            }
        }
    }
}
