//! Step 14 on a real server: a model's compile-time SQL through
//! `statement_cache`, rows with nothing beside their fields, and what two
//! tags on one query look like to `pg_stat_statements`.

use morm::convert::Free;
use morm::{Cache, Conn, Model, Query, RowSink};
use morm_tests::scene::scene;
use morm_tests::session::{self, text};

#[morm::model(base = "bare", table = "s14_item")]
pub struct Item {
    #[col(pk)]
    pub id: i64,
    pub name: String,
}

/// Reads each row as an `Item`, by position.
struct Items(Vec<Item>);

impl RowSink for Items {
    type Output = Vec<Item>;
    fn row(&mut self, row: tokio_postgres::Row) -> morm::Result<()> {
        self.0.push(Item::from_row(&row)?);
        Ok(())
    }
    fn finish(self, _: u64) -> morm::Result<Vec<Item>> {
        Ok(self.0)
    }
}

// Fixed at compile time: get and delete by primary key, the column list and
// the insert of a model with no defaulted optional fields.
const GET: &str = Item::GET;
const DELETE: &str = Item::DELETE;
const INSERT: &str = Item::INSERT;
const SELECT: &str = <Item as Model>::SELECT;

// covers: R-0720, R-0725, R-0704
#[tokio::test]
async fn get_and_delete_by_key_are_compile_time_text_and_rows_carry_nothing_extra() {
    let s = scene("item", None).await;
    s.sql("CREATE TABLE s14_item (id int8 PRIMARY KEY, name text NOT NULL)")
        .await;
    let db = s.db("max = 1\n").await;
    for (id, name) in [(1_i64, "a"), (2, "b")] {
        session::query(&db, INSERT, &(Free(&id), Free(name)), Cache::Statement)
            .await
            .unwrap_or_else(|e| panic!("{INSERT}: {e}"));
    }
    let got = db
        .run(
            Query {
                text: GET,
                params: &(Free(&2_i64),),
                cache: Cache::Statement,
                uncounted: false,
            },
            Items(Vec::new()),
        )
        .await
        .unwrap();
    assert_eq!((got[0].id, got[0].name.as_str()), (2, "b"));
    assert!(GET.contains(SELECT), "{GET}");
    session::query(&db, DELETE, &(Free(&1_i64),), Cache::Statement)
        .await
        .unwrap();
    // Both kept in statement_cache, prepared once each.
    let prepared: Vec<String> = session::rows(&db, "SELECT statement FROM pg_prepared_statements")
        .await
        .unwrap()
        .iter()
        .map(|r| text(r, 0))
        .collect();
    for sql in [GET, DELETE, INSERT] {
        assert_eq!(
            prepared.iter().filter(|p| p.as_str() == sql).count(),
            1,
            "{sql}: {prepared:?}"
        );
    }
    // A row is its fields and nothing more.
    assert_eq!(
        std::mem::size_of::<Item>(),
        std::mem::size_of::<(i64, String)>()
    );
}

// covers: R-0714, R-0713
#[tokio::test]
async fn two_tags_on_one_query_share_its_query_identifier() {
    let s = scene("tags", None).await;
    let db = s.db("max = 2\nmax_holds = 1\n").await;
    let held = db.hold().await.unwrap();
    session::rows(&held, "SET compute_query_id = on")
        .await
        .unwrap();
    let mut ids = Vec::new();
    for tag in ["orders.list", "orders.export"] {
        let mut sql = String::from("EXPLAIN (VERBOSE) ");
        morm::__private::push_tag(&mut sql, tag);
        sql.push_str("SELECT count(*) FROM pg_class WHERE relpages > ($1::int4)");
        let plan: Vec<String> = session::query(&held, &sql, &(Free(&1_i32),), Cache::None)
            .await
            .unwrap()
            .iter()
            .map(|r| text(r, 0))
            .collect();
        let id = plan
            .iter()
            .find_map(|l| l.trim().strip_prefix("Query Identifier: "))
            .unwrap_or_else(|| panic!("{plan:?}"))
            .to_owned();
        ids.push(id);
    }
    // pg_stat_statements keys by this identifier, which ignores comments,
    // so it merges the two calls; logs show each tag.
    assert_eq!(ids[0], ids[1]);
    held.release().await;
}
