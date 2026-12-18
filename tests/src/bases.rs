//! Step 06's bases, as a library crate writes them, for `tests/schema.rs` to
//! use from another crate (R-0141, proof 2): the field types here resolve
//! where they're written, so a model that uses the base needs none of these
//! imports.

use morm::{Timestamp, Uuid};

/// What R-0139's `Tenanted` names, in a module of its own, so neither the
/// base's module nor a model using the base from another crate has it in
/// scope unless it imports it.
pub mod parents {
    /// A tenant, with a UUIDv7 key.
    #[morm::model(table = "s06_tenants", schema = "morm_s06b", base = "pk_uuid_only")]
    pub struct Tenant {
        pub name: String,
    }

    /// A postal address, flattened into the base below.
    #[morm::columns]
    pub struct Postal {
        pub city: String,
        #[col(sql = "varchar(10)")]
        pub zip: String,
    }
}

use parents::{Postal, Tenant};

/// R-0139's `Tenanted`: a foreign key and a flattened set, resolved here,
/// where the base is written (S6-1, S6-6).
#[morm::base(base = "common_uuid")]
pub struct Tenanted {
    #[col(fk = Tenant::id, index)]
    pub tenant_id: Uuid,
    pub created_by: Option<Uuid>,
    #[col(flatten)]
    pub postal: Postal,
}

/// A base extending a built-in base, carrying an index and an ordering.
#[morm::base(
    base = "common_uuid",
    indexes(index(cols = "owner_id, created_at")),
    ordering = "-created_at"
)]
pub struct Owned {
    /// Who owns the row.
    #[col(index)]
    pub owner_id: Uuid,
    /// A key unique across the table, an upsert target.
    #[col(unique)]
    pub code: String,
    pub archived_at: Option<Timestamp>,
}
