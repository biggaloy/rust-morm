//! Running SQL through `Conn::run`, the internal query entry point, for tests
//! that read a session's settings or a backend's pid: each statement on a
//! connection checked out for it, as every morm query runs.

use std::sync::Arc;
use std::time::Duration;

use morm::__private::StaleClock;
use morm::{Cache, Conn, Db, Params, Query, RowSink};
use tokio_postgres::Row;
use tokio_postgres::types::Type;

/// Collects every row.
pub struct Collect(pub Vec<Row>);

impl RowSink for Collect {
    type Output = Vec<Row>;
    fn row(&mut self, row: Row) -> morm::Result<()> {
        self.0.push(row);
        Ok(())
    }
    fn finish(self, _: u64) -> morm::Result<Vec<Row>> {
        Ok(self.0)
    }
}

/// Counts the rows a statement affected or returned.
pub struct Count;

impl RowSink for Count {
    type Output = u64;
    fn row(&mut self, _: Row) -> morm::Result<()> {
        Ok(())
    }
    fn finish(self, rows: u64) -> morm::Result<u64> {
        Ok(rows)
    }
}

/// Every row of `sql`, run unnamed, with no parameters.
pub async fn rows(c: &impl Conn, sql: &str) -> morm::Result<Vec<Row>> {
    query(c, sql, &(), Cache::None).await
}

/// Every row of `sql` with `params`, through the cache `cache` names.
pub async fn query<P: Params + ?Sized>(
    c: &impl Conn,
    sql: &str,
    params: &P,
    cache: Cache,
) -> morm::Result<Vec<Row>> {
    c.run(
        Query {
            text: sql,
            params,
            cache,
            uncounted: false,
        },
        Collect(Vec::new()),
    )
    .await
}

/// A column as the simple protocol would print it: `t` or `f` for a
/// boolean, a number in decimal, text as it is, and `""` for `NULL`.
pub fn text(row: &Row, i: usize) -> String {
    let ty = row.columns()[i].type_().clone();
    match ty {
        Type::BOOL => row
            .get::<_, Option<bool>>(i)
            .map_or(String::new(), |b| if b { "t" } else { "f" }.to_owned()),
        Type::INT2 => row
            .get::<_, Option<i16>>(i)
            .map_or(String::new(), |v| v.to_string()),
        Type::INT4 => row
            .get::<_, Option<i32>>(i)
            .map_or(String::new(), |v| v.to_string()),
        Type::INT8 => row
            .get::<_, Option<i64>>(i)
            .map_or(String::new(), |v| v.to_string()),
        Type::OID => row
            .get::<_, Option<u32>>(i)
            .map_or(String::new(), |v| v.to_string()),
        _ => row.get::<_, Option<String>>(i).unwrap_or_default(),
    }
}

/// The first column of the first row of `sql`, as [`text`] prints it.
pub async fn one(c: &impl Conn, sql: &str) -> String {
    let rows = rows(c, sql).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
    text(&rows[0], 0)
}

/// The backend pid of the connection a statement runs on.
pub async fn pid(c: &impl Conn) -> i32 {
    one(c, "SELECT pg_backend_pid()").await.parse().unwrap()
}

/// Stops the clock `db`'s stale windows run on: what a test asserts inside a
/// `stale_cooldown`, a window, an epoch or a cool-down, then happens inside
/// it however slow the machine, where real time could end it first. It ends
/// only once the test moves the clock, by [`last_ms`] and [`window_ends`].
pub fn stop_clock(db: &Db) -> Arc<StaleClock> {
    let clock = morm::__private::stale_clock(db);
    clock.stop();
    clock
}

/// Moves the stopped clock to the last millisecond of `cooldown`, a
/// `stale_cooldown` that began at the clock's time: what a test asserts next
/// fails when the library ends the window, epoch or cool-down any earlier.
pub fn last_ms(clock: &StaleClock, cooldown: Duration) {
    clock.advance(cooldown - Duration::from_millis(1));
}

/// Moves the stopped clock from [`last_ms`] to the very end of that
/// `stale_cooldown`: what a test asserts next fails when the library ends it
/// any later. That a pool's own clock keeps real time is for morm's unit test
/// `a_window_an_epoch_and_a_cool_down_end_in_real_time_on_a_pools_own_clock`.
pub fn window_ends(clock: &StaleClock) {
    clock.advance(Duration::from_millis(1));
}
