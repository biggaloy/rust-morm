//! Step 03: a repeated query call allocates nothing to start (owner decision,
//! "Step 03's API questions", 5). No builder is awaited directly, so none is
//! boxed into a nameable future: an entry point returns a builder or a future,
//! and a builder ends in a method returning a future, all held by value.
//!
//! What this can check before the steps that build them: building every frozen
//! entry point's builder or future, `update_only` and a `morm::List` in a comp
//! included, on a real connection, and the futures of `Db::connect`,
//! `connect_as` and `connect_to` and the `Db::options()` builder (owner
//! decision, "Step 03's questions 10 to 12"), counts no allocation on this
//! thread. `db.hold()` and `db.hold_options().hold()` need a `Db`, which has
//! no constructor until step 11, so `tests/tests/contracts.rs` only
//! type-checks them; step 12 measures them. Both are `#[track_caller]`
//! functions returning the future (owner decision, "Step 03's question 14"),
//! whose caller's location is a `&'static`, so recording it allocates
//! nothing. Each builder's step writes
//! its ending method and shows what a repeated statement allocates once it
//! runs (R-0338, R-0391).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use morm::{Conn, Db, List, Sql};
use morm_tests::connect;
use morm_tests::contracts::*;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

fn count() {
    // During a thread's teardown the counter is gone; nothing is measured then.
    let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
}

// SAFETY: every call goes straight to the system allocator with the same
// arguments; counting touches only a thread-local Cell, which never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller's contract is passed through unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: as for alloc.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: as for alloc.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as for alloc.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations(f: impl FnOnce()) -> u64 {
    let before = ALLOCATIONS.with(Cell::get);
    f();
    ALLOCATIONS.with(Cell::get) - before
}

// Builds every frozen entry point once and drops what it returns unpolled.
fn every_call<C: Conn>(
    conn: &C,
    rows: &mut [Order],
    one: &mut Line,
    parents: &[Order],
    q: &Sql<'static, ()>,
) {
    drop(conn.get::<Order>(1_i32));
    drop(conn.get::<Line>((1_i32, Id(2))));
    drop(conn.get_by(Order::F.code, "a"));
    drop(conn.get_where(Order::F.id, "BETWEEN $1 AND $2", &[&1_i32, &Id(9)]));
    let _ = conn.get_all_by(Order::F.note, &Code(String::new()));
    let _ = conn.get_q::<Order>();
    let _ = conn.select::<Line>();
    let _ = conn.raw::<Order>(q);
    let _ = conn.sql(q);
    let _ = conn.load_related(Line::F.order, parents, |o| o.id);
    let _ = conn.insert(one);
    let _ = conn.insert_many(rows);
    let _ = conn.insert_stream::<Event>(futures_util::stream::empty());
    let _ = conn.upsert(one, Line::UK.code_on_open_lines);
    let _ = conn
        .upsert_many(rows, Order::F.code)
        .update_only((Order::F.code, Order::F.note));
    let _ = conn.update::<Order>(7_i32);
    let _ = conn.update_q::<Event>();
    let _ = conn.update_each::<Order>(rows, (Order::F.code, Order::F.note));
    let _ = conn.update_all::<Event>();
    let _ = conn.delete::<Order>(Id(1));
    let _ = conn.delete_ids::<Order>(&[1, 2, 3]);
    // By reference (owner decisions, "Step 03's question 15" and "Step 03's
    // question 16"): a plain key is copied, never allocated.
    let id = Id(4);
    drop(conn.get::<Order>(&id));
    let _ = conn.update::<Order>(&id);
    let _ = conn.delete::<Order>(&&id);
    let _ = conn.delete_ids::<Order>(&[&id, &id]);
    let _ = conn.update::<Line>((&id, &7_i32));
    let _ = conn.delete_by(Order::F.code, "a");
    let _ = conn.delete_where(Order::F.id, "< $1", &[&5_i32]);
    let _ = conn.delete_q::<Event>();
    let _ = conn.delete_all::<Event>();
    // A list in a comp, wrapped in morm::List.
    let ids = [7_i32, 9];
    drop(conn.get_where(Order::F.id, "<> ALL($1)", &[&List(&ids[..])]));
    let _ = conn.delete_where(Order::F.id, "= ANY($1)", &[&List(&ids[..])]);
    // Opening a pool: the plain async fns, and the options builder.
    drop(Db::connect());
    drop(Db::connect_as("jobs"));
    drop(Db::connect_to("postgresql:///app"));
    let _ = Db::options();
}

#[tokio::test]
async fn a_repeated_call_allocates_nothing_to_start() {
    let conn = PgConn {
        client: connect().await,
    };
    let mut rows = vec![Order {
        id: Id(1),
        code: Code("a".into()),
        note: None,
    }];
    let mut one = Line {
        order: Id(1),
        line: Id(1),
        code: Code("b".into()),
    };
    let parents = rows.clone();
    let q = select_count("event");
    // The first call may set up something lazily; repeats must not allocate.
    every_call(&conn, &mut rows, &mut one, &parents, &q);
    for _ in 0..3 {
        let n = allocations(|| every_call(&conn, &mut rows, &mut one, &parents, &q));
        assert_eq!(n, 0, "a repeated call allocated {n} times");
    }
    // The counter sees this thread's allocations.
    assert_eq!(
        allocations(|| drop(std::hint::black_box(Box::new(1_u8)))),
        1
    );
}

// Owner decision, "Step 03's question 16": a reference to a plain key or
// value is copied into the field's type, through the hidden IntoField, as a
// write by key and `.set` convert it, and nothing is allocated.
#[test]
fn converting_a_plain_key_by_reference_allocates_nothing() {
    use morm::query::{IntoField, IntoKey};
    use std::hint::black_box;

    let (wide, narrow, id) = (5_i64, 3_i32, Id(7));
    let convert = || {
        black_box(IntoField::<i64>::into_field(black_box(&wide)));
        black_box(IntoField::<i64>::into_field(black_box(&&wide)));
        black_box(IntoField::<i64>::into_field(black_box(&narrow)));
        black_box(IntoField::<i64>::to_field(black_box(&&narrow)));
        black_box(IntoField::<Option<i64>>::into_field(black_box(&wide)));
        black_box(IntoField::<Option<i64>>::into_field(black_box(&Some(
            4_i64,
        ))));
        black_box(IntoKey::<Id>::into_key(black_box(&id)));
        black_box(IntoKey::<Id>::to_key(black_box(&&narrow)));
        black_box(IntoKey::<(Id, Id)>::into_key(black_box((&id, &narrow))));
    };
    convert();
    assert_eq!(allocations(convert), 0);
}

/// Proof 6's rows: text, bytes and a nullable field, with integers beside
/// them that morm decodes itself.
#[morm::model(table = "doc")]
pub struct Doc {
    #[col(pk)]
    pub id: i64,
    pub title: String,
    pub note: Option<String>,
    pub body: Vec<u8>,
    pub size: u32,
    pub rank: Option<u16>,
}

// Step 05, proof 6: decoding 1,000 rows into DocRef, and writing each as JSON
// into the caller's buffer, allocates nothing; the owned model allocates for
// each String and Vec<u8> (R-0215, R-0925).
// covers: R-0215, R-0925
#[tokio::test]
async fn a_borrowed_row_decodes_with_no_allocation() {
    use morm::Model;

    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step05_alloc CASCADE",
        "CREATE SCHEMA morm_step05_alloc",
        "SET search_path TO morm_step05_alloc",
        "CREATE TABLE doc (id int8 PRIMARY KEY, title text NOT NULL, note text,
            body bytea NOT NULL, size int8 NOT NULL, rank int4)",
        "INSERT INTO doc SELECT i, 'title ' || i, CASE WHEN i % 2 = 0 THEN 'n' END,
            decode(lpad(to_hex(i), 8, '0'), 'hex'), i,
            CASE WHEN i % 3 = 0 THEN i % 60000 END
            FROM generate_series(1, 1000) i",
    ] {
        client.batch_execute(sql).await.unwrap();
    }
    let sql = format!("SELECT {} FROM doc ORDER BY id", Doc::SELECT);
    let rows = client.query(&sql, &[]).await.unwrap();
    assert_eq!(rows.len(), 1000);
    // The caller's buffer, big enough up front.
    let mut out = Vec::with_capacity(1 << 20);
    let n = allocations(|| {
        for row in &rows {
            let r = DocRef::from_row(row).unwrap();
            serde_json::to_writer(&mut out, &r).unwrap();
        }
    });
    assert_eq!(n, 0, "DocRef allocated {n} times");
    assert!(out.starts_with(b"{\"id\":1,\"title\":\"title 1\",\"note\":null"));
    let owned = allocations(|| {
        for row in &rows {
            std::hint::black_box(Doc::from_row(row).unwrap());
        }
    });
    assert!(owned >= 2000, "the owned model allocated {owned} times");
}

/// R-0423's model: `Decimal` on its own `numeric`, on a bounded one and in
/// an `Option`.
#[morm::model(table = "money", no_default)]
pub struct Money {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric")]
    pub amount: morm::Decimal,
    #[col(sql = "numeric(12,2)")]
    pub price: morm::Decimal,
    #[col(sql = "numeric")]
    pub rate: Option<morm::Decimal>,
}

// Step 13 (S13-7): morm decodes and encodes `Decimal` with no heap use, from
// a real row through `from_row`, at 28 digits and in range, and refuses a
// value past them with a zero-sized error, allocating nothing either way.
// covers: R-0423, R-0420
#[tokio::test]
async fn decimal_decodes_and_encodes_with_no_heap_use() {
    use bytes::BytesMut;
    use morm::__private::{Read, col};
    use morm::{Decimal, Fits, Model};
    use tokio_postgres::types::{FromSql, Type};

    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step13_alloc CASCADE",
        "CREATE SCHEMA morm_step13_alloc",
        "SET search_path TO morm_step13_alloc",
        "CREATE TABLE money (id int8 PRIMARY KEY, amount numeric NOT NULL,
            price numeric(12,2) NOT NULL, rate numeric)",
        "INSERT INTO money SELECT i, i * 1.5 - 7000.25, i / 7.0, CASE WHEN i % 2 = 0
            THEN 0.0000000000000000000000000001 * i END FROM generate_series(1, 997) i",
        "INSERT INTO money VALUES (998, 79228162514264337593543950335, -9999999999.99,
            -7.922816251426433759354395033), (999, 0, 0, NULL)",
    ] {
        client.batch_execute(sql).await.unwrap();
    }
    let sql = format!("SELECT {} FROM money ORDER BY id", Money::SELECT);
    let rows = client.query(&sql, &[]).await.unwrap();
    assert_eq!(rows.len(), 999);
    let mut sum = Decimal::ZERO;
    let n = allocations(|| {
        for row in &rows {
            let m = Money::from_row(row).unwrap();
            sum += m.price;
        }
    });
    assert_eq!(n, 0, "decoding Decimal allocated {n} times");
    assert_eq!(Money::from_row(&rows[997]).unwrap().amount, Decimal::MAX);
    // Encoding each, into the caller's buffer.
    let values: Vec<Decimal> = rows
        .iter()
        .map(|r| Money::from_row(r).unwrap().amount)
        .collect();
    let mut out = BytesMut::with_capacity(1 << 16);
    let n = allocations(|| {
        for v in &values {
            Fits::<Decimal>::encode(v, &Type::NUMERIC, &mut out).unwrap();
        }
    });
    assert_eq!(n, 0, "encoding Decimal allocated {n} times");
    // A value past 28 digits: Error::Decimal's cause, with nothing allocated.
    let row = client
        .query_one("SELECT 1234567890123456789012345678901::numeric", &[])
        .await
        .unwrap();
    let raw = row.get::<_, Raw>(0).0;
    let n = allocations(|| {
        let e = Read::<Decimal, { col::NUMERIC }>::from_sql(&Type::NUMERIC, &raw);
        assert!(e.is_err_and(|e| e.is::<morm::__private::DecimalError>()));
    });
    assert_eq!(n, 0, "refusing a Decimal allocated {n} times");
    std::hint::black_box(sum);
}

/// A column's bytes, as the server sent them.
struct Raw(Vec<u8>);

impl<'a> tokio_postgres::types::FromSql<'a> for Raw {
    fn from_sql(
        _: &tokio_postgres::types::Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Raw(raw.to_vec()))
    }

    fn accepts(_: &tokio_postgres::types::Type) -> bool {
        true
    }
}
