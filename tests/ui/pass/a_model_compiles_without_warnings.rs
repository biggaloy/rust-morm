// covers: R-0119, R-0218
//! A model in a crate that denies warnings and missing docs: nothing
//! `#[model]` generates trips either.
#![deny(warnings, missing_docs)]

use morm::model;
use morm_tests::models::{Int8, Text};

/// A product.
#[model(table = "products", ordering = "name", was = "items")]
pub struct Product {
    /// The key.
    #[col(pk, identity)]
    pub id: Int8,
    /// The name.
    #[col(sql = "varchar(255)", was = "title")]
    pub name: Text,
    /// A note.
    pub note: Option<Text>,
}

fn main() {
    let p = Product {
        name: "Lamp".into(),
        ..Default::default()
    };
    let _ = format!("{p:?}");
    let _ = serde_json::to_string(&p).unwrap();
    let _ = (Product::F.name, Product::new("x".into()));
}
