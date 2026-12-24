//! Step 28's fixture: models the app uses. Each doc comment and `was` hint
//! carries a marker, `MGRMARK`, that only the schema metadata holds, so a
//! search of the app's binary for it finds none of the metadata.

use morm::model;

/// Customers. MGRMARK-shop-customer
#[model(
    table = "customer",
    base = "common",
    was = "mgrmark_clients",
    extensions = "citext"
)]
pub struct Customer {
    /// Their name. MGRMARK-shop-name
    #[col(unique)]
    pub name: String,
    #[col(was = "mgrmark_mail")]
    pub email: Option<String>,
}

/// Orders. MGRMARK-shop-order
#[model(table = "order", schema = "shop", base = "common")]
pub struct Order {
    #[col(fk = Customer::id)]
    pub customer_id: i64,
    #[col(default = "0")]
    pub total: i32,
}

/// An `sql!` query's metadata, as `sql!` writes it, registered as `sql!`
/// registers it (R-0046).
pub const RECENT_ORDERS: morm::__private::meta::QueryMeta = morm::__private::meta::QueryMeta {
    text: "SELECT * FROM \"shop\".\"order\" WHERE \"customer_id\" = ($1::int8) AND total > ($2::int4) -- MGRMARK-shop-query",
    file: "tests/mgr/shop/src/lib.rs",
    line: 33,
    column: 5,
    params: &[
        morm::__private::meta::ParamMeta {
            number: 1,
            kind: morm::__private::meta::ParamKind::Field,
            cast: "int8",
            model: Some("Order"),
            column: Some("customer_id"),
            source: "${id: Order::F.customer_id}",
        },
        morm::__private::meta::ParamMeta {
            number: 2,
            kind: morm::__private::meta::ParamKind::Free,
            cast: "int4",
            model: None,
            column: None,
            source: "${min}",
        },
    ],
};

morm::__morm_register!(query RECENT_ORDERS);
