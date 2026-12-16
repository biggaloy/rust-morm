//! The name function: morm's `__UNQ_`, `__IDX_`, `__FK_` and `__CHK_` names, shortened
//! with a hash at Postgres's 63-byte limit. `#[model]` and the migration engine
//! both call it, so a name comes out the same wherever it's worked out.

use std::borrow::Cow;

/// Postgres's limit on an identifier, in bytes.
pub const MAX_NAME_BYTES: usize = 63;

/// What a generated name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NameKind {
    /// A unique constraint, `__UNQ_`.
    Unique,
    /// An index, `__IDX_`.
    Index,
    /// A foreign key, `__FK_`.
    ForeignKey,
    /// A check constraint, `__CHK_` (R-0326).
    Check,
}

/// `name` itself when it fits in 63 bytes, or else its 63-byte shortened form.
#[expect(unused_variables, reason = "step 06 implements it")]
pub fn fit_name(name: &str) -> Cow<'_, str> {
    unimplemented!("step 06")
}

/// The generated name of a `kind` object on `table` over `columns`, within the
/// 63-byte limit.
#[expect(unused_variables, reason = "step 06 implements it")]
pub fn object_name(table: &str, kind: NameKind, columns: &[&str]) -> String {
    unimplemented!("step 06")
}
