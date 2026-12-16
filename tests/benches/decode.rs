//! R-0925: `#[model]`'s `from_row`, when every column has the type the
//! binary was built against, against the same rows decoded by hand with
//! tokio-postgres's `row.get`. Both read 10,000 rows already fetched from the
//! test server (see `morm_tests::target`), so only decoding is timed.
//!
//! `cargo bench -p morm-tests --bench decode` prints each median as libtest
//! does, which `.github/scripts/bench_metrics.py` reads, and fails if the
//! generated path costs more than 10% over the hand-written one. Run without
//! `--bench`, it decodes once and checks the two agree.

use std::hint::black_box;
use std::time::Instant;

use morm::Model;
use morm_tests::{connect, simple_rows};
use tokio_postgres::Row;

// covers: R-0925
#[morm::model(table = "bench_decode")]
#[derive(PartialEq)]
pub struct Item {
    #[col(pk)]
    pub id: i64,
    pub qty: i32,
    pub name: String,
    pub note: Option<String>,
    pub price: f64,
    pub active: bool,
}

/// What a hand-written decoder of the same rows does, returning the
/// driver's error as `from_row` does rather than panicking.
fn by_hand(row: &Row) -> morm::Result<Item> {
    let pg = |e| morm::Error::Postgres(Box::new(e));
    Ok(Item {
        id: row.try_get(0).map_err(pg)?,
        qty: row.try_get(1).map_err(pg)?,
        name: row.try_get(2).map_err(pg)?,
        note: row.try_get(3).map_err(pg)?,
        price: row.try_get(4).map_err(pg)?,
        active: row.try_get(5).map_err(pg)?,
    })
}

/// The median time, in nanoseconds, of decoding every row `rounds` times.
fn median(rows: &[Row], rounds: usize, decode: impl Fn(&Row) -> Item) -> f64 {
    let mut times: Vec<f64> = (0..rounds)
        .map(|_| {
            let start = Instant::now();
            for row in rows {
                black_box(decode(black_box(row)));
            }
            start.elapsed().as_nanos() as f64
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let bench = std::env::args().any(|a| a == "--bench");
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step05_bench CASCADE",
        "CREATE SCHEMA morm_step05_bench",
        "SET search_path TO morm_step05_bench",
        "CREATE TABLE bench_decode (id int8 PRIMARY KEY, qty int4 NOT NULL, name text NOT NULL,
            note text, price float8 NOT NULL, active bool NOT NULL)",
        "INSERT INTO bench_decode SELECT i, i % 1000, 'item ' || i,
            CASE WHEN i % 2 = 0 THEN 'a note' END, i * 0.5, i % 3 = 0
            FROM generate_series(1, 10000) i",
    ] {
        simple_rows(&client, sql).await;
    }
    let sql = format!("SELECT {} FROM bench_decode ORDER BY id", Item::SELECT);
    let rows = client.query(&sql, &[]).await.unwrap();
    for row in &rows {
        assert!(Item::from_row(row).unwrap() == by_hand(row).unwrap());
    }
    if !bench {
        return;
    }
    let rounds = 101;
    // Warm both up, then take each median twice, alternating, and keep the
    // lower, so neither is measured only while the machine is busy.
    let mut morm = f64::MAX;
    let mut hand = f64::MAX;
    for _ in 0..2 {
        hand = hand.min(median(&rows, rounds, |r| by_hand(r).unwrap()));
        morm = morm.min(median(&rows, rounds, |r| Item::from_row(r).unwrap()));
    }
    println!("test decode_10000_rows_by_hand ... bench: {hand:.0} ns/iter (+/- 0)");
    println!("test decode_10000_rows_from_row ... bench: {morm:.0} ns/iter (+/- 0)");
    let ratio = morm / hand;
    println!("from_row / by hand: {ratio:.3}");
    assert!(
        ratio <= 1.10,
        "from_row costs {:.1}% over hand-written decoding",
        (ratio - 1.0) * 100.0
    );
}
