//! Code shared by the morm crates.
//!
//! Nothing here depends on an async runtime or a database driver, so
//! `morm-macros`, `morm-migrate` and `morm-admin` can use it as well as `morm`.
//!
//! These are the crates' shared internals, not an API for apps: an app
//! connects through `morm::Db`, and its config is `morm.toml` and the
//! environment, which `morm`, `morm-migrate` and `morm-admin` all load through
//! [`config`]. So nothing here has a "use this when" line in the README.
//! The items are frozen in step 03. Where a later step fills in behaviour, the
//! function names that step and panics until then.

pub mod budget;
pub mod cast;
pub mod config;
#[doc(hidden)]
pub mod json;
pub mod manifest;
pub mod meta;
pub mod names;
pub mod scan;
pub mod warn;

pub use meta::{
    ColumnMeta, ConstraintKind, ConstraintMeta, IndexMeta, ModelMeta, ParamKind, ParamMeta,
    QueryMeta,
};
