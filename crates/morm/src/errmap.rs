//! Typed error mapping (R-0434, R-0208): every statement's error goes through
//! [`map`], which `__private::pg_error` calls, so a caller matches on
//! `Error::Unique` or `Error::Deadlock` instead of reading SQLSTATEs.
//!
//! Each error is recognised by its SQLSTATE and the fields Postgres sends
//! beside it (the constraint, the column), never by its message, which
//! `lc_messages` translates. An error no variant names stays
//! `Error::Postgres`, as the stale-session machine's signals do.

use std::borrow::Cow;

use tokio_postgres::error::SqlState;

use crate::Error;

/// A driver error as morm's: one of morm's own errors an encoder or decoder
/// returned comes back as itself; a lost connection is `ConnectionLost`; a
/// server error with a SQLSTATE a variant names is that variant; anything
/// else is `Error::Postgres`.
pub(crate) fn map(e: tokio_postgres::Error) -> Error {
    if let Some(own) = crate::pg_types::own_error(&e) {
        return own;
    }
    if e.is_closed() {
        return Error::ConnectionLost {
            recovery_conflict: false,
        };
    }
    let Some(db) = e.as_db_error() else {
        return Error::Postgres(Box::new(e));
    };
    let code = db.code();
    let constraint = || db.constraint().unwrap_or_default().to_owned();
    if *code == SqlState::UNIQUE_VIOLATION {
        Error::Unique {
            constraint: constraint(),
            field: None,
        }
    } else if *code == SqlState::FOREIGN_KEY_VIOLATION {
        Error::ForeignKey {
            constraint: constraint(),
        }
    } else if *code == SqlState::NOT_NULL_VIOLATION {
        Error::NotNull {
            column: db.column().unwrap_or_default().to_owned(),
        }
    } else if *code == SqlState::CHECK_VIOLATION {
        Error::Check {
            constraint: constraint(),
        }
    } else if *code == SqlState::T_R_SERIALIZATION_FAILURE {
        Error::Serialization
    } else if *code == SqlState::T_R_DEADLOCK_DETECTED {
        Error::Deadlock
    } else if *code == SqlState::LOCK_NOT_AVAILABLE {
        Error::LockTimeout
    } else if code.code() == "25P04" {
        // transaction_timeout, Postgres 17 and later.
        Error::TransactionTimeout
    } else if *code == SqlState::IN_FAILED_SQL_TRANSACTION {
        Error::TransactionAborted
    } else if *code == SqlState::READ_ONLY_SQL_TRANSACTION {
        Error::ReadOnly
    } else if *code == SqlState::NUMERIC_VALUE_OUT_OF_RANGE {
        Error::OutOfRange { field: None }
    } else if *code == SqlState::CHARACTER_NOT_IN_REPERTOIRE
        || *code == SqlState::UNTRANSLATABLE_CHARACTER
    {
        // A NUL byte in text (R-0208): Postgres refuses it, so morm doesn't
        // scan every string for one.
        Error::InvalidText { field: None }
    } else {
        Error::Postgres(Box::new(e))
    }
}

/// The prefix of a unique index an online swap builds beside the one it
/// replaces (steps 39, 52 and 60).
pub(crate) const SHADOW: &str = "_morm_new_";

/// The field a unique index maps to, from the model's unique indexes, each
/// `(index name, field)`: the index itself, or the shadow an online swap
/// builds beside it, `_morm_new_<name>` through the 63-byte name function,
/// on which a write can collide alone while a swap changes a column, or while
/// step 39 rebuilds an index concurrently after a type change (R-0434).
pub fn unique_field(
    constraint: &str,
    uniques: &[(&'static str, &'static str)],
) -> Option<&'static str> {
    if let Some(&(_, field)) = uniques.iter().find(|(name, _)| *name == constraint) {
        return Some(field);
    }
    // A shadow's name starts with the prefix, whether it fits whole or is
    // shortened with a hash, which keeps its first bytes.
    if !constraint.starts_with(SHADOW) {
        return None;
    }
    uniques.iter().find_map(|&(name, field)| {
        let full = format!("{SHADOW}{name}");
        let shadow: Cow<'_, str> = morm_core::names::fit_name(&full);
        (shadow == constraint).then_some(field)
    })
}

/// `Error::Unique` with its field filled in from the model's unique indexes,
/// as [`unique_field`] maps them; any other error as it is.
pub fn with_unique_field(e: Error, uniques: &[(&'static str, &'static str)]) -> Error {
    match e {
        Error::Unique {
            constraint,
            field: None,
        } => {
            let field = unique_field(&constraint, uniques);
            Error::Unique { constraint, field }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0434
    #[test]
    fn a_shadow_unique_index_maps_to_the_field_its_index_maps() {
        let uniques = [
            ("__UNQ_users_email", "email"),
            (
                "__UNQ_a_table_with_a_rather_long_name_and_columns_several_more",
                "handle",
            ),
        ];
        assert_eq!(unique_field("__UNQ_users_email", &uniques), Some("email"));
        assert_eq!(
            unique_field("_morm_new___UNQ_users_email", &uniques),
            Some("email")
        );
        // A name the 63-byte function shortens with a hash.
        let long = morm_core::names::fit_name(
            "_morm_new___UNQ_a_table_with_a_rather_long_name_and_columns_several_more",
        )
        .into_owned();
        assert!(long.len() <= 63, "{long}");
        assert_ne!(
            long,
            "_morm_new___UNQ_a_table_with_a_rather_long_name_and_columns_several_more"
        );
        assert_eq!(unique_field(&long, &uniques), Some("handle"));
        assert_eq!(unique_field("_morm_new_other", &uniques), None);
        assert_eq!(unique_field("someone_elses", &uniques), None);
        let e = with_unique_field(
            Error::Unique {
                constraint: "_morm_new___UNQ_users_email".into(),
                field: None,
            },
            &uniques,
        );
        assert!(
            matches!(
                e,
                Error::Unique {
                    field: Some("email"),
                    ..
                }
            ),
            "{e:?}"
        );
        assert!(matches!(
            with_unique_field(Error::Deadlock, &uniques),
            Error::Deadlock
        ));
    }
}
