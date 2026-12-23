// covers: R-0139, R-0140, R-0141, R-0144, R-0167, R-0221
// What a base's fields name resolves where the base is written, so a model
// in another module that imports none of it compiles: R-0139's `Tenanted`,
// with a foreign key to `Tenant`, and a base that flattens a column set,
// extended by another base (S6-1, S6-6). Foreign keys compare the columns'
// SQL types (S6-2): `i32` on `bigint` to an `i64` key and `u128` on `uuid`
// to a `Uuid` key compile. Every primary key, one column or several, is
// `UK.pkey`.
use morm::UniqueKey;

mod parents {
    #[morm::model(base = "pk_uuid_only")]
    pub struct Tenant {
        pub name: String,
    }

    #[morm::model]
    pub struct Account {
        #[col(pk)]
        pub id: i64,
    }

    #[morm::columns]
    pub struct Address {
        pub city: String,
        #[col(sql = "varchar(10)")]
        pub zip: String,
    }
}

mod bases {
    use super::parents::{Address, Tenant};
    use morm::Uuid;

    #[morm::base(base = "common_uuid")]
    pub struct Tenanted {
        #[col(fk = Tenant::id, index)]
        pub tenant_id: Uuid,
        pub created_by: Option<Uuid>,
    }

    #[morm::base(base = Tenanted)]
    pub struct Shipped {
        #[col(flatten)]
        pub shipping: Address,
    }
}

mod models {
    #[morm::model(table = "invoices", base = super::bases::Tenanted)]
    pub struct Invoice {
        pub total: i64,
    }

    #[morm::model(table = "shipments", base = super::bases::Shipped)]
    pub struct Shipment {
        #[col(flatten)]
        pub billing: crate::parents::Address,
    }

    #[morm::model]
    pub struct Typed {
        #[col(pk)]
        pub id: i64,
        #[col(fk = crate::parents::Account::id, sql = "bigint")]
        pub account: i32,
        #[col(fk = crate::parents::Tenant::id, sql = "uuid")]
        pub tenant: u128,
    }

    #[morm::model]
    pub struct Pair {
        #[col(pk)]
        pub a: i64,
        #[col(pk)]
        pub b: i64,
    }
}

fn conflict<M, K: UniqueKey<M>>(_: K) -> &'static str {
    K::CONFLICT
}

fn main() {
    use models::{Invoice, Pair, Shipment};
    let invoice = Invoice::default();
    let _ = (invoice.id, invoice.tenant_id, invoice.created_by, invoice.total);
    let s = Shipment::default();
    let _ = (s.shipping.city, s.shipping.zip, s.billing.city, s.tenant_id);
    assert_eq!(Shipment::F.shipping.city.name(), "shipping_city");
    assert_eq!(conflict(Invoice::UK.pkey), "(\"id\")");
    assert_eq!(conflict(Pair::UK.pkey), "(\"a\", \"b\")");
}
