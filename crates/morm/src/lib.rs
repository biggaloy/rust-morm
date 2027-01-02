#![doc = include_str!("../README.md")]

// The shared traits, types and error enum every later step builds on, frozen in
// step 03 from contracts.md. Where a later step fills in behaviour, the entry
// point names that step and panics until then.

mod bases;
#[cfg(feature = "chrono")]
mod chrono_types;
mod column;
mod conn;
mod connect;
pub mod convert;
mod decode;
mod encode;
mod errmap;
mod error;
mod exec;
mod groups;
mod hold;
mod hooks;
mod infer;
mod lookup;
mod mgr;
mod model;
mod model_support;
mod numeric;
mod param;
mod pg_types;
mod places;
mod pool;
pub mod query;
mod reads;
mod rules;
mod schema_support;
mod shapes;
mod sqltext;
mod stale;
mod stats;
mod text_time;
#[cfg(feature = "time")]
mod time_types;
#[cfg(feature = "tls")]
mod tls;
mod types;
mod values;
mod wire;

// So `::morm::..`, the paths #[model] writes, resolve in morm's own tests.
extern crate self as morm;

#[cfg(test)]
mod model_tests;
#[cfg(all(test, feature = "uuid"))]
mod model_types_tests;
#[cfg(test)]
mod pg_types_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod views_tests;
// Its models use the UUID bases, which need the `uuid` feature.
#[cfg(all(test, feature = "uuid"))]
mod schema_tests;
// Its timestamps are chrono's with the `chrono` feature, else `time`'s.
#[cfg(all(
    test,
    feature = "uuid",
    feature = "decimal",
    any(feature = "chrono", feature = "time")
))]
mod types_tests;

/// Generates everything a model needs at compile time from a plain struct: see
/// the `morm-macros` crate.
pub use morm_macros::model;

/// Makes a plain struct a reusable set of columns, which a model embeds with
/// `#[col(flatten)]`: see the `morm-macros` crate.
pub use morm_macros::columns;

/// Makes a plain struct a base, whose fields, indexes and `ordering` models
/// take as their own with `#[model(base = ..)]`: see the `morm-macros` crate.
pub use morm_macros::base;

/// Declares a view of a model, below `#[model]` on the model's struct: see
/// the `morm-macros` crate.
pub use morm_macros::view;
#[doc(inline)]
pub use morm_macros::{PgComposite, PgDomain, PgEnum, TextEnum};

/// Declares the app's global groups, once per app: `morm::groups!(admin,
/// staff);` emits the constant `G`, one field per group, and the app's mask
/// type, `Mask`: see the `morm-macros` crate.
pub use morm_macros::groups;

pub use column::{Column, Key, UniqueKey, cap};
pub use conn::{
    Cache, Conn, ConnectOptions, Db, ExtraConn, Groups, Isolation, Once, Query, Retry, RowSink, Tx,
    TxOptions,
};
pub use error::{Error, FieldError, Result, SchemaFinding, ValidationErrors};
pub use groups::{Bits, GlobalGroup, GlobalGroups, GroupMask, Mask, MaskBits, Sudo, UnknownGroup};
pub use hold::{Held, HoldOptions, Notification};
pub use hooks::{Change, Changes, Committed, Condition, Hook, Hooks, Overrides, Target, Upserted};
pub use model::{DecodeSlot, Decoders, HasPk, Model, PkValue};
pub use numeric::{Numeric, ParseNumericError};
pub use param::{Fits, FitsList, List, Param, Params, Sql, SqlSite, SqlType};
pub use pool::ConnInfo;
pub use reads::{
    Alias, All, ByList, Cols, ColumnSet, Every, Filter, GetBy, Limited, Refs, SortColumns,
    Unlimited, quote_ident,
};
/// `rust_decimal`'s `Decimal`, for `numeric` columns: up to 28 significant digits,
/// 16 bytes, no heap, read and written exactly (R-0420, R-0423).
#[cfg(feature = "decimal")]
pub use rust_decimal::Decimal;
pub use stats::{HoldStat, PoolStats};
/// A row as Postgres sent it, its columns read on demand: what
/// `fetch_raw()` returns (R-0397).
pub use tokio_postgres::Row;
#[cfg(feature = "uuid")]
pub use types::Uuid;
pub use types::{Range, Timestamp};
pub use values::{OrDefault, Patch, WriteOnly};

/// What macro-generated code uses. Not public API: it changes without notice.
#[doc(hidden)]
pub mod __private {
    pub use bytes;
    // morm-mgr's registration (R-0046): only in its build.
    #[cfg(morm_mgr)]
    pub use inventory;
    pub use morm_core::meta;
    pub use serde;
    pub use tokio_postgres;

    // Step 15's reads: the traits #[model] and #[view] implement, the
    // statement's choice of decoders, and the parts a read is built from.
    pub use crate::reads::{
        Any_, Args, Borrowed, By, Choice, ColumnOf, ColumnRead, Key, Limit, Listable, ModelRead,
        ModelReadNamed, Part, Q, QUnchecked, Qc, Reader, Reads, RefShape, Shape, Then, W, counters,
        decoders_of,
    };

    /// What a connection's read at open found, as `Db::__opens()` reports
    /// it: `<n>`, the comment row's `xmin` and `C`.
    pub type Under = (u64, Option<u32>, u64);

    pub use crate::lookup::lookup_type;
    pub use crate::pool::C2Pause;

    /// Sets row C2's pause on `db`'s pool, for morm's tests: from then on
    /// each C2 call stops after giving its connection back and before its
    /// second checkout until the test releases it (T-0306, review 1's S14-9).
    pub fn pause_second_checkout(db: &crate::Db) -> std::sync::Arc<C2Pause> {
        db.pool.c2_pause()
    }

    /// Takes a connection of `db`'s pool and checks out again as row C2
    /// does, for morm's tests: a test can drop it while that opens another
    /// (R-1246).
    pub async fn checkout_again(db: &crate::Db) -> crate::Result<()> {
        crate::exec::Hand::checkout_again(&mut db.pool.checkout().await?).await
    }

    /// Sets a pause on `db`'s pool before each replacement opens the
    /// momentary extra beside the old connection, for morm's tests: the call
    /// stops there until the test releases it, so a test can drop it during
    /// the extra's open (R-0981, review 2's S14-16).
    pub fn pause_extra_open(db: &crate::Db) -> std::sync::Arc<C2Pause> {
        db.pool.extra_pause()
    }

    pub use crate::stale::StaleClock;

    /// The clock `db`'s pool times its `stale_cooldown` windows, epoch and
    /// entries by, for morm's tests to stop and move: a test stops it
    /// so what must happen inside a window does, however slow the machine
    /// (T-0306).
    pub fn stale_clock(db: &crate::Db) -> std::sync::Arc<StaleClock> {
        db.pool.stale_clock()
    }

    /// Takes the momentary extra against the process's connection budget on
    /// `db`'s server, as a replacement's step does, for morm's tests: whether
    /// there was room. [`give_extra`] gives it back (R-0981, review 1's
    /// S14-7).
    pub fn take_extra(db: &crate::Db) -> bool {
        db.pool.take_extra()
    }

    /// Gives back an extra [`take_extra`] took.
    pub fn give_extra(db: &crate::Db) {
        db.pool.give_extra();
    }

    pub use crate::decode::{
        Decode, Decodes, Elem, OutOfRange, Probe, Read, ReadAs, ReadFromSql, col, read_error,
    };
    pub use crate::groups::{
        IsGlobal, MaskOps, ModelGroups, NotGlobal, ScopedNameFree, TakesGlobal, field_open,
        mask_from_names, scoped_name_free,
    };
    pub use crate::hooks::overrides;
    pub use crate::infer::{
        Check, CheckText, Fit, IntColumn, IntInfo, Kind, ListOf, NotDecimal, NotDomain,
        NotNullable, NotRanged, NotTextEnum, Ranged, SqlColumn, TextColumn, carries, check,
        check_text, checks, count_checks, enum_text, fit, identity_column, int_on_uuid, max_text,
        min_text, own_column, shape_text,
    };
    pub use crate::mgr::mgr_main;
    #[cfg(morm_mgr)]
    pub use crate::mgr::{Registered, manifest};
    pub use crate::model_support::{
        DefaultBool, DefaultForModel, DefaultForUnsent, DefaultLiteral, DefaultText, Digits,
        FlatColumn, FloatFit, Rounds, Wrapper, cast_rounds_as_column, default_kind_fits,
        int_default_fits, keeps_text, rounds_as_column, same_text, takes_decimal, takes_int,
    };
    pub use crate::numeric::DecimalError;
    pub use crate::pg_types::{
        DomainBase, DomainList, EnumLabels, NotPgDomain, RecordReader, RecordWriter, TextEnumCheck,
        TextValue, domain_base_unknown, domain_read_as, domain_read_as_list, get_label,
        list_refused, put_label, read_record, refused_carrier, text_value, utf8 as text_utf8,
    };
    pub use crate::pool::Pooled;
    pub use crate::rules::{
        BaseClean, CleanNow, Cleaned, FieldRules, NotScaled, RuleBound, RuleLen, RuleText, Ruled,
        Rules, bound_takes_decimal, bound_takes_int, check as check_rules, check_field,
        clean_field, put_back,
    };
    #[cfg(feature = "uuid")]
    pub use crate::schema_support::uuid_v7;
    pub use crate::schema_support::{
        BaseField, BaseFk, ColumnSql, Fitted, column_sql, fit_all, fitted, no_shared_name,
        same_column_type, same_str,
    };
    pub use crate::shapes::{BUILT, BuiltSql, push_tag};
    pub use crate::sqltext::{cast_sep, join, join_len, utf8};
    pub use crate::values::{
        Body, DeserializeProbe, FieldSeed, NoDeserialize, NotNullOption, PlainBody, PlainSeed,
        Redacted, RedactedPatch, SecretSeed, SetPatch, SetPatchSeed, missing_field,
    };
    #[cfg(feature = "decimal")]
    pub use crate::values::{ExactDecimal, ExactSeed, ExactShape, bypasses_exact};
    pub use morm_core::scan::{ScanError, scan_fragment};

    /// The built-in bases, by the names `base = ".."` takes.
    pub mod bases {
        pub use crate::bases::{Common, CommonUuid, PkOnly, PkUuidOnly};
    }

    /// A driver error as morm's typed error, as every statement's error and
    /// `#[model]`'s `from_row` map it (R-0434): one of morm's own errors an
    /// encoder or decoder returned comes back as itself, such as
    /// `Error::UnknownEnumValue` (R-0979); a lost connection is
    /// `ConnectionLost`; a SQLSTATE a variant names, that variant, such as
    /// `Error::Unique` for `23505` or `Error::InvalidText` for a NUL byte in
    /// text (R-0208); anything else `Error::Postgres`.
    pub fn pg_error(e: tokio_postgres::Error) -> crate::Error {
        crate::errmap::map(e)
    }

    pub use crate::errmap::{Uniques, unique_field, with_unique_field};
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
