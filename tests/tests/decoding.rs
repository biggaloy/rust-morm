//! Step 15's T-0347: decoding follows the column's real type (R-1309). A
//! file of its own, since it reads morm's process-wide counters of choices,
//! which another test in the same binary would move.

use morm::{Conn, model};
use morm_tests::scene::scene;

#[model(table = "d")]
#[view(pub DOut, fields = "id, n")]
pub struct D {
    #[col(pk)]
    pub id: i64,
    pub n: i32,
}

/// The counters' change since `before`: choices, runs through `from_row`,
/// runs through `from_row_as`.
fn since(before: (u64, u64, u64, u64)) -> (u64, u64, u64) {
    let now = morm::__private::counters();
    (now.0 - before.0, now.1 - before.1, now.2 - before.2)
}

// covers: T-0347, R-1309, R-0389
#[tokio::test]
async fn decoding_follows_the_columns_real_type() {
    let s = scene("r15_decoding", None).await;
    s.sql(
        "CREATE TABLE d (id int8 PRIMARY KEY, n integer NOT NULL);
         INSERT INTO d SELECT i, i FROM generate_series(1, 10000) i;",
    )
    .await;
    let db = s.db("max = 1\n").await;
    let get = || db.get::<D>(7);

    // A cached statement on an integer column: one choice, at its prepare,
    // and its rows through from_row.
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert_eq!(since(c), (1, 1, 0));
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert_eq!(since(c), (0, 1, 0), "a cached run chooses nothing");

    // The column becomes bigint: the next run gets 0A000, prepares again,
    // chooses again, and reads through from_row_as with bigint's decoder.
    s.sql("ALTER TABLE d ALTER n TYPE bigint").await;
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert_eq!(since(c), (1, 0, 1));
    // The stale-statement repair may clear the connection's caches once
    // more (R-0718), which prepares it again, and chooses again with it;
    // after that the choice is kept with the statement.
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert!(matches!(since(c), (0 | 1, 0, 1)), "{:?}", since(c));
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert_eq!(since(c), (0, 0, 1), "the choice is kept with the statement");

    // A query_typed call on the changed column chooses from its own result.
    let c = morm::__private::counters();
    let one = db
        .get_q::<D>()
        .by(D::F.id, &9)
        .custom_plan()
        .one()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(one.n, 9);
    assert_eq!(since(c), (1, 0, 1));

    // And back: from_row again.
    s.sql("ALTER TABLE d ALTER n TYPE integer").await;
    let c = morm::__private::counters();
    assert_eq!(get().await.unwrap().unwrap().n, 7);
    assert_eq!(since(c), (1, 1, 0));

    // 10,000 rows: one choice per prepare and per query_typed call, none per
    // row. A shape's first use runs unnamed, its second prepares it, its
    // third reuses it.
    let list = || db.select::<D>().filter().order().all().fetch();
    for (run, choices) in [(0, 1), (1, 1), (2, 0)] {
        let c = morm::__private::counters();
        let rows = list().await.unwrap();
        assert_eq!(rows.len(), 10_000);
        assert_eq!(rows[9_999].n, 10_000);
        assert_eq!(since(c), (choices, 1, 0), "run {run}");
    }
    let c = morm::__private::counters();
    let rows = db
        .select::<D>()
        .filter()
        .custom_plan()
        .all()
        .fetch()
        .await
        .unwrap();
    assert_eq!(rows.len(), 10_000);
    assert_eq!(
        since(c),
        (1, 1, 0),
        "query_typed: one choice for 10,000 rows"
    );
    // On bigint, the 10,000 rows read through from_row_as, still one choice.
    s.sql("ALTER TABLE d ALTER n TYPE bigint").await;
    let c = morm::__private::counters();
    let rows = list().await.unwrap();
    assert_eq!(rows[0].n, 1);
    assert_eq!(since(c), (1, 0, 1));
    // A view's borrowed form reads through its statement's choice too: its
    // i32 field from the bigint column, which from_row couldn't read, with
    // one choice for the 10,000 rows.
    let c = morm::__private::counters();
    let refs = db
        .select::<DOut>()
        .filter()
        .order()
        .all()
        .fetch_ref()
        .await
        .unwrap();
    assert_eq!(refs.len(), 10_000);
    let last: DOutRef<'_> = refs.get(9_999).unwrap().unwrap();
    assert_eq!((last.id, last.n), (10_000, 10_000));
    assert_eq!(since(c).0, 1);

    // A partial row follows the column's real type the same way (S15-1):
    // `filter_cols` on the bigint column reads its i32 through the family
    // decoder, in every ending, with one choice per prepare or unnamed run
    // and none per row.
    const F: __DColumns = D::F;
    let cols = || db.select::<D>().filter_cols((F.id, F.n)).order();
    for run in 0..3 {
        let c = morm::__private::counters();
        let rows = cols().all().fetch().await.unwrap();
        assert_eq!(rows.len(), 10_000);
        assert_eq!(rows[9_999], (10_000, 10_000));
        let (choices, native, family) = since(c);
        assert!(choices <= 1, "run {run}: {choices} choices");
        assert_eq!((native, family), (0, 1), "run {run}");
    }
    let refs = cols().all().fetch_ref().await.unwrap();
    assert_eq!(refs.get(4).unwrap().unwrap(), (5, 5));
    let val = || {
        db.select::<D>()
            .filter_cols((F.n,))
            .by(F.id, &42)
            .fetch_val()
    };
    assert_eq!(val().await.unwrap(), 42);
    let one = cols().by(F.id, &43).fetch_one().await.unwrap();
    assert_eq!(one, (43, 43));
    let mut sum = 0_i64;
    let streamed = cols()
        .stream(|(_, n)| {
            sum += i64::from(n);
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!((streamed, sum), (10_000, 50_005_000));

    // And back to integer: each column through its own decoder again.
    s.sql("ALTER TABLE d ALTER n TYPE integer").await;
    for run in 0..3 {
        let c = morm::__private::counters();
        let rows = cols().all().fetch().await.unwrap();
        assert_eq!(rows[0], (1, 1));
        let (choices, native, family) = since(c);
        assert!(choices <= 1, "run {run}: {choices} choices");
        assert_eq!((native, family), (1, 0), "run {run}");
    }
    assert_eq!(val().await.unwrap(), 42);
}
