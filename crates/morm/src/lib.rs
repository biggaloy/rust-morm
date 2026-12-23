#![doc = include_str!("../README.md")]

// The shared traits, types and error enum every later step builds on, frozen in
// step 03 from contracts.md. Where a later step fills in behaviour, the entry
// point names that step and panics until then.

mod bases;
mod column;
mod conn;
mod connect;
pub mod convert;
mod decode;
mod error;
mod groups;
mod hold;
mod hooks;
mod infer;
mod model;
mod model_support;
mod param;
mod pool;
pub mod query;
mod rules;
mod schema_support;
mod sqltext;
mod stats;
#[cfg(feature = "tls")]
mod tls;
mod types;
mod values;

// So `::morm::..`, the paths #[model] writes, resolve in morm's own tests.
extern crate self as morm;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod model_types_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod schema_tests;

/// Generates everything a model needs at compile time from a plain struct: see
/// the `morm-macros` crate.
pub use morm_macros::model;

/// Makes a plain struct a reusable set of columns, which a model embeds with
/// `#[col(flatten)]`: see the `morm-macros` crate.
pub use morm_macros::columns;

/// Makes a plain struct a base, whose fields, indexes and `ordering` models
/// take as their own with `#[model(base = ..)]`: see the `morm-macros` crate.
pub use morm_macros::base;

pub use column::{Column, Key, UniqueKey, cap};
pub use conn::{
    Cache, Conn, ConnectOptions, Db, ExtraConn, Groups, Isolation, Once, Query, Retry, RowSink, Tx,
    TxOptions,
};
pub use error::{Error, FieldError, Result, SchemaFinding, ValidationErrors};
pub use groups::{Bits, GlobalGroup, GlobalGroups, GroupMask, Mask, MaskBits, Sudo};
pub use hold::{Held, HoldOptions, Notification};
pub use hooks::{Change, Changes, Committed, Condition, Hook, Hooks, Overrides, Target, Upserted};
pub use model::{DecodeSlot, Decoders, HasPk, Model, PkValue};
pub use param::{Fits, FitsList, List, Param, Params, Sql, SqlSite, SqlType};
pub use pool::ConnInfo;
pub use stats::{HoldStat, PoolStats};
pub use types::{Range, Timestamp, Uuid};
pub use values::{OrDefault, Patch, WriteOnly};

/// What macro-generated code uses. Not public API: it changes without notice.
#[doc(hidden)]
pub mod __private {
    pub use bytes;
    pub use morm_core::meta;
    pub use serde;
    pub use tokio_postgres;

    pub use crate::decode::{Decode, Elem, OutOfRange, Probe, Read, ReadFromSql, col, read_error};
    pub use crate::hooks::overrides;
    pub use crate::infer::{
        Check, CheckText, Fit, IntColumn, IntInfo, Kind, ListOf, NotNullable, NotRanged, Ranged,
        SqlColumn, TextColumn, check, check_text, checks, count_checks, fit, identity_column,
        max_text, min_text, own_column, shape_text,
    };
    pub use crate::model_support::{
        DefaultBool, DefaultForModel, DefaultForUnsent, DefaultLiteral, DefaultText, Digits,
        FlatColumn, FloatFit, Rounds, Wrapper, cast_rounds_as_column, default_kind_fits,
        int_default_fits, keeps_text, rounds_as_column, same_text, takes_decimal, takes_int,
    };
    pub use crate::pool::Pooled;
    pub use crate::rules::{
        BaseClean, CleanNow, Cleaned, FieldRules, RuleBound, RuleLen, RuleText, Ruled, Rules,
        bound_takes_decimal, bound_takes_int, check as check_rules, check_field, clean_field,
        put_back,
    };
    pub use crate::schema_support::{
        BaseField, BaseFk, ColumnSql, Fitted, column_sql, fit_all, fitted, no_shared_name,
        same_column_type, same_str, uuid_v7,
    };
    pub use crate::sqltext::{cast_sep, join, join_len, utf8};

    /// The built-in bases, by the names `base = ".."` takes.
    pub mod bases {
        pub use crate::bases::{Common, CommonUuid, PkOnly, PkUuidOnly};
    }

    /// A driver error reading a row, as `#[model]`'s `from_row` returns it.
    pub fn pg_error(e: tokio_postgres::Error) -> crate::Error {
        crate::Error::Postgres(Box::new(e))
    }
}

/// Holds a model's schema metadata, which `#[model]` writes inside it: kept
/// only when morm is built with `--cfg morm_mgr`, as `morm-mgr` builds it, so
/// an app carries none (R-0223, proof 10). Not public API.
#[cfg(any(morm_mgr, test))]
#[doc(hidden)]
#[macro_export]
macro_rules! __model_meta {
    ($($item:tt)*) => { $($item)* };
}

/// Holds a model's schema metadata, which `#[model]` writes inside it: kept
/// only when morm is built with `--cfg morm_mgr`, as `morm-mgr` builds it, so
/// an app carries none (R-0223, proof 10). Not public API.
#[cfg(not(any(morm_mgr, test)))]
#[doc(hidden)]
#[macro_export]
macro_rules! __model_meta {
    ($($item:tt)*) => {};
}
