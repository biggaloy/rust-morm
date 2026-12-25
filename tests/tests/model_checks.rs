//! Step 30 on Postgres: the CHECKs `#[model]` writes into its metadata, a
//! range CHECK for a column wider than its field's type and a `TextEnum`'s
//! `__CHK_{table}_{column}_enum__`, built from the models on scratch,
//! diffed against a database and migrated onto it, where they refuse
//! direct SQL writes; adding or removing a variant replaces the enum's
//! CHECK through the constraint diff (T-0074, T-0183).
//!
//! The metadata is only in a `--cfg morm_mgr` build, as `morm-mgr` has it,
//! so `ci.yml` runs this file with that flag on each Postgres version.
#![cfg(morm_mgr)]

use morm::TextEnum;
use morm_core::config::Connection;
use morm_core::manifest::Manifest;
use morm_core::meta::ModelMeta;
use morm_migrate::scratch::{Scratch, ScratchDb};
use morm_migrate::{Schema, diff, plan};
use tokio_postgres::Client;

const SCHEMA: &str = "morm_s30";

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Two {
    #[default]
    Open,
    Shut,
}

#[derive(TextEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Three {
    #[default]
    Open,
    Shut,
    Ajar,
}

// A door, with a u16 on Postgres's integer and a two-label state. A plain
// comment, so both models give the table the same comment.
#[morm::model(table = "doors", schema = "morm_s30", base = "common")]
pub struct DoorTwo {
    pub width: u16,
    pub state: Two,
}

// The same table, its state given a third label.
#[morm::model(table = "doors", schema = "morm_s30", base = "common")]
pub struct DoorThree {
    pub width: u16,
    pub state: Three,
}

/// The scratch server: the test server, over its socket.
fn scratch() -> Scratch {
    let e = morm_tests::endpoints();
    let host = e.socket.0.display().to_string().replace('/', "%2F");
    let url = format!("postgres://{}@{host}:{}/postgres", e.user, e.socket.1);
    Scratch::new(Connection::from_url(&url, "MORM_SCRATCH_URL").unwrap()).unwrap()
}

fn manifest(meta: &'static ModelMeta) -> Manifest {
    Manifest::new(env!("CARGO_MANIFEST_DIR"), &[meta], &[])
}

/// Migrates `db` to `models` through the diff and the planner, each step
/// in one transaction, and returns the op names.
async fn migrate(db: &mut ScratchDb, models: &Schema) -> Vec<&'static str> {
    let live = db.read().await.unwrap();
    let up = plan(diff(&live, models));
    let client = db.session().client();
    for step in &up.steps {
        client.batch_execute("BEGIN").await.unwrap();
        for s in step.statements() {
            client
                .batch_execute(&s)
                .await
                .unwrap_or_else(|e| panic!("{s}: {e:?}"));
        }
        client.batch_execute("COMMIT").await.unwrap();
    }
    assert!(diff(&db.read().await.unwrap(), models).is_empty());
    up.ops().map(|op| op.name()).collect()
}

/// The SQLSTATE a direct write of `sql` fails with, or `None`.
async fn refused(client: &Client, sql: &str) -> Option<String> {
    client
        .batch_execute(sql)
        .await
        .err()
        .and_then(|e| e.code().map(|c| c.code().to_owned()))
}

async fn checks(client: &Client) -> Vec<String> {
    client
        .query(
            "SELECT conname::text FROM pg_constraint WHERE conrelid = 'morm_s30.doors'::regclass \
             AND contype = 'c' ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.get(0))
        .collect()
}

// A u16 field on an integer column: the migration from the models creates
// its range CHECK, and a direct SQL write outside 0 to 65535 is refused
// with 23514, while the edges go in.
// covers: T-0074
#[tokio::test]
async fn range_checks_reject_direct_sql_writes() {
    let scratch = scratch();
    let models = scratch
        .models_schema(&manifest(&DoorTwo::__MORM_META))
        .await
        .unwrap();
    let mut db = scratch.create().await.unwrap();
    let ops = migrate(&mut db, &models).await;
    assert!(ops.contains(&"create_table"), "{ops:?}");
    let client = db.session().client();
    assert!(
        checks(client)
            .await
            .contains(&"__CHK_doors_width_range__".to_owned())
    );
    let insert =
        |w: &str| format!("INSERT INTO {SCHEMA}.doors (width, state) VALUES ({w}, 'Open')");
    for bad in ["65536", "-1"] {
        assert_eq!(
            refused(client, &insert(bad)).await.as_deref(),
            Some("23514"),
            "{bad}"
        );
    }
    for good in ["0", "65535"] {
        assert_eq!(refused(client, &insert(good)).await, None, "{good}");
    }
    db.drop().await.unwrap();
    scratch.finish().await.unwrap();
}

// A TextEnum's CHECK: the migration creates it under its name, a direct
// write of another value is refused, and adding a variant, then removing
// it, replaces the CHECK through the constraint diff, each time refusing
// what the models don't list.
// covers: T-0183
#[tokio::test]
async fn a_text_enum_check_follows_its_variants() {
    let scratch = scratch();
    let two = scratch
        .models_schema(&manifest(&DoorTwo::__MORM_META))
        .await
        .unwrap();
    let three = scratch
        .models_schema(&manifest(&DoorThree::__MORM_META))
        .await
        .unwrap();
    let mut db = scratch.create().await.unwrap();
    migrate(&mut db, &two).await;
    let client = db.session().client();
    let name = "__CHK_doors_state_enum__".to_owned();
    assert!(checks(client).await.contains(&name));
    let insert = |s: &str| format!("INSERT INTO {SCHEMA}.doors (width, state) VALUES (1, '{s}')");
    assert_eq!(
        refused(client, &insert("Ajar")).await.as_deref(),
        Some("23514")
    );
    assert_eq!(refused(client, &insert("Shut")).await, None);

    let ops = migrate(&mut db, &three).await;
    assert_eq!(ops, ["drop_constraint", "add_constraint"]);
    let client = db.session().client();
    assert!(checks(client).await.contains(&name));
    assert_eq!(refused(client, &insert("Ajar")).await, None);
    assert_eq!(
        refused(client, &insert("Wide")).await.as_deref(),
        Some("23514")
    );

    client
        .batch_execute(&format!("DELETE FROM {SCHEMA}.doors WHERE state = 'Ajar'"))
        .await
        .unwrap();
    let ops = migrate(&mut db, &two).await;
    assert_eq!(ops, ["drop_constraint", "add_constraint"]);
    let client = db.session().client();
    assert_eq!(
        refused(client, &insert("Ajar")).await.as_deref(),
        Some("23514")
    );
    db.drop().await.unwrap();
    scratch.finish().await.unwrap();
}
