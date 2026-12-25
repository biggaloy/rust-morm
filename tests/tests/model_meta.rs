//! R-0223 from outside morm: a crate built with `--cfg morm_mgr`, as
//! `morm-mgr` is, reads a model's schema metadata, which an app's build
//! doesn't carry (`ui/fail/model_metadata_only_in_morm_mgr.rs`). `ci.yml`
//! runs it with `RUSTFLAGS="--cfg morm_mgr"` and the `mgr` feature, and
//! fails unless the test ran; without the flag (clippy's `--all-features`
//! build) the file is empty.
#![cfg(morm_mgr)]

use morm_tests::models::{Parcel, Purchase, Shipment};

// covers: R-0223, R-0263, R-0427
#[test]
fn morm_mgr_reads_the_metadata_of_a_model_in_another_crate() {
    let meta = Purchase::__MORM_META;
    assert_eq!((meta.rust_name, meta.table), ("Purchase", "order"));
    assert_eq!(meta.was, ["orders"]);
    assert_eq!(meta.primary_key, ["id"]);
    let names: Vec<_> = meta.columns.iter().map(|c| c.name).collect();
    // Stored columns only: not the computed `twice`; the deprecated `old`
    // stays until a migration drops it.
    assert_eq!(
        names,
        ["id", "type", "no", "note", "tag", "next", "stamp", "old"]
    );
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(col("type").sql_type, "varchar(20)");
    assert_eq!(col("type").was, ["kind"]);
    assert_eq!(col("no").sql_type, "int8");
    assert!(col("note").nullable && !col("tag").nullable);
    assert!(col("id").identity);
    assert_eq!(col("next").generated, Some("\"no\" + 1"));
    // A flattened set's columns, prefixed, with the Rust path to each.
    let meta = Parcel::__MORM_META;
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(col("billing_zip").field, "billing.code");
    assert_eq!(col("billing_zip").sql_type, "varchar(10)");
    assert_eq!(col("billing_zip").was, ["billing_postcode"]);
    assert!(col("billing_zip").nullable);
    assert_eq!(col("shipping_city").comment, Some("The city."));
    assert_eq!(col("shipping_floor").default, Some("1"));
    // A prefix of its own and the one it had (S4-14): each column's old
    // names are its name and its set's `was` under the old prefix, and its
    // set's `was` under the new one.
    let meta = Shipment::__MORM_META;
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(col("dest_city").field, "to.city");
    assert_eq!(col("dest_city").was, ["shipping_city"]);
    assert_eq!(
        col("dest_zip").was,
        ["dest_postcode", "shipping_postcode", "shipping_zip"]
    );
    // `#[col(secret)]` and a `Decimal` field, in a list or an `Option`
    // too, are flagged; a `morm::Numeric` isn't (R-0263, R-0427).
    let meta = Account::__MORM_META;
    let col = |n: &str| *meta.columns.iter().find(|c| c.name == n).unwrap();
    assert!(col("password_hash").secret && !col("id").secret);
    assert!(col("balance").decimal && col("history").decimal);
    assert!(!col("exact").decimal && !col("id").decimal && !col("password_hash").decimal);
}

/// A model with a secret and `Decimal` fields, whose flags `lint` reads.
#[morm::model(table = "account")]
pub struct Account {
    #[col(pk)]
    pub id: i64,
    #[col(secret)]
    pub password_hash: String,
    #[col(sql = "numeric")]
    pub balance: morm::Decimal,
    #[col(sql = "numeric(20,4)[]")]
    pub history: Option<Vec<morm::Decimal>>,
    #[col(sql = "numeric")]
    pub exact: morm::Numeric,
}

/// A model with an enum field, whose type gives its labels.
#[morm::model(table = "ticket")]
pub struct Ticket {
    pub state: morm_tests::contracts::State,
    pub states: Vec<morm_tests::contracts::State>,
    pub note: Option<String>,
}

// Every model registers itself, in any crate, with no list to maintain:
// this test crate's own and those of the library it uses. An enum column
// carries its labels into the manifest.
// covers: R-0046
#[test]
fn every_model_registers_itself_with_its_enum_labels() {
    let manifest = morm::__private::manifest(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(manifest.mgr_dir, env!("CARGO_MANIFEST_DIR"));
    let tables: Vec<_> = manifest
        .models
        .iter()
        .map(|m| m.rust_name.as_str())
        .collect();
    for name in ["Ticket", "Purchase", "Parcel", "Shipment"] {
        assert!(tables.contains(&name), "{name} isn't in {tables:?}");
    }
    let ticket = manifest
        .models
        .iter()
        .find(|m| m.table == "ticket")
        .unwrap();
    let labels = |n: &str| &ticket.columns.iter().find(|c| c.name == n).unwrap().labels;
    assert_eq!(labels("state"), &["new", "paid"]);
    assert_eq!(labels("states"), &["new", "paid"]);
    assert!(labels("note").is_empty());
    assert_eq!(Ticket::__MORM_META.columns[0].labels, ["new", "paid"]);
}
