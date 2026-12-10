#![doc = include_str!("../README.md")]

// The shared traits, types and error enum every later step builds on, frozen in
// step 03 from contracts.md. Where a later step fills in behaviour, the entry
// point names that step and panics until then.

mod column;
mod conn;
mod connect;
pub mod convert;
mod error;
mod groups;
mod hooks;
mod model;
mod param;
pub mod query;
mod stats;
#[cfg(feature = "tls")]
mod tls;
mod types;
mod values;

pub use column::{Column, Key, UniqueKey, cap};
pub use conn::{
    Cache, Conn, ConnectOptions, Db, ExtraConn, Groups, Held, HoldOptions, Isolation, Once, Query,
    Retry, RowSink, Tx, TxOptions,
};
pub use error::{Error, FieldError, Result, SchemaFinding, ValidationErrors};
pub use groups::{Bits, GlobalGroup, GlobalGroups, GroupMask, Mask, MaskBits, Sudo};
pub use hooks::{Change, Changes, Committed, Condition, Hook, Hooks, Overrides, Target, Upserted};
pub use model::{DecodeSlot, Decoders, HasPk, Model, PkValue};
pub use param::{Fits, FitsList, List, Param, Params, Sql, SqlSite, SqlType};
pub use stats::{HoldStat, PoolStats};
pub use types::{Range, Timestamp, Uuid};
pub use values::{OrDefault, Patch, WriteOnly};

/// What macro-generated code uses. Not public API: it changes without notice.
#[doc(hidden)]
pub mod __private {
    pub use bytes;
    pub use tokio_postgres;

    pub use crate::hooks::overrides;
}
