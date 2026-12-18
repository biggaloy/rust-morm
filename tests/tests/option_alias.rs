//! S5-23 on Postgres: an `Option` field written through a type alias is
//! nullable, as R-0186 says for `Option<T>`, so `None` from it inserts through
//! the model's own `INSERT` and reads back as `None`. The table is the one
//! morm's DDL writes from the metadata, which morm's
//! `model_types_tests.rs` (`an_option_behind_a_type_alias_is_nullable`)
//! checks column by column: each alias field's column is nullable.

use morm::Model;
use morm_tests::{connect, simple_rows};

type OptI = Option<i32>;
type OptBytes = Option<Vec<u8>>;

#[morm::model(table = "via_alias", no_default)]
#[derive(Clone, PartialEq)]
pub struct ViaAlias {
    #[col(pk)]
    pub id: i64,
    pub via_i: OptI,
    pub via_bytes: OptBytes,
}

/// What the metadata says: both alias columns nullable.
const TABLE: &str = "CREATE TABLE via_alias (
    id int8 PRIMARY KEY,
    via_i int4,
    via_bytes bytea
)";

// covers: R-0186
#[tokio::test]
async fn none_through_a_type_alias_inserts_and_reads_back() {
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_s5_23 CASCADE",
        "CREATE SCHEMA morm_s5_23",
        "SET search_path TO morm_s5_23",
        TABLE,
    ] {
        simple_rows(&client, sql).await;
    }
    let rows = [
        ViaAlias {
            id: 1,
            via_i: None,
            via_bytes: None,
        },
        ViaAlias {
            id: 2,
            via_i: Some(7),
            via_bytes: Some(b"x".to_vec()),
        },
    ];
    for row in &rows {
        let n = client
            .execute(ViaAlias::INSERT, &[&row.id, &row.via_i, &row.via_bytes])
            .await
            .unwrap();
        assert_eq!(n, 1);
    }
    let sql = format!("SELECT {} FROM via_alias ORDER BY id", ViaAlias::SELECT);
    let got: Vec<ViaAlias> = client
        .query(&sql, &[])
        .await
        .unwrap()
        .iter()
        .map(|r| ViaAlias::from_row(r).unwrap())
        .collect();
    assert!(got == rows, "{got:?}");
    simple_rows(&client, "DROP SCHEMA morm_s5_23 CASCADE").await;
}
