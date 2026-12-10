// covers: R-0169, T-0336, R-0216, R-0183, R-0185
//! One `#[morm::columns]` set, from another crate, flattened twice into one
//! model and once into another: the embeddings' columns are prefixed with
//! their fields' names, so they don't collide, and each column in `F` is its
//! own type. A set written in this crate, in a module, works too.
#![deny(warnings, missing_docs)]

use morm::{Column, Model, model};
use morm_tests::models::{Address, Int8, Text};

mod parts {
    use morm_tests::models::Text;

    /// A dimension set, written in this crate.
    #[morm::columns]
    pub struct Size {
        /// The width.
        pub width: Text,
        /// The height.
        pub height: Option<Text>,
    }

    /// A set no model flattens: nothing it generates goes unused.
    #[morm::columns]
    pub struct Spare {
        /// A note.
        pub note: Text,
    }
}

/// An order with two addresses.
#[model(table = "orders")]
pub struct Order {
    /// The key.
    #[col(pk)]
    pub id: Int8,
    /// Where it goes.
    #[col(flatten)]
    pub shipping: Address,
    /// Who pays.
    #[col(flatten)]
    pub billing: morm_tests::models::Address,
    /// Its size.
    #[col(flatten)]
    pub size: parts::Size,
}

/// A warehouse with one.
#[model]
pub struct Warehouse {
    /// The key.
    #[col(pk)]
    pub id: Int8,
    /// Where it is.
    #[col(flatten)]
    pub at: Address,
}

/// A depot whose address columns keep an older prefix, `site`, and were
/// `place` before that: `name` and `was` beside `flatten`.
#[model]
pub struct Depot {
    /// The key.
    #[col(pk)]
    pub id: Int8,
    /// Where it is.
    #[col(flatten, name = "site", was = "place")]
    pub at: Address,
}

fn same<C>(_: C, _: C) {}

fn main() {
    let names = [
        Order::F.shipping.city.name(),
        Order::F.billing.city.name(),
        Order::F.size.width.name(),
        Warehouse::F.at.city.name(),
    ];
    assert_eq!(
        names,
        ["shipping_city", "billing_city", "size_width", "at_city"]
    );
    assert_eq!(Depot::F.at.code.name(), "site_zip");
    assert!(<Depot as Model>::SELECT.contains("\"site_city\", \"site_zip\", \"site_floor\""));
    assert!(<Order as Model>::SELECT.contains("\"shipping_zip\", \"shipping_floor\", \"billing_city\""));
    // One column's type is its own: shipping's city isn't billing's.
    let city: Column<Order, Text, _> = Order::F.shipping.city;
    same(city, Order::F.shipping.city);
    let o = Order::new(
        Int8(1),
        Address {
            city: "Oslo".into(),
            code: None,
            floor: Int8(1),
        },
        Address {
            city: "Bergen".into(),
            code: None,
            floor: Int8(2),
        },
        parts::Size {
            width: "2".into(),
            height: None,
        },
    );
    let _ = format!("{o:?}");
    let _ = parts::Spare { note: "x".into() }.note;
    let json = serde_json::to_string(&o).unwrap();
    assert!(json.contains("\"billing\":{\"city\":\"Bergen\""), "{json}");
}
