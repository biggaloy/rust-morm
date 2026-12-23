//! Step 13 (S13-6): the `time` feature's types on Postgres, with the
//! session's `TimeZone` not UTC, as chrono's are in `tests/types.rs`:
//! `OffsetDateTime`, `PrimitiveDateTime`, `Date` and `Time`, a list and an
//! `Option` of them and a `Range` of each that has one, bound through their
//! fields at their limits and read back exactly by position and by name, an
//! instant on `timestamp` as its UTC wall time and a naive time on
//! `timestamptz` as UTC, each free as its own type, each reading its family,
//! and each value it can't hold, `24:00:00`, `infinity` and a date past the
//! `time` crate's range, `Error::OutOfRange` naming the field.
//!
//! `cargo test -p morm-tests --test time_types`: `time` is a default feature.

use std::ops::Bound;

use morm::__private::{Probe, col};
use morm::convert::{Arg, Field, Free};
use morm::{Error, Model, Range};
use morm_tests::{connect, simple_rows};
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};
use tokio_postgres::Client;
use tokio_postgres::types::{ToSql, Type};

#[morm::model(table = "tt", no_default)]
pub struct Tt {
    #[col(pk)]
    pub id: i64,
    pub at: OffsetDateTime,
    #[col(sql = "timestamp")]
    pub at_ts: OffsetDateTime,
    pub wall: PrimitiveDateTime,
    #[col(sql = "timestamptz")]
    pub wall_tz: PrimitiveDateTime,
    pub day: Date,
    pub t: Time,
    pub o: Option<Time>,
    pub l: Vec<Date>,
    pub r_at: Range<OffsetDateTime>,
    pub r_wall: Range<PrimitiveDateTime>,
    pub r_day: Range<Date>,
}

const TT: &str = "CREATE TABLE tt (id int8 PRIMARY KEY, at timestamptz, at_ts timestamp,
    wall timestamp, wall_tz timestamptz, day date, t time, o time, l date[],
    r_at tstzrange, r_wall tsrange, r_day daterange)";

/// A session whose `TimeZone` isn't UTC, in a schema of its own.
async fn session(schema: &str) -> Client {
    let client = connect().await;
    simple_rows(
        &client,
        &format!(
            "SET TimeZone = 'Asia/Dhaka'; DROP SCHEMA IF EXISTS {schema} CASCADE; \
             CREATE SCHEMA {schema}; SET search_path = {schema}"
        ),
    )
    .await;
    client
}

/// One row's values, bound through their fields.
struct Row {
    at: OffsetDateTime,
    wall: PrimitiveDateTime,
    day: Date,
    t: Time,
    o: Option<Time>,
}

impl Row {
    fn range<T: Copy>(lo: T, hi: T) -> Range<T> {
        Range::Bounds {
            lower: Bound::Included(lo),
            upper: Bound::Excluded(hi),
        }
    }
}

/// Inserts `r` as row `id`, each value bound through its field as its
/// column's carrier and cast, through `query_typed` or a prepared statement.
async fn insert(client: &Client, id: i64, r: &Row, prepared: bool) {
    let f = Tt::F;
    let l = vec![r.day, r.day];
    let r_at = Row::range(r.at, r.at + time::Duration::microseconds(1));
    let r_wall = Row::range(r.wall, r.wall + time::Duration::microseconds(1));
    let r_day = Row::range(r.day, r.day.next_day().unwrap_or(r.day));
    let values = (
        Field::<i64, i64>::new(&id, f.id.carrier()),
        Field::<OffsetDateTime, _>::new(&r.at, f.at.carrier()),
        Field::<OffsetDateTime, _>::new(&r.at, f.at_ts.carrier()),
        Field::<PrimitiveDateTime, _>::new(&r.wall, f.wall.carrier()),
        Field::<PrimitiveDateTime, _>::new(&r.wall, f.wall_tz.carrier()),
        Field::<Date, _>::new(&r.day, f.day.carrier()),
        Field::<Time, _>::new(&r.t, f.t.carrier()),
        Field::<Option<Time>, _>::new(&r.o, f.o.carrier()),
        Field::<Vec<Date>, _>::new(&l, f.l.carrier()),
        Field::<Range<OffsetDateTime>, _>::new(&r_at, f.r_at.carrier()),
        Field::<Range<PrimitiveDateTime>, _>::new(&r_wall, f.r_wall.carrier()),
        Field::<Range<Date>, _>::new(&r_day, f.r_day.carrier()),
    );
    let casts = [
        f.id.cast(),
        f.at.cast(),
        f.at_ts.cast(),
        f.wall.cast(),
        f.wall_tz.cast(),
        f.day.cast(),
        f.t.cast(),
        f.o.cast(),
        f.l.cast(),
        f.r_at.cast(),
        f.r_wall.cast(),
        f.r_day.cast(),
    ];
    let text = format!(
        "INSERT INTO tt VALUES ({})",
        casts
            .iter()
            .enumerate()
            .map(|(i, c)| format!("(${}::{c})", i + 1))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let params: Vec<(&(dyn ToSql + Sync), Type)> = vec![
        values.0.arg(),
        values.1.arg(),
        values.2.arg(),
        values.3.arg(),
        values.4.arg(),
        values.5.arg(),
        values.6.arg(),
        values.7.arg(),
        values.8.arg(),
        values.9.arg(),
        values.10.arg(),
        values.11.arg(),
    ];
    if prepared {
        let types: Vec<Type> = params.iter().map(|p| p.1.clone()).collect();
        let stmt = client.prepare_typed(&text, &types).await.unwrap();
        let v: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.0).collect();
        client.execute(&stmt, &v).await.unwrap();
    } else {
        client.query_typed(&text, &params).await.unwrap();
    }
}

fn date(y: i32, m: Month, d: u8) -> Date {
    Date::from_calendar_date(y, m, d).unwrap()
}

// covers: R-0049, T-0278, T-0223, T-0338, R-1207, R-1302, R-1103, T-0075, R-1213
#[tokio::test]
async fn the_time_crates_types_round_trip_at_their_limits() {
    let client = &session("morm_step13_time").await;
    simple_rows(client, TT).await;
    // Postgres's first day (4714-11-24 BC), and the time crate's last
    // microsecond; midnight and a day's last microsecond.
    let first = date(-4713, Month::November, 24);
    let last = date(9999, Month::December, 30);
    let end = Time::from_hms_micro(23, 59, 59, 999_999).unwrap();
    let rows = [
        Row {
            at: PrimitiveDateTime::new(first, Time::MIDNIGHT).assume_utc(),
            wall: PrimitiveDateTime::new(first, Time::MIDNIGHT),
            day: first,
            t: Time::MIDNIGHT,
            o: None,
        },
        Row {
            at: PrimitiveDateTime::new(last, end).assume_utc(),
            wall: PrimitiveDateTime::new(last, end),
            day: last,
            t: end,
            o: Some(end),
        },
    ];
    for (i, r) in rows.iter().enumerate() {
        insert(client, i as i64 + 1, r, i == 1).await;
    }
    let q = format!("SELECT {} FROM tt ORDER BY id", Tt::SELECT);
    let read = client.query(&q, &[]).await.unwrap();
    for (row, want) in read.iter().zip(&rows) {
        for got in [Tt::from_row(row).unwrap(), Tt::from_row_named(row).unwrap()] {
            assert_eq!(got.at, want.at);
            assert_eq!(got.at_ts, want.at);
            assert_eq!(got.wall, want.wall);
            assert_eq!(got.wall_tz, want.wall);
            assert_eq!((got.day, got.t, got.o), (want.day, want.t, want.o));
            assert_eq!(got.l, [want.day, want.day]);
            assert_eq!(
                got.r_at,
                Row::range(want.at, want.at + time::Duration::microseconds(1))
            );
            assert_eq!(
                got.r_wall,
                Row::range(want.wall, want.wall + time::Duration::microseconds(1))
            );
        }
    }
    // An instant on timestamp is its UTC wall time, and a naive time on
    // timestamptz is read as UTC, whatever the session's zone.
    let row = &client
        .query_one(
            "SELECT at_ts::text, (wall_tz AT TIME ZONE 'UTC')::text FROM tt WHERE id = 2",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        (row.get::<_, &str>(0), row.get::<_, &str>(1)),
        ("9999-12-30 23:59:59.999999", "9999-12-30 23:59:59.999999")
    );
    // Each free, as its own type, finds the row its field wrote.
    let r = &rows[1];
    for (column, cast, value) in [
        ("at", "timestamptz", &r.at as &dyn morm::Param),
        ("wall", "timestamp", &r.wall),
        ("day", "date", &r.day),
        ("t", "time", &r.t),
        ("o", "time", &r.o),
    ] {
        assert_eq!(value.cast(), cast);
        let free = Free(value);
        let n: i64 = client
            .query_typed(
                &format!("SELECT count(*) FROM tt WHERE {column} = ($1::{cast})"),
                &[free.arg()],
            )
            .await
            .unwrap()[0]
            .get(0);
        assert_eq!(n, 1, "{column}");
    }
    // Each reads its family: a timestamptz or timestamp of any precision.
    let one = |sql: String| async move { client.query_one(&sql, &[]).await.unwrap() };
    let row = one("SELECT '2026-05-01 12:00:00.123456+00'::timestamptz(0)".into()).await;
    let got = Probe::<OffsetDateTime>::read_as::<_, { col::OWN }>(&row, 0, "c").unwrap();
    assert_eq!(got.unix_timestamp(), 1_777_636_800);
    let row = one("SELECT '2026-05-01 12:00:00.123456'::timestamp(3)".into()).await;
    let got = Probe::<PrimitiveDateTime>::read_as::<_, { col::OWN }>(&row, 0, "c").unwrap();
    assert_eq!(got.microsecond(), 123_000);
    // Each value a field can't hold: OutOfRange naming it.
    for (set, field) in [
        ("t = '24:00:00'", "t"),
        ("o = '24:00:00'", "o"),
        ("day = 'infinity'", "day"),
        ("day = '-infinity'", "day"),
        ("day = '10000-01-01'", "day"),
        ("l = '{2000-01-01,infinity}'", "l"),
        ("at = 'infinity'", "at"),
        ("at_ts = '-infinity'", "at_ts"),
        ("wall = '10000-01-01 00:00:00'", "wall"),
        ("wall_tz = 'infinity'", "wall_tz"),
        ("r_at = '[2000-01-01 00:00:00+00,infinity)'", "r_at"),
        ("r_wall = '[-infinity,2000-01-01 00:00:00)'", "r_wall"),
        ("r_day = '[2000-01-01,infinity)'", "r_day"),
    ] {
        simple_rows(client, &format!("BEGIN; UPDATE tt SET {set} WHERE id = 1")).await;
        let row = client
            .query_one(&format!("SELECT {} FROM tt WHERE id = 1", Tt::SELECT), &[])
            .await
            .unwrap();
        for r in [Tt::from_row(&row), Tt::from_row_named(&row)] {
            assert!(
                matches!(r, Err(Error::OutOfRange { field: Some(f) }) if f == field),
                "{set}: {r:?}"
            );
        }
        simple_rows(client, "ROLLBACK").await;
    }
}
