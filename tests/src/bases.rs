//! Step 06's bases, as a library crate writes them, for `tests/schema.rs` to
//! use from another crate (R-0141, proof 2): the field types here resolve
//! where they're written, so a model that uses the base needs none of these
//! imports.

use morm::{Timestamp, Uuid};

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
