//! Step 13's end-to-end check on Postgres: every type round-trips at its
//! limits, bound through its field as its column's carrier and cast (and
//! free, as its own), and a value that can't be held exactly is an error on
//! read and on write, never a rounded or wrapped one.
//!
//! - T-0278: the parameter matrix, with the session's `TimeZone` not UTC,
//!   straight on `tokio_postgres` through the conversion layer, through
//!   `query_typed` and a prepared statement.
//! - T-0223: each field reads every column type in its family, through the
//!   decoder for the column's real type, as `from_row_as` reads.
//! - T-0338: fields on an explicit `sql` of another type they carry read
//!   rows written by hand, owned and borrowed, by position and by name.
//! - T-0075: a value a field can't hold is `Error::OutOfRange` naming the
//!   column.
//! - R-1299: `Decimal` and `Numeric` bounds at their boundary, in the app and
//!   with `db_check` on Postgres; R-0424: a value past the scale.

use std::fmt::Debug;
use std::net::IpAddr;
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroU8, NonZeroU16, NonZeroU32,
    NonZeroU64, NonZeroU128,
};
use std::ops::Bound;

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use morm::__private::{Probe, col};
use morm::convert::{Arg, Field, FieldList, Free as FreeArg};
use morm::{Column, Decimal, Error, Fits, Model, Numeric, Range, SqlType, Timestamp, Uuid};
use morm_tests::{connect, simple_rows};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

type Params<'a> = Vec<(&'a (dyn ToSql + Sync), Type)>;

/// `citext`, made once: two sessions making it at once collide.
static CITEXT: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();

/// A session whose `TimeZone` isn't UTC, so a time that moves with it shows
/// (T-0278, T-0338), in a schema of its own.
async fn session(schema: &str) -> Client {
    let client = connect().await;
    CITEXT
        .get_or_init(|| async {
            simple_rows(
                &client,
                "CREATE EXTENSION IF NOT EXISTS citext SCHEMA public",
            )
            .await;
        })
        .await;
    simple_rows(
        &client,
        &format!(
            "SET TimeZone = 'Asia/Dhaka'; DROP SCHEMA IF EXISTS {schema} CASCADE; \
             CREATE SCHEMA {schema}; SET search_path = {schema}, public"
        ),
    )
    .await;
    client
}

/// Runs `text` through `query_typed`, or a prepared statement declared with
/// the same types.
async fn exec(
    client: &Client,
    text: &str,
    params: &[(&(dyn ToSql + Sync), Type)],
    prepared: bool,
) -> Result<Vec<Row>, tokio_postgres::Error> {
    if prepared {
        let types: Vec<Type> = params.iter().map(|p| p.1.clone()).collect();
        let stmt = client.prepare_typed(text, &types).await?;
        let values: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.0).collect();
        client.query(&stmt, &values).await
    } else {
        client.query_typed(text, params).await
    }
}

/// An error's SQLSTATE.
fn code(e: &tokio_postgres::Error) -> String {
    e.code()
        .map_or_else(|| format!("no code: {e}"), |c| c.code().to_owned())
}

/// What a free value of the same type is expected to get, beside the
/// field's answer (proof 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Free {
    /// The same stored value and the same comparison.
    Same,
    /// A pinned pair whose answer differs: `text` against `citext` or
    /// `char(n)`, an instant against `timestamp`, a naive time against
    /// `timestamptz`, `jsonb` written into `json`.
    Differs,
    /// A wrong shape: the insert's and the comparison's SQLSTATEs.
    Errors(&'static str, &'static str),
    /// A wrong shape on insert only: `text` into `json`, which compares as
    /// text.
    InsertErrors(&'static str),
    /// A wrong shape on the comparison only: a list Postgres converts on
    /// insert, with no `=` against the column's array type.
    CompareErrors(&'static str),
    /// Not compared free: the pair isn't one proof 9 pins.
    Skip,
}

/// How the column compares: `=`, or for `json`, which has no `=`, as the
/// text it keeps.
fn compare(json: bool, column: &str, param: &str) -> String {
    if json {
        format!("{column}::text = ({param})::text")
    } else {
        format!("{column} = {param}")
    }
}

/// One cell of T-0278: `write` bound through `column` (an explicit `sql`'s
/// column type, or the field type's own) and inserted, read back as text,
/// and compared with `probe` with `=` and `= ANY`, through `query_typed` and
/// a prepared statement; then the same free, with the value's own cast.
#[allow(clippy::too_many_arguments)]
async fn cell<M, T: 'static, C, V>(
    client: &Client,
    column: Column<M, T, C>,
    sql: &str,
    write: &V,
    probe: &V,
    free: Free,
) where
    V: Fits<T> + SqlType + Fits<V> + Sync + Clone,
{
    let name = column.name();
    let json = matches!(sql, "json" | "json[]");
    simple_rows(
        client,
        &format!("DROP TABLE IF EXISTS m; CREATE TABLE m (c {sql})"),
    )
    .await;
    let mut answers = Vec::new();
    for prepared in [false, true] {
        let at = |what: &str| format!("{name} on {sql}, {what}, prepared {prepared}");
        // Through the field.
        simple_rows(client, "TRUNCATE m").await;
        let insert = format!("INSERT INTO m VALUES (($1::{}))", column.cast());
        let w = Field::<T, V>::new(write, column.carrier());
        let params: Params = vec![w.arg()];
        exec(client, &insert, &params, prepared)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", at("insert")));
        let stored: String = exec(client, "SELECT c::text FROM m", &[], prepared)
            .await
            .unwrap()[0]
            .get(0);
        let eq = format!(
            "SELECT count(*) FROM m WHERE {}",
            compare(json, "c", &format!("($1::{})", column.cast()))
        );
        let p = Field::<T, V>::new(probe, column.carrier());
        let params: Params = vec![p.arg()];
        let n: i64 = exec(client, &eq, &params, prepared)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", at("=")))[0]
            .get(0);
        assert_eq!(n, 1, "{}", at("="));
        if !column.cast_list().is_empty() && !json {
            let any = format!(
                "SELECT count(*) FROM m WHERE c = ANY(($1::{}))",
                column.cast_list()
            );
            let list = [probe.clone()];
            let l = FieldList::<T, [V]>::new(&list[..], column.list_carrier());
            let params: Params = vec![l.arg()];
            let n: i64 = exec(client, &any, &params, prepared)
                .await
                .unwrap_or_else(|e| panic!("{}: {e}", at("= ANY")))[0]
                .get(0);
            assert_eq!(n, 1, "{}", at("= ANY"));
        }
        answers.push(stored.clone());
        // Free, with its own cast.
        if free == Free::Skip {
            continue;
        }
        let own = V::CAST;
        simple_rows(client, "TRUNCATE m").await;
        let fw = FreeArg(write);
        let params: Params = vec![fw.arg()];
        let inserted = exec(
            client,
            &format!("INSERT INTO m VALUES (($1::{own}))"),
            &params,
            prepared,
        )
        .await;
        let free_stored: Option<String> = match &inserted {
            Ok(_) => Some(
                exec(client, "SELECT c::text FROM m", &[], prepared)
                    .await
                    .unwrap()[0]
                    .get(0),
            ),
            Err(_) => None,
        };
        // Compared with the row the field wrote.
        simple_rows(client, "TRUNCATE m").await;
        let params: Params = vec![w.arg()];
        exec(client, &insert, &params, prepared).await.unwrap();
        let fp = FreeArg(probe);
        let params: Params = vec![fp.arg()];
        let free_eq = format!(
            "SELECT count(*) FROM m WHERE {}",
            compare(json, "c", &format!("($1::{own})"))
        );
        let compared = exec(client, &free_eq, &params, prepared).await;
        match free {
            Free::Same => {
                assert_eq!(
                    free_stored.as_deref(),
                    Some(&*stored),
                    "{}",
                    at("free stored")
                );
                let n: i64 = compared.unwrap_or_else(|e| panic!("{}: {e}", at("free =")))[0].get(0);
                assert_eq!(n, 1, "{}", at("free ="));
            }
            Free::Differs => {
                let n: Option<i64> = compared.ok().map(|r| r[0].get(0));
                assert!(
                    free_stored.as_deref() != Some(&*stored) || n != Some(1),
                    "{}: the free value got the field's answer",
                    at("free")
                );
            }
            Free::Errors(insert_code, compare_code) => {
                assert_eq!(
                    inserted.as_ref().map_err(code).err().as_deref(),
                    Some(insert_code),
                    "{}",
                    at("free insert")
                );
                assert_eq!(
                    compared.as_ref().map_err(code).err().as_deref(),
                    Some(compare_code),
                    "{}",
                    at("free =")
                );
            }
            Free::InsertErrors(insert_code) => {
                assert_eq!(
                    inserted.as_ref().map_err(code).err().as_deref(),
                    Some(insert_code),
                    "{}",
                    at("free insert")
                );
            }
            Free::CompareErrors(compare_code) => {
                assert_eq!(
                    compared.as_ref().map_err(code).err().as_deref(),
                    Some(compare_code),
                    "{}",
                    at("free =")
                );
            }
            Free::Skip => unreachable!(),
        }
    }
    assert_eq!(answers[0], answers[1], "{name}: the two paths agree");
}

/// Every type `#[model]` maps on its default column, and each column an
/// explicit `sql` gives it.
#[morm::model(table = "matrix", no_default)]
pub struct Matrix {
    pub a_i8: i8,
    pub a_i16: i16,
    pub a_i32: i32,
    pub a_i64: i64,
    pub a_i128: i128,
    pub a_u8: u8,
    pub a_u16: u16,
    pub a_u32: u32,
    pub a_u64: u64,
    pub a_u128: u128,
    pub nz_i8: NonZeroI8,
    pub nz_i16: NonZeroI16,
    pub nz_i32: NonZeroI32,
    pub nz_i64: NonZeroI64,
    pub nz_i128: NonZeroI128,
    pub nz_u8: NonZeroU8,
    pub nz_u16: NonZeroU16,
    pub nz_u32: NonZeroU32,
    pub nz_u64: NonZeroU64,
    pub nz_u128: NonZeroU128,
    #[col(sql = "integer")]
    pub w_i16_int4: i16,
    #[col(sql = "bigint")]
    pub w_i16_int8: i16,
    #[col(sql = "bigint")]
    pub w_i32_int8: i32,
    #[col(sql = "bigint")]
    pub w_u8_int8: u8,
    #[col(sql = "numeric")]
    pub n_i8: i8,
    #[col(sql = "numeric")]
    pub n_i16: i16,
    #[col(sql = "numeric")]
    pub n_i32: i32,
    #[col(sql = "numeric")]
    pub n_i64: i64,
    #[col(sql = "numeric")]
    pub n_u8: u8,
    #[col(sql = "numeric")]
    pub n_u16: u16,
    #[col(sql = "numeric")]
    pub n_u32: u32,
    #[col(sql = "numeric(25,0)")]
    pub n_u64: u64,
    #[col(sql = "numeric")]
    pub n_i128: i128,
    #[col(sql = "numeric")]
    pub n_nz: NonZeroU32,
    #[col(sql = "uuid")]
    pub u_u128: u128,
    #[col(sql = "integer")]
    pub nz_on_base: NonZeroI16,
    pub f_f32: f32,
    pub f_f64: f64,
    #[col(sql = "double precision")]
    pub f_f32_f8: f32,
    pub b: bool,
    pub s_text: String,
    #[col(sql = "citext")]
    pub s_citext: String,
    #[col(sql = "varchar(5)")]
    pub s_varchar: String,
    #[col(sql = "char(5)")]
    pub s_char: String,
    #[col(sql = "json")]
    pub s_json: String,
    #[col(sql = "jsonb")]
    pub s_jsonb: String,
    #[col(sql = "bit(8)")]
    pub s_bit: String,
    pub c_text: char,
    #[col(sql = "varchar")]
    pub c_varchar: char,
    #[col(sql = "char(1)")]
    pub c_char: char,
    pub bytes: Vec<u8>,
    #[col(sql = "int2[]")]
    pub bytes_int2: Vec<u8>,
    #[col(sql = "numeric(28,2)")]
    pub dec: Decimal,
    #[col(sql = "numeric")]
    pub num: Numeric,
    pub uuid: Uuid,
    pub t_tstz: DateTime<Utc>,
    #[col(sql = "timestamp")]
    pub t_tstz_ts: DateTime<Utc>,
    pub t_stamp: Timestamp,
    #[col(sql = "timestamp")]
    pub t_stamp_ts: Timestamp,
    pub t_ts: NaiveDateTime,
    #[col(sql = "timestamptz")]
    pub t_ts_tstz: NaiveDateTime,
    pub t_date: NaiveDate,
    pub t_time: NaiveTime,
    pub j: serde_json::Value,
    #[col(sql = "json")]
    pub j_json: serde_json::Value,
    pub ip: IpAddr,
    #[col(sql = "cidr")]
    pub ip_cidr: IpAddr,
    pub r_i32: Range<i32>,
    pub r_i64: Range<i64>,
    pub r_dec: Range<Decimal>,
    pub r_num: Range<Numeric>,
    pub r_ts: Range<NaiveDateTime>,
    pub r_tstz: Range<DateTime<Utc>>,
    pub r_stamp: Range<Timestamp>,
    pub r_date: Range<NaiveDate>,
    pub l_i32: Vec<i32>,
    #[col(sql = "integer[]")]
    pub l_i16_int4: Vec<i16>,
    #[col(sql = "citext[]")]
    pub l_citext: Vec<String>,
    #[col(sql = "char(5)[]")]
    pub l_char: Vec<String>,
    #[col(sql = "varchar(5)[]")]
    pub l_varchar: Vec<String>,
    pub l_text: Vec<String>,
    pub l_tstz: Vec<DateTime<Utc>>,
}

fn at() -> DateTime<Utc> {
    DateTime::from_timestamp_micros(1_777_636_800_250_000).unwrap()
}

fn nz<T: TryFrom<i128>>(v: i128) -> T
where
    T::Error: Debug,
{
    T::try_from(v).unwrap()
}

macro_rules! cells {
    ($client:ident; $($field:ident: $sql:literal, $write:expr, $probe:expr, $free:expr;)*) => {$(
        cell($client, Matrix::F.$field, $sql, &$write, &$probe, $free).await;
    )*};
}

// covers: T-0278, R-1207, R-1209, R-1213, R-1214, R-1212, R-0049, R-0050, R-0052
#[tokio::test]
async fn the_parameter_matrix_binds_every_type_through_its_field() {
    let client = &session("morm_step13_matrix").await;
    let r = |l: i32, u: i32| Range::Bounds {
        lower: Bound::Included(l),
        upper: Bound::Excluded(u),
    };
    let d = |s: &str| s.parse::<Decimal>().unwrap();
    let n = |s: &str| s.parse::<Numeric>().unwrap();
    cells!(client;
        // Each integer type at its limits, on its own column.
        a_i8: "int2", i8::MIN, i8::MIN, Free::Same;
        a_i16: "int2", i16::MAX, i16::MAX, Free::Same;
        a_i32: "int4", i32::MIN, i32::MIN, Free::Same;
        a_i64: "int8", i64::MAX, i64::MAX, Free::Same;
        a_i128: "numeric(39,0)", i128::MIN, i128::MIN, Free::Same;
        a_u8: "int2", u8::MAX, u8::MAX, Free::Same;
        a_u16: "int4", u16::MAX, u16::MAX, Free::Same;
        a_u32: "int8", u32::MAX, u32::MAX, Free::Same;
        a_u64: "numeric(20,0)", u64::MAX, u64::MAX, Free::Same;
        a_u128: "numeric(39,0)", u128::MAX, u128::MAX, Free::Same;
        nz_i8: "int2", NonZeroI8::MIN, NonZeroI8::MIN, Free::Same;
        nz_i16: "int2", NonZeroI16::MAX, NonZeroI16::MAX, Free::Same;
        nz_i32: "int4", NonZeroI32::MIN, NonZeroI32::MIN, Free::Same;
        nz_i64: "int8", NonZeroI64::MAX, NonZeroI64::MAX, Free::Same;
        nz_i128: "numeric(39,0)", NonZeroI128::MIN, NonZeroI128::MIN, Free::Same;
        nz_u8: "int2", NonZeroU8::MAX, NonZeroU8::MAX, Free::Same;
        nz_u16: "int4", NonZeroU16::MAX, NonZeroU16::MAX, Free::Same;
        nz_u32: "int8", NonZeroU32::MAX, NonZeroU32::MAX, Free::Same;
        nz_u64: "numeric(20,0)", NonZeroU64::MAX, NonZeroU64::MAX, Free::Same;
        nz_u128: "numeric(39,0)", NonZeroU128::MAX, NonZeroU128::MAX, Free::Same;
        // Wider integers, and every integer type on numeric, u32 among them.
        w_i16_int4: "integer", i16::MIN, i16::MIN, Free::Same;
        w_i16_int8: "bigint", i16::MAX, i16::MAX, Free::Same;
        w_i32_int8: "bigint", i32::MIN, i32::MIN, Free::Same;
        w_u8_int8: "bigint", u8::MAX, u8::MAX, Free::Same;
        n_i8: "numeric", i8::MIN, i8::MIN, Free::Same;
        n_i16: "numeric", i16::MIN, i16::MIN, Free::Same;
        n_i32: "numeric", i32::MAX, i32::MAX, Free::Same;
        n_i64: "numeric", i64::MIN, i64::MIN, Free::Same;
        n_u8: "numeric", u8::MAX, u8::MAX, Free::Same;
        n_u16: "numeric", u16::MAX, u16::MAX, Free::Same;
        n_u32: "numeric", u32::MAX, u32::MAX, Free::Same;
        n_u64: "numeric(25,0)", u64::MAX, u64::MAX, Free::Same;
        n_i128: "numeric", i128::MAX, i128::MAX, Free::Same;
        n_nz: "numeric", NonZeroU32::MAX, NonZeroU32::MAX, Free::Same;
        // u128 on uuid; free, it's numeric, which uuid has no = with.
        u_u128: "uuid", u128::MAX, u128::MAX, Free::Errors("42804", "42883");
        // Each NonZero on its base type, here wider.
        nz_on_base: "integer", NonZeroI16::MIN, NonZeroI16::MIN, Free::Same;
        // Floats; f32 as double precision.
        f_f32: "real", f32::MAX, f32::MAX, Free::Same;
        f_f64: "float8", f64::MIN_POSITIVE, f64::MIN_POSITIVE, Free::Same;
        f_f32_f8: "double precision", 0.1_f32, 0.1_f32, Free::Same;
        b: "bool", true, true, Free::Same;
        // Text, and the text pairs proof 9 pins.
        s_text: "text", String::from("a'b\\c"), String::from("a'b\\c"), Free::Same;
        s_citext: "citext", String::from("Alice"), String::from("alice"), Free::Differs;
        s_varchar: "varchar(5)", String::from("abcde"), String::from("abcde"), Free::Same;
        s_char: "char(5)", String::from("ab"), String::from("ab "), Free::Differs;
        s_json: "json", String::from(r#"{"b":1,  "a":2}"#), String::from(r#"{"b":1,  "a":2}"#),
            Free::InsertErrors("42804");
        s_jsonb: "jsonb", String::from(r#"{"b":1}"#), String::from(r#"{"b": 1}"#),
            Free::Errors("42804", "42883");
        c_text: "text", 'é', 'é', Free::Same;
        c_varchar: "varchar", 'x', 'x', Free::Same;
        c_char: "char(1)", 'x', 'x', Free::Same;
        bytes: "bytea", vec![0_u8, 255], vec![0_u8, 255], Free::Same;
        bytes_int2: "int2[]", vec![0_u8, 255], vec![0_u8, 255], Free::Skip;
        // The exact numbers at their limits.
        dec: "numeric(28,2)", d("99999999999999999999999999.99"),
            d("99999999999999999999999999.99"), Free::Same;
        num: "numeric", n(&format!("-{}.{}", "9".repeat(200), "1".repeat(50))),
            n(&format!("-{}.{}", "9".repeat(200), "1".repeat(50))), Free::Same;
        uuid: "uuid", Uuid::max(), Uuid::max(), Free::Same;
        // Times, and the instant and naive pairs proof 9 pins.
        t_tstz: "timestamptz", at(), at(), Free::Same;
        t_tstz_ts: "timestamp", at(), at(), Free::Differs;
        t_stamp: "timestamptz", Timestamp::from_unix_micros(-1), Timestamp::from_unix_micros(-1),
            Free::Same;
        t_stamp_ts: "timestamp", Timestamp::from_unix_micros(1), Timestamp::from_unix_micros(1),
            Free::Differs;
        t_ts: "timestamp", at().naive_utc(), at().naive_utc(), Free::Same;
        t_ts_tstz: "timestamptz", at().naive_utc(), at().naive_utc(), Free::Differs;
        t_date: "date", NaiveDate::MIN.max(NaiveDate::from_ymd_opt(-4713, 11, 24).unwrap()),
            NaiveDate::from_ymd_opt(-4713, 11, 24).unwrap(), Free::Same;
        // S13-6: chrono's upper end, and midnight, the other end of a day.
        t_date: "date", NaiveDate::MAX, NaiveDate::MAX, Free::Same;
        t_time: "time", NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999).unwrap(),
            NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999).unwrap(), Free::Same;
        t_time: "time", NaiveTime::MIN, NaiveTime::MIN, Free::Same;
        // JSON; jsonb written into json keeps the value, not its text.
        j: "jsonb", serde_json::json!({"b": 1, "a": [2]}), serde_json::json!({"a": [2], "b": 1}),
            Free::Same;
        j_json: "json", serde_json::json!({"b": 1, "a": 2}), serde_json::json!({"b": 1, "a": 2}),
            Free::Differs;
        ip: "inet", "::1".parse::<IpAddr>().unwrap(), "::1".parse::<IpAddr>().unwrap(), Free::Same;
        ip_cidr: "cidr", "10.1.2.3".parse::<IpAddr>().unwrap(),
            "10.1.2.3".parse::<IpAddr>().unwrap(), Free::Same;
        // Ranges, by T.
        r_i32: "int4range", r(i32::MIN, i32::MAX), r(i32::MIN, i32::MAX), Free::Same;
        r_i64: "int8range", Range::Bounds { lower: Bound::Unbounded, upper: Bound::Included(5_i64) },
            Range::Bounds { lower: Bound::Unbounded, upper: Bound::Excluded(6_i64) }, Free::Same;
        r_dec: "numrange", Range::Bounds { lower: Bound::Included(d("1.5")), upper: Bound::Unbounded },
            Range::Bounds { lower: Bound::Included(d("1.50")), upper: Bound::Unbounded }, Free::Same;
        r_num: "numrange", Range::<Numeric>::Empty, Range::<Numeric>::Empty, Free::Same;
        r_ts: "tsrange", Range::Bounds { lower: Bound::Included(at().naive_utc()),
            upper: Bound::Unbounded }, Range::Bounds { lower: Bound::Included(at().naive_utc()),
            upper: Bound::Unbounded }, Free::Same;
        r_tstz: "tstzrange", Range::Bounds { lower: Bound::Excluded(at()), upper: Bound::Included(at()) },
            Range::<DateTime<Utc>>::Empty, Free::Same;
        r_stamp: "tstzrange", Range::Bounds { lower: Bound::Unbounded,
            upper: Bound::Excluded(Timestamp::from_unix_micros(9)) }, Range::Bounds {
            lower: Bound::Unbounded, upper: Bound::Excluded(Timestamp::from_unix_micros(9)) },
            Free::Same;
        r_date: "daterange", Range::Bounds { lower: Bound::Included(at().date_naive()),
            upper: Bound::Included(at().date_naive()) }, Range::Bounds {
            lower: Bound::Included(at().date_naive()),
            upper: Bound::Excluded(at().date_naive().succ_opt().unwrap()) }, Free::Same;
        // Arrays, and the list pairs proof 9 pins as wrong shapes.
        l_i32: "int4[]", vec![1_i32, i32::MIN], vec![1_i32, i32::MIN], Free::Same;
        l_i16_int4: "integer[]", vec![1_i16, -2], vec![1_i16, -2], Free::CompareErrors("42883");
        l_citext: "citext[]", vec![String::from("A")], vec![String::from("a")],
            Free::CompareErrors("42883");
        l_char: "char(5)[]", vec![String::from("ab")], vec![String::from("ab ")],
            Free::CompareErrors("42883");
        // A text[] against varchar[] is the same wrong shape: an array of
        // another element type has no `=` with the column's.
        l_varchar: "varchar(5)[]", vec![String::from("ab")], vec![String::from("ab")],
            Free::CompareErrors("42883");
        l_text: "text[]", vec![String::from("a"), String::from("")], vec![String::from("a"),
            String::from("")], Free::Same;
        l_tstz: "timestamptz[]", vec![at()], vec![at()], Free::Same;
    );
    let _ = nz::<i32>;
}

// covers: T-0278, R-1207, R-1203, R-1213
#[tokio::test]
async fn a_u128_on_uuid_reads_back_and_sorts_as_the_integers_do() {
    let client = &session("morm_step13_uuid").await;
    simple_rows(client, "CREATE TABLE u (c uuid)").await;
    let mut values = [u128::MAX, 0, 1, 1 << 64, (1 << 127) + 5, 255];
    let column = Matrix::F.u_u128;
    for v in &values {
        let f = Field::<u128, u128>::new(v, column.carrier());
        exec(
            client,
            &format!("INSERT INTO u VALUES (($1::{}))", column.cast()),
            &[f.arg()],
            false,
        )
        .await
        .unwrap();
    }
    let rows = client
        .query("SELECT c FROM u ORDER BY c", &[])
        .await
        .unwrap();
    let read: Vec<u128> = rows
        .iter()
        .map(|row| Probe::<u128>::read::<_, { col::UUID }>(row, 0, "c").unwrap())
        .collect();
    values.sort_unstable();
    assert_eq!(read, values);
}

// covers: T-0278, R-1209, R-1212
#[tokio::test]
async fn free_values_need_no_cast_of_their_own_and_a_column_still_checks_its_type() {
    let client = &session("morm_step13_free").await;
    let null: Option<String> = None;
    let s = String::from("x");
    let list = vec![String::from("a"), String::from("b")];
    for prepared in [false, true] {
        let (n, v, l) = (FreeArg(&null), FreeArg(&s), FreeArg(&list));
        let row = &exec(
            client,
            &format!(
                "SELECT (($1::{c}) IS NULL), concat(($2::{c}), 'y'), \
                 array_length(($3::{cl}), 1), (SELECT count(*) FROM unnest(($3::{cl})))",
                c = <String as SqlType>::CAST,
                cl = <Vec<String> as SqlType>::CAST,
            ),
            &[n.arg(), v.arg(), l.arg()],
            prepared,
        )
        .await
        .unwrap()[0];
        let got: (bool, String, i32, i64) = (row.get(0), row.get(1), row.get(2), row.get(3));
        assert_eq!(got, (true, "xy".into(), 2, 2));
        // A list where one value is expected.
        let e = exec(
            client,
            "SELECT 'x'::text = ($1::text[])",
            &[l.arg()],
            prepared,
        )
        .await
        .unwrap_err();
        assert_eq!(code(&e), "42883");
    }
    // R-1212: a cast with no length still meets the column's own check.
    simple_rows(client, "CREATE TABLE w (v varchar(5), c char(5), b bit(8))").await;
    let long = String::from("abcdefg");
    let short_bits = String::from("101");
    let f = Matrix::F;
    for (column, value, (cast, carrier), want) in [
        (
            "v",
            &long,
            (f.s_varchar.cast(), f.s_varchar.carrier()),
            "22001",
        ),
        ("c", &long, (f.s_char.cast(), f.s_char.carrier()), "22001"),
        (
            "b",
            &short_bits,
            (f.s_bit.cast(), f.s_bit.carrier()),
            "22026",
        ),
    ] {
        let f = Field::<String, String>::new(value, carrier);
        let e = exec(
            client,
            &format!("INSERT INTO w ({column}) VALUES (($1::{cast}))"),
            &[f.arg()],
            false,
        )
        .await
        .unwrap_err();
        assert_eq!(code(&e), want, "{column}");
    }
    assert_eq!(
        (
            Matrix::F.s_varchar.cast(),
            Matrix::F.s_char.cast(),
            Matrix::F.s_bit.cast()
        ),
        ("varchar", "bpchar", "varbit")
    );
}

// covers: R-1209, R-1213, T-0278
#[tokio::test]
async fn every_type_morm_maps_is_a_free_param_encoded_as_its_own_type() {
    // `Param` encodes through `Fits<Self>` (owner decision, "Step 13's
    // question"), so each of these binds free as `&dyn Param`, as
    // `sql_unchecked`, `set_local` and `emit_keyed` take it, with its own
    // cast and carrier; u32 and i8 no longer go as oid and "char".
    let client = &session("morm_step13_param").await;
    let n: Numeric = "-12345678901234567890.5".parse().unwrap();
    let dec = Decimal::new(-15, 1);
    let ts = Timestamp::from_unix_micros(0);
    let id: Uuid = "00000000-0000-0000-0000-00000000002a".parse().unwrap();
    let ip: IpAddr = "10.0.0.1".parse().unwrap();
    let range = Range::Bounds {
        lower: Bound::Included(1_i32),
        upper: Bound::Excluded(5),
    };
    let s = String::from("hé");
    let (s_ref, s_ref2) = (&*s, &s);
    let json = serde_json::json!({"a": 1});
    let boxed: Box<str> = "b".into();
    let cow: std::borrow::Cow<'static, str> = "c".into();
    let some: Option<u16> = Some(7);
    let none: Option<u64> = None;
    let bytes = vec![0_u8, 255];
    let list: &[u32] = &[1, u32::MAX];
    let date = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    let time = NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999).unwrap();
    let cases: Vec<(&dyn morm::Param, &str, Option<&str>)> = vec![
        (&u8::MAX, "int2", Some("255")),
        (&u16::MAX, "int4", Some("65535")),
        (&u32::MAX, "int8", Some("4294967295")),
        (&u64::MAX, "numeric", Some("18446744073709551615")),
        (&i8::MIN, "int2", Some("-128")),
        (
            &i128::MIN,
            "numeric",
            Some("-170141183460469231731687303715884105728"),
        ),
        (
            &u128::MAX,
            "numeric",
            Some("340282366920938463463374607431768211455"),
        ),
        (&NonZeroI8::MIN, "int2", Some("-128")),
        (&NonZeroI16::MAX, "int2", Some("32767")),
        (&NonZeroI32::MIN, "int4", Some("-2147483648")),
        (&NonZeroI64::MAX, "int8", Some("9223372036854775807")),
        (
            &NonZeroI128::MAX,
            "numeric",
            Some("170141183460469231731687303715884105727"),
        ),
        (&NonZeroU8::MAX, "int2", Some("255")),
        (&NonZeroU16::MAX, "int4", Some("65535")),
        (&NonZeroU32::MAX, "int8", Some("4294967295")),
        (&NonZeroU64::MAX, "numeric", Some("18446744073709551615")),
        (
            &NonZeroU128::MAX,
            "numeric",
            Some("340282366920938463463374607431768211455"),
        ),
        (&-0.5_f32, "float4", Some("-0.5")),
        (&true, "bool", Some("true")),
        (&'x', "text", Some("x")),
        (&s, "text", Some("hé")),
        (&s_ref, "text", Some("hé")),
        (&s_ref2, "text", Some("hé")),
        (&boxed, "text", Some("b")),
        (&cow, "text", Some("c")),
        (&n, "numeric", Some("-12345678901234567890.5")),
        (&dec, "numeric", Some("-1.5")),
        (&ts, "timestamptz", Some("1970-01-01 06:00:00+06")),
        (&id, "uuid", Some("00000000-0000-0000-0000-00000000002a")),
        (&ip, "inet", Some("10.0.0.1/32")),
        (&range, "int4range", Some("[1,5)")),
        (&some, "int4", Some("7")),
        (&none, "numeric", None),
        (&bytes, "bytea", Some("\\x00ff")),
        (&list, "int8[]", Some("{1,4294967295}")),
        (&date, "date", Some("2024-02-29")),
        (&time, "time", Some("23:59:59.999999")),
        (&json, "jsonb", Some("{\"a\": 1}")),
    ];
    for prepared in [false, true] {
        for (value, cast, want) in &cases {
            assert_eq!(value.cast(), *cast);
            let free = FreeArg(*value);
            let row = &exec(
                client,
                &format!("SELECT (($1::{cast}))::text"),
                &[free.arg()],
                prepared,
            )
            .await
            .unwrap_or_else(|e| panic!("{cast}: {e}"))[0];
            assert_eq!(row.get::<_, Option<&str>>(0), *want, "{cast}");
        }
        // str and [T] themselves, unsized, are Params too.
        let (s, l) = (FreeArg("x"), FreeArg(&[1_u8, 2][..]));
        let row = &exec(
            client,
            "SELECT (($1::text)), (($2::bytea))::text",
            &[s.arg(), l.arg()],
            prepared,
        )
        .await
        .unwrap()[0];
        assert_eq!(
            (row.get::<_, &str>(0), row.get::<_, &str>(1)),
            ("x", "\\x0102")
        );
    }
}

// covers: R-1208, R-1212, T-0280
#[tokio::test]
async fn built_ins_a_string_may_sit_on_refuse_what_they_cant_hold() {
    // S13-4: a type morm doesn't know is one that isn't a Postgres built-in.
    // morm's list of built-ins is the server's, on each version CI runs:
    // every type in `pg_catalog`, the system catalogs' and views' row types
    // included, and each array by its `_` name read as its element's array
    // (S13-15).
    let client = &session("morm_step13_builtins").await;
    let rows = client
        .query(
            "SELECT t.typname::text, e.typname::text FROM pg_type t \
             LEFT JOIN pg_type e ON e.typarray = t.oid \
             WHERE t.typnamespace = 'pg_catalog'::regnamespace",
            &[],
        )
        .await
        .unwrap();
    let (mut rows_seen, mut arrays) = (0, 0);
    for row in &rows {
        let name: &str = row.get(0);
        assert!(
            morm_core::cast::is_built_in(name),
            "{name} isn't in morm's list"
        );
        if let Some(element) = row.get::<_, Option<&str>>(1) {
            arrays += 1;
            assert_eq!(
                morm_core::cast::type_key(name),
                format!("{element}[]"),
                "{name}"
            );
            assert_eq!(morm_core::cast::array_element(name), Some(element));
            assert_eq!(
                morm_core::cast::is_refused_built_in(name),
                morm_core::cast::is_refused_built_in(&format!("{element}[]")),
                "{name}"
            );
        }
        if name.starts_with("pg_") && morm_core::cast::is_refused_built_in(name) {
            rows_seen += 1;
        }
    }
    assert!(rows.len() > 300 && arrays > 150, "{} {arrays}", rows.len());
    assert!(rows_seen > 100, "{rows_seen}");
    let catalog_rows = client
        .query(
            "SELECT typname::text FROM pg_type WHERE typnamespace = 'pg_catalog'::regnamespace \
             AND typtype = 'c'",
            &[],
        )
        .await
        .unwrap();
    assert!(catalog_rows.len() > 100);
    for row in &catalog_rows {
        let name: &str = row.get(0);
        assert!(morm_core::cast::is_refused_built_in(name), "{name}");
    }
    // Arrays by their `_` names keep what the server does to the element,
    // and a catalog row's `name` attribute keeps 63 bytes, so each is
    // refused as its element is.
    for (sql, stored) in [
        ("(('{\"-1\"}'::text)::_cid)::text", "{4294967295}"),
        (
            "(('{\"[2020-01-01 00:00:00.0000005+00,)\"}'::text)::_tstzrange)::text",
            "{\"[\\\"2020-01-01 00:00:00+00\\\",)\"}",
        ),
        (
            "length(((('(1,' || repeat('x', 70) || ',10,)')::text)::pg_namespace).nspname::text)::text",
            "63",
        ),
    ] {
        let rows = simple_rows(client, &format!("SET timezone = 'UTC'; SELECT {sql}")).await;
        assert_eq!(rows[0].get(0), Some(stored), "{sql}");
    }
    // The built-ins a string may sit on, sent as text cast to them, refuse a
    // value they can't hold, and keep the rest as given or in their own
    // text form, never cut or rounded.
    let cases: &[(&str, &str, Result<&str, &str>)] = &[
        ("xml", "<a  x=\"1\"/>", Ok("<a  x=\"1\"/>")),
        ("xml", "<a>", Err("2200N")),
        ("xml", "<a>&bad;</a>", Err("2200N")),
        ("varbit", "1012", Err("22P02")),
        ("varbit", "0101", Ok("0101")),
        ("macaddr", "08-00-2B-01-02-03", Ok("08:00:2b:01:02:03")),
        ("macaddr", "08:00:2b:01:02:03:04", Err("22P02")),
        ("macaddr", "08:00:2b:01:02", Err("22P02")),
        ("macaddr", "08002b0102030", Err("22P02")),
        ("pg_lsn", "FFFFFFFF/FFFFFFFF", Ok("FFFFFFFF/FFFFFFFF")),
        ("pg_lsn", "1/100000000", Err("22P02")),
        ("pg_lsn", "100000000/1", Err("22P02")),
        ("pg_lsn", "-1/1", Err("22P02")),
    ];
    for (ty, value, want) in cases {
        assert!(morm_core::cast::text_input_exact(ty));
        let s = String::from(*value);
        let f = Field::<String, String>::new(&s, &Type::TEXT);
        let got = exec(
            client,
            &format!("SELECT (($1::text)::{ty})::text"),
            &[f.arg()],
            false,
        )
        .await;
        match (got, want) {
            (Ok(rows), Ok(w)) => assert_eq!(rows[0].get::<_, &str>(0), *w, "{ty} {value}"),
            (Err(e), Err(w)) => assert_eq!(code(&e), *w, "{ty} {value}"),
            (got, _) => panic!("{ty} {value}: {got:?}"),
        }
    }
    // The column's own length still applies to bit(n) and varbit(n).
    simple_rows(client, "CREATE TABLE bits (b bit(8), v varbit(4))").await;
    for (column, value, want) in [
        ("b", "101", "22026"),
        ("b", "101010101", "22026"),
        ("v", "10101", "22001"),
    ] {
        let s = String::from(value);
        let f = Field::<String, String>::new(&s, &Type::TEXT);
        let e = exec(
            client,
            &format!("INSERT INTO bits ({column}) VALUES (($1::varbit))"),
            &[f.arg()],
            false,
        )
        .await
        .unwrap_err();
        assert_eq!(code(&e), want, "{column} {value}");
    }
    // Why the others are refused: their text input cuts or rounds with no
    // error.
    for (ty, value, stored) in [
        ("\"char\"", "abc", "a"),
        ("money", "1.005", "$1.01"),
        ("interval", "1.0000005 seconds", "00:00:01"),
        ("timetz", "12:00:00.1234567+05", "12:00:00.123457+05"),
        ("oid", "-1", "4294967295"),
    ] {
        let key = morm_core::cast::type_key(ty);
        assert!(morm_core::cast::is_refused_built_in(&key), "{ty}");
        let row = client
            .query_one(&format!("SELECT (('{value}'::text)::{ty})::text"), &[])
            .await
            .unwrap();
        assert_eq!(row.get::<_, &str>(0), stored, "{ty}");
    }
    let row = client
        .query_one("SELECT length((repeat('x', 70)::text)::name::text)", &[])
        .await
        .unwrap();
    assert_eq!(row.get::<_, i32>(0), 63);
}

/// Reads the single column of `SELECT {value}::{column}` as a field of type
/// `T` built against `C`, through `from_row_as`'s family decoder.
async fn read_as<T, const C: u32>(client: &Client, value: &str, column: &str) -> morm::Result<T>
where
    T: morm::__private::Decodes + for<'r> morm::__private::Decode<'r>,
{
    let row = client
        .query_one(&format!("SELECT ({value})::{column} AS c"), &[])
        .await
        .unwrap();
    Probe::<T>::read_as::<_, C>(&row, 0, "c")
}

/// Whether `r` is `OutOfRange` naming the column `c`.
fn out_of_range<T: Debug>(r: &morm::Result<T>) -> bool {
    matches!(r, Err(Error::OutOfRange { field: Some("c") }))
}

/// Each integer type reads each integer column's limits and its own, as
/// R-1103 says: exactly in its range, `OutOfRange` outside it.
macro_rules! integer_family {
    ($client:ident; $($ty:ty),*) => {$({
        let columns: [(&str, i128, i128); 4] = [
            ("smallint", i16::MIN.into(), i16::MAX.into()),
            ("integer", i32::MIN.into(), i32::MAX.into()),
            ("bigint", i64::MIN.into(), i64::MAX.into()),
            ("numeric(40,0)", i128::MIN, i128::MAX),
        ];
        for (column, lo, hi) in columns {
            #[allow(clippy::cast_possible_wrap, clippy::cast_lossless)]
            let own = [<$ty>::MIN as i128, (<$ty>::MAX as u128).min(i128::MAX as u128) as i128];
            for v in [lo, hi, own[0], own[1], 0] {
                if v < lo || v > hi {
                    continue;
                }
                let got = read_as::<$ty, { col::OWN }>($client, &v.to_string(), column).await;
                match <$ty>::try_from(v) {
                    Ok(want) => assert_eq!(got.unwrap(), want, "{} {v} on {column}", stringify!($ty)),
                    Err(_) => assert!(out_of_range(&got), "{} {v} on {column}: {got:?}", stringify!($ty)),
                }
            }
        }
        // numeric past every Rust integer, and with a fraction.
        let got = read_as::<$ty, { col::OWN }>($client, &format!("1{}", "0".repeat(39)), "numeric").await;
        assert!(out_of_range(&got));
        let got = read_as::<$ty, { col::OWN }>($client, "1.5", "numeric(6,1)").await;
        assert!(out_of_range(&got));
    })*};
}

// covers: T-0223, R-1103, T-0075, R-0202, R-0423, R-0421, R-0426, R-0772
#[tokio::test]
async fn each_field_reads_every_column_type_in_its_family() {
    let client = &session("morm_step13_family").await;
    integer_family!(client; i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);
    // u128::MAX reads whole from numeric.
    let max = read_as::<u128, { col::OWN }>(client, &u128::MAX.to_string(), "numeric(40,0)")
        .await
        .unwrap();
    assert_eq!(max, u128::MAX);

    // Decimal: every numeric(6,2) value exactly, numeric(40,2) and numeric up
    // to 28 significant digits, and a 30-digit value of either is
    // Error::Decimal, never rounded, while Numeric reads it whole.
    for v in ["9999.99", "-9999.99", "0.01", "0.00", "-0.10"] {
        let got = read_as::<Decimal, { col::NUMERIC }>(client, v, "numeric(6,2)")
            .await
            .unwrap();
        assert_eq!(got.to_string(), v);
    }
    let fits = "12345678901234567890123456.78";
    let thirty = "1234567890123456789012345678.91";
    for column in ["numeric(40,2)", "numeric"] {
        let got = read_as::<Decimal, { col::NUMERIC }>(client, fits, column)
            .await
            .unwrap();
        assert_eq!(got.to_string(), fits);
        let got = read_as::<Decimal, { col::NUMERIC }>(client, thirty, column).await;
        assert!(
            matches!(got, Err(Error::Decimal { field: Some("c") })),
            "{column}: {got:?}"
        );
        let whole = read_as::<Numeric, { col::NUMERIC }>(client, thirty, column)
            .await
            .unwrap();
        assert_eq!(whole.to_string(), thirty);
    }
    for v in ["'NaN'", "'Infinity'"] {
        let got = read_as::<Decimal, { col::NUMERIC }>(client, v, "numeric").await;
        assert!(matches!(got, Err(Error::Decimal { field: Some("c") })));
        assert!(
            read_as::<Numeric, { col::NUMERIC }>(client, v, "numeric")
                .await
                .is_ok()
        );
    }
    // Decimal and Numeric read smallint, integer and bigint at their limits.
    for (column, lo, hi) in [
        ("smallint", i64::from(i16::MIN), i64::from(i16::MAX)),
        ("integer", i64::from(i32::MIN), i64::from(i32::MAX)),
        ("bigint", i64::MIN, i64::MAX),
    ] {
        for v in [lo, hi] {
            let d = read_as::<Decimal, { col::NUMERIC }>(client, &v.to_string(), column).await;
            assert_eq!(d.unwrap(), Decimal::from(v));
            let n = read_as::<Numeric, { col::NUMERIC }>(client, &v.to_string(), column).await;
            assert_eq!(n.unwrap().to_string(), v.to_string());
        }
    }

    // String reads varchar(3), varchar and text.
    for column in ["varchar(3)", "varchar", "text"] {
        let s = read_as::<String, { col::TEXT }>(client, "'ab '", column).await;
        assert_eq!(s.unwrap(), "ab ", "{column}");
    }
    // A String built against char(3): on char(3) 'ab' reads 'ab ', as
    // Postgres sends it; on char(4) trailing spaces trim back to 3.
    const CHAR3: u32 = col::bpchar(3);
    let s = read_as::<String, CHAR3>(client, "'ab'", "char(3)")
        .await
        .unwrap();
    assert_eq!(s, "ab ");
    for (v, want) in [
        ("'ab'", "ab "),
        ("'    '", "   "),
        ("'abcd'", "abcd"),
        ("'ab  '", "ab "),
    ] {
        let s = read_as::<String, CHAR3>(client, v, "char(4)")
            .await
            .unwrap();
        assert_eq!(s, want, "{v}");
        // Borrowed, as ProductRef reads it.
        let row = client
            .query_one(&format!("SELECT ({v})::char(4)"), &[])
            .await
            .unwrap();
        assert_eq!(
            Probe::<&str>::read_as::<_, CHAR3>(&row, 0, "c").unwrap(),
            want
        );
    }
    // Written as 'ab ' to char(4) by the field, it reads back as 'ab '.
    simple_rows(client, "CREATE TABLE ch (c char(4))").await;
    let ab = String::from("ab ");
    let f = Field::<String, String>::new(&ab, Matrix::F.s_char.carrier());
    exec(
        client,
        "INSERT INTO ch VALUES (($1::bpchar))",
        &[f.arg()],
        false,
    )
    .await
    .unwrap();
    let row = client.query_one("SELECT c FROM ch", &[]).await.unwrap();
    assert_eq!(
        Probe::<String>::read_as::<_, CHAR3>(&row, 0, "c").unwrap(),
        "ab "
    );

    // DateTime<Utc> reads timestamptz(0) and timestamptz, NaiveDateTime
    // timestamp(3), each exactly.
    let tz = "'2026-05-01 12:00:00.123456+00'";
    let got = read_as::<DateTime<Utc>, { col::OWN }>(client, tz, "timestamptz").await;
    assert_eq!(got.unwrap().timestamp_micros(), 1_777_636_800_123_456);
    let got = read_as::<DateTime<Utc>, { col::OWN }>(client, tz, "timestamptz(0)").await;
    assert_eq!(got.unwrap().timestamp_micros(), 1_777_636_800_000_000);
    let got = read_as::<Timestamp, { col::OWN }>(client, tz, "timestamptz(0)").await;
    assert_eq!(got.unwrap().unix_micros(), 1_777_636_800_000_000);
    let got = read_as::<NaiveDateTime, { col::OWN }>(
        client,
        "'2026-05-01 12:00:00.123456'",
        "timestamp(3)",
    )
    .await;
    assert_eq!(
        got.unwrap().and_utc().timestamp_micros(),
        1_777_636_800_123_000
    );
    // An array reads an array of its element's family.
    let got = read_as::<Vec<i64>, { col::OWN }>(client, "'{1,2}'", "int2[]")
        .await
        .unwrap();
    assert_eq!(got, [1, 2]);
    let got = read_as::<Vec<i16>, { col::OWN }>(client, "'{1,70000}'", "int4[]").await;
    assert!(out_of_range(&got));

    // S13-6: the time types at their real limits. A day's last microsecond
    // and the date chrono ends on read exactly; 24:00:00, which Postgres
    // holds, `infinity` and a date past chrono's are OutOfRange, never
    // wrapped or clamped.
    let got = read_as::<NaiveTime, { col::OWN }>(client, "'23:59:59.999999'", "time(6)").await;
    assert_eq!(
        got.unwrap(),
        NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999).unwrap()
    );
    let got = read_as::<NaiveTime, { col::OWN }>(client, "'24:00:00'", "time").await;
    assert!(out_of_range(&got), "{got:?}");
    let got = read_as::<NaiveDate, { col::OWN }>(client, "'262142-12-31'", "date").await;
    assert_eq!(got.unwrap(), NaiveDate::MAX);
    for (v, column) in [
        ("'262143-01-01'", "date"),
        ("'infinity'", "date"),
        ("'-infinity'", "date"),
    ] {
        let got = read_as::<NaiveDate, { col::OWN }>(client, v, column).await;
        assert!(out_of_range(&got), "{v}: {got:?}");
    }
    for v in ["'infinity'", "'-infinity'"] {
        let got = read_as::<DateTime<Utc>, { col::OWN }>(client, v, "timestamptz").await;
        assert!(out_of_range(&got), "{v}: {got:?}");
        let got = read_as::<NaiveDateTime, { col::OWN }>(client, v, "timestamp").await;
        assert!(out_of_range(&got), "{v}: {got:?}");
        let got = read_as::<Timestamp, { col::OWN }>(client, v, "timestamptz").await;
        assert!(out_of_range(&got), "{v}: {got:?}");
    }
    // NULL in each family, as an Option field reads it.
    macro_rules! null_reads {
        ($($ty:ty, $code:expr, $column:literal);*) => {$(
            let got = read_as::<Option<$ty>, { $code }>(client, "NULL", $column).await;
            assert!(matches!(got, Ok(None)), "{} on {}: {got:?}", stringify!($ty), $column);
        )*};
    }
    null_reads!(
        i32, col::OWN, "bigint"; u64, col::OWN, "numeric(25,0)"; Decimal, col::NUMERIC, "integer";
        Numeric, col::NUMERIC, "numeric"; String, col::TEXT, "varchar(3)";
        String, CHAR3, "char(4)"; DateTime<Utc>, col::OWN, "timestamptz(0)";
        NaiveDateTime, col::OWN, "timestamp(3)"; NaiveDate, col::OWN, "date";
        NaiveTime, col::OWN, "time"; Vec<i64>, col::OWN, "int2[]"
    );
}

/// T-0338's model: fields on an explicit `sql` of another type they carry.
#[morm::model(table = "on_sql", no_default)]
#[derive(Clone, PartialEq)]
pub struct OnSql {
    #[col(sql = "timestamp")]
    pub at: DateTime<Utc>,
    #[col(sql = "timestamp")]
    pub stamp: Timestamp,
    #[col(sql = "timestamptz")]
    pub naive: NaiveDateTime,
    #[col(sql = "varchar(5)")]
    pub s_varchar: String,
    #[col(sql = "char(3)")]
    pub s_char: String,
    #[col(sql = "citext")]
    pub s_citext: String,
    #[col(sql = "json")]
    pub s_json: String,
    #[col(sql = "jsonb")]
    pub s_jsonb: String,
    #[col(sql = "varchar")]
    pub c_varchar: char,
    #[col(sql = "char(1)")]
    pub c_char: char,
    #[col(sql = "json")]
    pub v_json: serde_json::Value,
    #[col(sql = "double precision")]
    pub f: f32,
    #[col(sql = "timestamp[]")]
    pub l_at: Vec<DateTime<Utc>>,
    #[col(sql = "timestamp[]")]
    pub l_stamp: Vec<Timestamp>,
    #[col(sql = "timestamptz[]")]
    pub l_naive: Vec<NaiveDateTime>,
    #[col(sql = "varchar(5)[]")]
    pub l_varchar: Vec<String>,
    #[col(sql = "char(3)[]")]
    pub l_char: Vec<String>,
    #[col(sql = "citext[]")]
    pub l_citext: Vec<String>,
    #[col(sql = "json[]")]
    pub l_json: Vec<String>,
    #[col(sql = "jsonb[]")]
    pub l_jsonb: Vec<String>,
    #[col(sql = "varchar[]")]
    pub l_c_varchar: Vec<char>,
    #[col(sql = "char(1)[]")]
    pub l_c_char: Vec<char>,
    #[col(sql = "json[]")]
    pub l_v_json: Vec<serde_json::Value>,
    #[col(sql = "float8[]")]
    pub l_f: Vec<f32>,
}

const ON_SQL: &str = "CREATE TABLE on_sql (
    at timestamp, stamp timestamp, naive timestamptz, s_varchar varchar(5),
    s_char char(3), s_citext citext, s_json json, s_jsonb jsonb, c_varchar varchar,
    c_char char(1), v_json json, f double precision, l_at timestamp[], l_stamp timestamp[],
    l_naive timestamptz[], l_varchar varchar(5)[], l_char char(3)[], l_citext citext[],
    l_json json[], l_jsonb jsonb[], l_c_varchar varchar[], l_c_char char(1)[],
    l_v_json json[], l_f float8[]
)";

/// The row written by hand, `f` holding `f`.
fn on_sql_row(f: &str) -> String {
    format!(
        "INSERT INTO on_sql VALUES (
            '2026-05-01 12:00:00.25', '2026-05-01 12:00:00.25', '2026-05-01 12:00:00.25+00',
            'ab', 'ab', 'Alice', '{{\"b\":1,  \"a\":2}}', '{{\"b\":1,  \"a\":2}}', 'x', 'y',
            '{{\"b\":1,  \"a\":2}}', {f},
            '{{\"2026-05-01 12:00:00.25\"}}', '{{\"2026-05-01 12:00:00.25\"}}',
            '{{\"2026-05-01 12:00:00.25+00\"}}', '{{ab}}', '{{ab}}', '{{Alice}}',
            ARRAY['{{\"b\":1,  \"a\":2}}']::json[], ARRAY['{{\"b\":1,  \"a\":2}}']::jsonb[],
            '{{x}}', '{{y}}', ARRAY['{{\"b\":1,  \"a\":2}}']::json[], '{{0.5}}'
        )"
    )
}

// covers: T-0338, R-1302, R-1207
#[tokio::test]
async fn fields_on_an_explicit_sql_read_rows_written_by_hand() {
    let client = &session("morm_step13_on_sql").await;
    simple_rows(client, ON_SQL).await;
    simple_rows(client, &on_sql_row("0.5")).await;
    let want = OnSql {
        at: at(),
        stamp: Timestamp::from_unix_micros(at().timestamp_micros()),
        naive: at().naive_utc(),
        s_varchar: "ab".into(),
        s_char: "ab ".into(),
        s_citext: "Alice".into(),
        s_json: r#"{"b":1,  "a":2}"#.into(),
        s_jsonb: r#"{"a": 2, "b": 1}"#.into(),
        c_varchar: 'x',
        c_char: 'y',
        v_json: serde_json::json!({"a": 2, "b": 1}),
        f: 0.5,
        l_at: vec![at()],
        l_stamp: vec![Timestamp::from_unix_micros(at().timestamp_micros())],
        l_naive: vec![at().naive_utc()],
        l_varchar: vec!["ab".into()],
        l_char: vec!["ab ".into()],
        l_citext: vec!["Alice".into()],
        l_json: vec![r#"{"b":1,  "a":2}"#.into()],
        l_jsonb: vec![r#"{"a": 2, "b": 1}"#.into()],
        l_c_varchar: vec!['x'],
        l_c_char: vec!['y'],
        l_v_json: vec![serde_json::json!({"a": 2, "b": 1})],
        l_f: vec![0.5],
    };
    let select = format!("SELECT {} FROM on_sql", OnSql::SELECT);
    for prepared in [false, true] {
        let rows = exec(client, &select, &[], prepared).await.unwrap();
        let row = &rows[0];
        assert_eq!(OnSql::from_row(row).unwrap(), want);
        assert_eq!(OnSql::from_row_named(row).unwrap(), want);
        let borrowed = OnSqlRef::from_row(row).unwrap();
        assert_eq!(
            (
                borrowed.s_varchar,
                borrowed.s_char,
                borrowed.s_citext,
                borrowed.s_jsonb
            ),
            ("ab", "ab ", "Alice", r#"{"a": 2, "b": 1}"#)
        );
        let named = OnSqlRef::from_row_named(row).unwrap();
        assert_eq!(named.s_json, r#"{"b":1,  "a":2}"#);
        assert_eq!(named.at, at());
    }
    // f32 on double precision holding 0.1: out of range, never rounded.
    simple_rows(client, "TRUNCATE on_sql").await;
    simple_rows(client, &on_sql_row("0.1")).await;
    let row = client.query_one(&select, &[]).await.unwrap();
    assert!(matches!(
        OnSql::from_row(&row),
        Err(Error::OutOfRange { field: Some("f") })
    ));
}

/// A narrower field than its column, its CHECK removed outside morm.
#[morm::model(table = "narrow", no_default)]
pub struct Narrow {
    #[col(sql = "bigint")]
    pub n: i32,
}

// covers: T-0075, R-0202
#[tokio::test]
async fn a_value_the_field_cant_hold_is_out_of_range_naming_the_column() {
    let client = &session("morm_step13_narrow").await;
    simple_rows(
        client,
        "CREATE TABLE narrow (n bigint); INSERT INTO narrow VALUES (4294967296)",
    )
    .await;
    let row = client
        .query_one(&format!("SELECT {} FROM narrow", Narrow::SELECT), &[])
        .await
        .unwrap();
    assert!(matches!(
        Narrow::from_row(&row),
        Err(Error::OutOfRange { field: Some("n") })
    ));
}

/// The values at the edge of what chrono, `Decimal` and ranges of them hold
/// (S13-1, S13-2).
#[morm::model(table = "edges", no_default)]
pub struct Edges {
    pub t: Option<NaiveTime>,
    pub d: Option<NaiveDate>,
    pub ts: Option<Vec<NaiveTime>>,
    pub dr: Option<Range<NaiveDate>>,
    pub tr: Option<Range<DateTime<Utc>>>,
    pub mr: Option<Range<Timestamp>>,
    #[col(sql = "numrange")]
    pub nr: Option<Range<Decimal>>,
}

// covers: T-0075, R-1103, R-0423, R-0202, R-1213
#[tokio::test]
async fn values_past_what_a_field_holds_are_its_own_error_naming_it() {
    let client = &session("morm_step13_edges").await;
    simple_rows(
        client,
        "CREATE TABLE edges (t time, d date, ts time[], dr daterange, tr tstzrange, \
         mr tstzrange, nr numrange)",
    )
    .await;
    let read = async |set: &str| {
        simple_rows(
            client,
            &format!("DELETE FROM edges; INSERT INTO edges ({set})"),
        )
        .await;
        let q = format!("SELECT {} FROM edges", Edges::SELECT);
        let row = client.query_one(&q, &[]).await.unwrap();
        (Edges::from_row(&row), Edges::from_row_named(&row))
    };
    // The limits each type does hold read exactly, and NULL as None.
    let (e, n) = read(
        "t, d, ts, dr, tr, mr, nr) VALUES ('23:59:59.999999', '262142-12-31', \
         '{00:00:00,23:59:59.999999}', '[4713-01-01 BC,262142-12-30]', \
         '[2000-01-01 00:00:00+00,)', '(,2000-01-01 00:00:00+00]', \
         '[-79228162514264337593543950335,79228162514264337593543950335]'",
    )
    .await;
    let e = e.unwrap();
    assert!(n.is_ok());
    assert_eq!(e.t, NaiveTime::from_hms_micro_opt(23, 59, 59, 999_999));
    assert_eq!(e.d, NaiveDate::from_ymd_opt(262_142, 12, 31));
    assert_eq!(
        e.dr,
        Some(Range::Bounds {
            lower: Bound::Included(NaiveDate::from_ymd_opt(-4712, 1, 1).unwrap()),
            upper: Bound::Excluded(NaiveDate::from_ymd_opt(262_142, 12, 31).unwrap()),
        })
    );
    assert_eq!(
        e.nr,
        Some(Range::Bounds {
            lower: Bound::Included(Decimal::MIN),
            upper: Bound::Included(Decimal::MAX),
        })
    );
    let (e, _) = read("t) VALUES (NULL").await;
    let e = e.unwrap();
    assert_eq!((e.t, e.d, e.dr, e.nr), (None, None, None, None));
    // Each value its field can't hold, by position and by name.
    for (set, field, decimal) in [
        ("t) VALUES ('24:00:00'", "t", false),
        ("ts) VALUES ('{01:00:00,24:00:00}'", "ts", false),
        ("d) VALUES ('infinity'", "d", false),
        ("d) VALUES ('-infinity'", "d", false),
        ("d) VALUES ('262143-01-01'", "d", false),
        ("dr) VALUES ('[2000-01-01,infinity)'", "dr", false),
        (
            "tr) VALUES ('[-infinity,2000-01-01 00:00:00+00)'",
            "tr",
            false,
        ),
        (
            "mr) VALUES ('[2000-01-01 00:00:00+00,infinity]'",
            "mr",
            false,
        ),
        (
            "nr) VALUES ('[1,123456789012345678901234567890]'",
            "nr",
            true,
        ),
        (
            "nr) VALUES ('[0.1234567890123456789012345678901,1]'",
            "nr",
            true,
        ),
    ] {
        let (by_position, by_name) = read(set).await;
        for r in [by_position, by_name] {
            match r {
                Err(Error::Decimal { field: Some(f) }) if decimal && f == field => {}
                Err(Error::OutOfRange { field: Some(f) }) if !decimal && f == field => {}
                other => panic!("{set}: {other:?}"),
            }
        }
    }
}

/// S13-5: string fields of each owned type, on their own column and on
/// `char(3)`, which a field built against it trims back to 3.
#[morm::model(table = "strs", no_default)]
pub struct Strs {
    pub c: std::borrow::Cow<'static, str>,
    pub b: Box<str>,
    #[col(sql = "char(3)")]
    pub p: Option<std::borrow::Cow<'static, str>>,
    pub l: Vec<std::borrow::Cow<'static, str>>,
}

// covers: R-1213, R-0186, R-1103
#[tokio::test]
async fn a_cow_field_reads_owned_and_box_str_takes_text() {
    let client = &session("morm_step13_strs").await;
    // Their default columns, `text` (R-0186), as a field's cast names them.
    assert_eq!((Strs::F.c.cast(), Strs::F.b.cast()), ("text", "text"));
    simple_rows(
        client,
        "CREATE TABLE strs (c text, b text, p char(4), l text[]); \
         INSERT INTO strs VALUES ('hé', 'box', 'ab  ', '{x,y}')",
    )
    .await;
    let row = client
        .query_one(&format!("SELECT {} FROM strs", Strs::SELECT), &[])
        .await
        .unwrap();
    for s in [
        Strs::from_row(&row).unwrap(),
        Strs::from_row_named(&row).unwrap(),
    ] {
        assert!(matches!(&s.c, std::borrow::Cow::Owned(v) if v == "hé"));
        assert_eq!(&*s.b, "box");
        assert!(matches!(&s.p, Some(std::borrow::Cow::Owned(v)) if v == "ab "));
        assert_eq!(s.l, ["x", "y"]);
    }
}

/// R-1299's model, with `db_check`; its CHECKs are pinned word for word in
/// morm's `types_tests.rs`.
#[morm::model(table = "priced", no_default)]
pub struct Priced {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(12,2)", default = "0", min = 0, max = 100.5, db_check)]
    pub price: Decimal,
    #[col(sql = "numeric(40,2)", default = "-1.25", min = -1.25, db_check)]
    pub total: Numeric,
}

const PRICED: &str = "CREATE TABLE priced (
    id int8 PRIMARY KEY,
    price numeric(12,2) NOT NULL DEFAULT 0,
    total numeric(40,2) NOT NULL DEFAULT -1.25,
    CONSTRAINT \"__CHK_priced_price_rules__\" CHECK (\"price\" >= '0' AND \"price\" <= '100.5'),
    CONSTRAINT \"__CHK_priced_total_rules__\" CHECK (\"total\" >= '-1.25' AND \"total\" <> 'NaN')
)";

// covers: R-1299, R-0424, R-0772
#[tokio::test]
async fn decimal_and_numeric_bounds_agree_in_the_app_and_on_postgres() {
    let client = &session("morm_step13_priced").await;
    simple_rows(client, PRICED).await;
    // The literal defaults, as Postgres stores them.
    simple_rows(client, "INSERT INTO priced (id) VALUES (0)").await;
    let row = client
        .query_one(&format!("SELECT {} FROM priced", Priced::SELECT), &[])
        .await
        .unwrap();
    let stored = Priced::from_row(&row).unwrap();
    let new = Priced::new(0);
    assert_eq!((stored.price, &stored.total), (new.price, &new.total));
    // Each bound at its boundary.
    for (id, (price, total, app_ok)) in (1..).zip([
        ("0", "-1.25", true),
        ("100.50", "9999", true),
        ("-0.01", "0", false),
        ("100.51", "0", false),
        ("1", "-1.26", false),
        ("1", "NaN", false),
    ]) {
        let row = Priced {
            id,
            price: price.parse().unwrap(),
            total: total.parse().unwrap(),
        };
        let app = morm::__private::check_rules(&row).is_ok();
        assert_eq!(app, app_ok, "{price} {total}");
        let price_f = Field::<Decimal, Decimal>::new(&row.price, Priced::F.price.carrier());
        let total_f = Field::<Numeric, Numeric>::new(&row.total, Priced::F.total.carrier());
        let db = exec(
            client,
            "INSERT INTO priced VALUES (($1::int8), ($2::numeric), ($3::numeric))",
            &[(&row.id, Type::INT8), price_f.arg(), total_f.arg()],
            false,
        )
        .await;
        assert_eq!(db.is_ok(), app_ok, "{price} {total}: {db:?}");
    }
    // R-0424: Postgres would round 1.005 into numeric(12,2) as 1.01 with no
    // error, so the field's rule refuses it.
    let rounded = client
        .query_one("SELECT 1.005::numeric(12,2)::text", &[])
        .await
        .unwrap();
    assert_eq!(rounded.get::<_, String>(0), "1.01");
    let row = Priced {
        id: 99,
        price: "1.005".parse().unwrap(),
        total: "0".parse().unwrap(),
    };
    assert!(matches!(
        morm::__private::check_rules(&row),
        Err(Error::Validation(_))
    ));
    // And a value past the column's digits gets the database's error.
    let big = "123456789012345678901234567.5".parse::<Decimal>().unwrap();
    let f = Field::<Decimal, Decimal>::new(&big, Priced::F.price.carrier());
    let e = exec(
        client,
        "SELECT ($1::numeric)::numeric(12,2)",
        &[f.arg()],
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(code(&e), "22003");
    let _ = <Priced as Model>::SELECT;
}

// covers: R-0430, R-0207, R-1208
#[test]
fn the_readme_says_numeric_is_slower_and_how_to_compare_times() {
    let readme = include_str!("../../README.md");
    assert!(readme.contains(
        "`numeric` decoding is slower than integer decoding. When a column holds a fixed \
         number of decimal places and speed matters most, store `bigint` minor units, such as \
         cents, the fastest choice."
    ));
    assert!(readme.contains("compare stored values, not values read from the clock"));
    // S13-4's loud notice.
    assert!(readme.contains(
        "> **A field can't sit on a Postgres built-in type morm doesn't map, such as `\"char\"`, \
         `name`, `money`, `interval` or `timetz`.**"
    ));
    // The section is there once (S13-11).
    assert_eq!(readme.matches("\n## Numbers and times\n").count(), 1);
}

// covers: R-0419, R-0421, R-0420
#[tokio::test]
async fn numeric_holds_what_no_fixed_size_type_does_and_numeric_reads_it_whole() {
    let client = &session("morm_step13_numeric").await;
    // 131,072 digits before the point, Postgres's limit, and NaN and the
    // infinities: Numeric reads each whole, Decimal refuses each.
    let huge = format!("{}.5", "9".repeat(131_072));
    for v in [huge.as_str(), "NaN", "Infinity", "-Infinity"] {
        let row = client
            .query_one(&format!("SELECT '{v}'::numeric"), &[])
            .await
            .unwrap();
        let n = Probe::<Numeric>::read::<_, { col::NUMERIC }>(&row, 0, "c").unwrap();
        assert_eq!(n.to_string(), v);
        let d = Probe::<Decimal>::read::<_, { col::NUMERIC }>(&row, 0, "c");
        assert!(matches!(d, Err(Error::Decimal { field: Some("c") })));
        // And back, bound through a numeric column.
        let f = Field::<Numeric, Numeric>::new(&n, &Type::NUMERIC);
        let back = exec(client, "SELECT ($1::numeric)::text", &[f.arg()], false)
            .await
            .unwrap();
        assert_eq!(back[0].get::<_, String>(0), v);
    }
    // S13-9: Numeric parses every value Postgres holds, 131,072 digits before
    // the point and 16,383 after, and Postgres reads back what it sends.
    let limit = format!("-{}.{}", "9".repeat(131_072), "9".repeat(16_383));
    let n: Numeric = limit.parse().unwrap();
    let f = Field::<Numeric, Numeric>::new(&n, &Type::NUMERIC);
    let back = exec(
        client,
        &format!("SELECT ($1::numeric)::text, ($1::numeric) = '{limit}'::numeric"),
        &[f.arg()],
        false,
    )
    .await
    .unwrap();
    assert_eq!(back[0].get::<_, String>(0), limit);
    assert!(back[0].get::<_, bool>(1));
    // Decimal at its limits.
    for v in [
        "79228162514264337593543950335",
        "-79228162514264337593543950335",
        "0.0000000000000000000000000001",
    ] {
        let row = client
            .query_one(&format!("SELECT '{v}'::numeric"), &[])
            .await
            .unwrap();
        let d = Probe::<Decimal>::read::<_, { col::NUMERIC }>(&row, 0, "c").unwrap();
        assert_eq!(d.to_string(), v);
        let f = Field::<Decimal, Decimal>::new(&d, &Type::NUMERIC);
        let back = exec(client, "SELECT ($1::numeric)::text", &[f.arg()], true)
            .await
            .unwrap();
        assert_eq!(back[0].get::<_, String>(0), v);
    }
}
