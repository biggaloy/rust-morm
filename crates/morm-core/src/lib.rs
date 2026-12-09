//! Code shared by the morm crates.
//!
//! Nothing here depends on an async runtime or a database driver, so
//! `morm-macros`, `morm-migrate` and `morm-admin` can use it as well as `morm`.
//! The items are frozen in step 03. Where a later step fills in behaviour, the
//! function names that step and panics until then.

pub mod budget;
pub mod cast;
pub mod config;
pub mod meta;
pub mod names;
pub mod scan;
pub mod warn;

pub use meta::{ColumnMeta, ConstraintKind, ConstraintMeta, IndexMeta, ModelMeta};
