//! The error enum every morm call returns.

use std::borrow::Cow;
use std::fmt;

/// The result of every morm call.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything a morm call can fail with.
///
/// The enum is `#[non_exhaustive]`: a `match` needs a `_` arm, so a later
/// version can add a variant without breaking your code. Each variant's fields
/// are fixed, so code generated in your crate, such as an enum's decoder, can
/// build the variant it needs.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A unique constraint refused the row (`23505`).
    Unique {
        /// The constraint the server named.
        constraint: String,
        /// The model's field the constraint covers, when it's one field morm
        /// knows.
        field: Option<&'static str>,
    },
    /// A foreign key refused the change (`23503`).
    ForeignKey {
        /// The constraint the server named.
        constraint: String,
    },
    /// A `NOT NULL` column was given no value (`23502`).
    NotNull {
        /// The column the server named.
        column: String,
    },
    /// A check constraint refused the row (`23514`).
    Check {
        /// The constraint the server named.
        constraint: String,
    },
    /// A serialization failure (`40001`), or a recovery conflict on a hot
    /// standby that ended the connection inside a transaction, before
    /// `COMMIT`. `.retry(n)` retries it.
    Serialization,
    /// A deadlock was detected (`40P01`).
    Deadlock,
    /// A lock wasn't granted within `lock_timeout` (`55P03`).
    LockTimeout,
    /// The transaction ran past `transaction_timeout`.
    TransactionTimeout,
    /// The transaction had already failed, so the statement wasn't run
    /// (`25P02`).
    TransactionAborted,
    /// The connection was lost while `COMMIT` was in flight, so whether the
    /// transaction committed isn't known.
    CommitUnknown,
    /// A second connection was asked for on a task that already holds one.
    NestedConnection,
    /// What was asked for doesn't work behind the configured pooler.
    PoolerMode {
        /// What was asked for.
        feature: &'static str,
    },
    /// No row matched where one was required.
    NotFound,
    /// An update was given no field to change.
    EmptyPatch,
    /// The row changed since it was read, so the write was refused.
    Conflict,
    /// The groups in force don't allow this model or field.
    Forbidden {
        /// The field refused, or `None` for the whole model.
        field: Option<&'static str>,
    },
    /// A model's rules or `clean` refused the value.
    Validation(Box<ValidationErrors>),
    /// No connection was free: the pool stayed at `max` for its whole
    /// `wait_timeout`, or `db.hold()` was past `max_holds`, which is
    /// refused at once.
    PoolBusy,
    /// `db.close()` has closed the pool: no checkout or hold will succeed
    /// again, so don't retry it.
    PoolClosed,
    /// The connection to the server was lost.
    ConnectionLost {
        /// Whether a recovery conflict on a hot standby ended it.
        recovery_conflict: bool,
    },
    /// A write was sent to a read-only transaction or server (`25006`).
    ReadOnly,
    /// A value is out of range for its field or column.
    OutOfRange {
        /// The field, when one is known.
        field: Option<&'static str>,
    },
    /// A text value can't be stored, such as one holding a NUL byte.
    InvalidText {
        /// The field, when one is known.
        field: Option<&'static str>,
    },
    /// A [`List`](crate::List) was given where one value is bound, such as to
    /// `get_by` or as a key, and refused before anything was sent. A list
    /// belongs only in `get_where`'s or `delete_where`'s comp (owner decision,
    /// "Step 03's question 13").
    ListOutsideComp {
        /// The call that refused it, such as `"get_by"`.
        call: &'static str,
    },
    /// A call was written wrong and refused before anything was sent: a
    /// `.q()` fragment that can't be read, `Alias::read` on a row without the
    /// prefix's columns, `None` as a key value, or a negative limit (owner
    /// decision, "Step 15's fix round 1 question").
    InvalidQuery {
        /// The call that refused it, such as `"by"` or `"limit"`.
        call: &'static str,
        /// What's wrong, and the form to write instead.
        message: Cow<'static, str>,
    },
    /// A keyset page's order can't be paged on.
    InvalidOrder,
    /// A keyset page's cursor isn't one this query made.
    InvalidCursor,
    /// A `numeric` value doesn't fit `Decimal` exactly.
    Decimal {
        /// The field, when one is known.
        field: Option<&'static str>,
    },
    /// A statement or session went stale after a type swap or a column type
    /// change, inside a transaction or on a held connection; the next attempt
    /// may succeed. Inside a transaction it fails the whole transaction, a
    /// savepoint's included. `.retry(n)` retries it.
    ///
    /// Behind a pooler also a result over 16 MB with a column of a type this
    /// connection had never met, such as an enum made by a migration: once on
    /// each connection, so a repeated call can get it again. Outside a
    /// transaction that statement ran each time: **a write may have taken
    /// effect, so check before you repeat it, every time.**
    SchemaChanged,
    /// The database returned an enum label this binary's enum doesn't have.
    UnknownEnumValue {
        /// The enum's SQL type.
        type_name: &'static str,
        /// The label returned.
        label: String,
    },
    /// The database doesn't match the models: `check_schema`'s findings.
    SchemaMismatch(Box<[SchemaFinding]>),
    /// The configuration is wrong.
    Config {
        /// What's wrong, naming the setting.
        message: Cow<'static, str>,
    },
    /// Connecting to the server failed.
    Connect(Box<tokio_postgres::Error>),
    /// The server is older than PostgreSQL 15.
    ServerTooOld {
        /// The server's `server_version_num`.
        version_num: u32,
    },
    /// Any other error from the database.
    Postgres(Box<tokio_postgres::Error>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unique { constraint, field } => match field {
                Some(field) => write!(f, "`{field}` must be unique ({constraint})"),
                None => write!(f, "unique constraint {constraint} refused the row"),
            },
            Error::ForeignKey { constraint } => {
                write!(f, "foreign key {constraint} refused the change")
            }
            Error::NotNull { column } => write!(f, "column {column} can't be NULL"),
            Error::Check { constraint } => {
                write!(f, "check constraint {constraint} refused the row")
            }
            Error::Serialization => {
                f.write_str("serialization failure; the transaction may be retried")
            }
            Error::Deadlock => f.write_str("deadlock detected"),
            Error::LockTimeout => f.write_str("a lock wasn't granted within lock_timeout"),
            Error::TransactionTimeout => {
                f.write_str("the transaction ran past transaction_timeout")
            }
            Error::TransactionAborted => {
                f.write_str("the transaction had already failed, so the statement wasn't run")
            }
            Error::CommitUnknown => f.write_str(
                "the connection was lost during COMMIT, so whether it committed isn't known",
            ),
            Error::NestedConnection => {
                f.write_str("this task already holds a connection; a second one was refused")
            }
            Error::PoolerMode { feature } => {
                write!(f, "{feature} doesn't work behind the configured pooler")
            }
            Error::NotFound => f.write_str("no row matched"),
            Error::EmptyPatch => f.write_str("the update changes no field"),
            Error::Conflict => f.write_str("the row changed since it was read"),
            Error::Forbidden { field } => match field {
                Some(field) => write!(f, "the groups in force don't allow `{field}`"),
                None => f.write_str("the groups in force don't allow this model"),
            },
            Error::Validation(errors) => fmt::Display::fmt(errors, f),
            Error::PoolBusy => f.write_str(
                "no connection was free: the pool stayed at max for its whole wait_timeout, or \
                 db.hold() is past max_holds",
            ),
            Error::PoolClosed => {
                f.write_str("the pool is closed: db.close() was called, so nothing more runs on it")
            }
            Error::ConnectionLost { recovery_conflict } => {
                if *recovery_conflict {
                    f.write_str("a recovery conflict on the standby ended the connection")
                } else {
                    f.write_str("the connection to the server was lost")
                }
            }
            Error::ReadOnly => f.write_str("the transaction or server is read-only"),
            Error::OutOfRange { field } => with_field(f, "a value is out of range", *field),
            Error::InvalidText { field } => with_field(f, "a text value can't be stored", *field),
            Error::ListOutsideComp { call } => write!(
                f,
                "`{call}` binds one value, so it can't take `morm::List`; a list belongs only \
                 in a `get_where` or `delete_where` comp"
            ),
            Error::InvalidQuery { call, message } => write!(f, "`{call}`: {message}"),
            Error::InvalidOrder => f.write_str("this order can't be paged on"),
            Error::InvalidCursor => f.write_str("the cursor isn't one this query made"),
            Error::Decimal { field } => {
                with_field(f, "a numeric value doesn't fit Decimal exactly", *field)
            }
            Error::SchemaChanged => f.write_str(
                "the schema changed under a statement or session: try again, but outside a \
                     transaction check a write first, which may have taken effect",
            ),
            Error::UnknownEnumValue { type_name, label } => {
                write!(
                    f,
                    "enum {type_name} returned label {label:?}, which this binary doesn't have"
                )
            }
            Error::SchemaMismatch(findings) => {
                write!(f, "the database doesn't match the models:")?;
                for finding in findings {
                    write!(f, "\n- {finding}")?;
                }
                Ok(())
            }
            Error::Config { message } => write!(f, "configuration: {message}"),
            Error::Connect(e) => {
                // The driver's own text leaves out its cause, which says what
                // happened, such as "Connection refused" or which host didn't
                // offer TLS. A failure to connect morm found itself reads as
                // the driver's own connect kind.
                if crate::connect::is_connecting(e) {
                    write!(f, "connecting failed: error connecting to server")?;
                } else {
                    write!(f, "connecting failed: {e}")?;
                }
                match std::error::Error::source(&**e) {
                    Some(cause) => write!(f, ": {cause}"),
                    None => Ok(()),
                }
            }
            Error::ServerTooOld { version_num } => {
                write!(
                    f,
                    "the server's version is {version_num}; morm needs PostgreSQL 15 or later"
                )
            }
            Error::Postgres(e) => fmt::Display::fmt(e, f),
        }
    }
}

fn with_field(f: &mut fmt::Formatter<'_>, what: &str, field: Option<&str>) -> fmt::Result {
    match field {
        Some(field) => write!(f, "{what} (`{field}`)"),
        None => f.write_str(what),
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Connect(e) | Error::Postgres(e) => Some(&**e),
            _ => None,
        }
    }
}

/// Config loading's error, naming the setting, is `Error::Config`.
impl From<morm_core::config::ConfigError> for Error {
    fn from(e: morm_core::config::ConfigError) -> Self {
        Error::Config {
            message: e.into_message(),
        }
    }
}

/// What a model's rules or `clean` refused, field by field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValidationErrors {
    errors: Vec<FieldError>,
}

impl ValidationErrors {
    /// No errors yet.
    pub const fn new() -> Self {
        ValidationErrors { errors: Vec::new() }
    }

    /// Adds one.
    pub fn push(&mut self, error: FieldError) {
        self.errors.push(error);
    }

    /// The errors, in the order they were added.
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("validation failed")?;
        for (i, e) in self.errors.iter().enumerate() {
            f.write_str(if i == 0 { ": " } else { "; " })?;
            fmt::Display::fmt(e, f)?;
        }
        Ok(())
    }
}

impl From<ValidationErrors> for Error {
    fn from(errors: ValidationErrors) -> Self {
        Error::Validation(Box::new(errors))
    }
}

/// One refused value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldError {
    /// The field, or `None` for a rule over the whole row.
    pub field: Option<&'static str>,
    /// The rule that refused it, such as `"max_len"`, for code to match on.
    pub code: &'static str,
    /// The message for a person.
    pub message: Cow<'static, str>,
}

impl FieldError {
    /// A refusal by rule `code` of `field`, or of the whole row for `None`.
    pub fn new(
        field: Option<&'static str>,
        code: &'static str,
        message: impl Into<Cow<'static, str>>,
    ) -> Self {
        FieldError {
            field,
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.field {
            Some(field) => write!(f, "`{field}`: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// One way the database doesn't match a model, from `check_schema`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SchemaFinding {
    /// The table, schema-qualified when the model names a schema.
    pub table: String,
    /// The column, or `None` for the table itself.
    pub column: Option<String>,
    /// What the model declares.
    pub expected: String,
    /// What the database has.
    pub found: String,
    /// What's wrong.
    pub problem: String,
}

impl fmt::Display for SchemaFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.table)?;
        if let Some(column) = &self.column {
            write!(f, ".{column}")?;
        }
        write!(
            f,
            ": {} (the model has {}, the database {})",
            self.problem, self.expected, self.found
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_says_what_happened() {
        let cases = [
            (
                Error::Unique {
                    constraint: "order_code_key".into(),
                    field: Some("code"),
                },
                "`code` must be unique (order_code_key)",
            ),
            (
                Error::Unique {
                    constraint: "order_code_key".into(),
                    field: None,
                },
                "unique constraint order_code_key refused the row",
            ),
            (
                Error::NotNull {
                    column: "code".into(),
                },
                "column code can't be NULL",
            ),
            (
                Error::UnknownEnumValue {
                    type_name: "order_state",
                    label: "lost".into(),
                },
                "enum order_state returned label \"lost\", which this binary doesn't have",
            ),
            (
                Error::ConnectionLost {
                    recovery_conflict: true,
                },
                "a recovery conflict on the standby ended the connection",
            ),
            // covers: R-0450, R-1304
            (
                Error::PoolBusy,
                "no connection was free: the pool stayed at max for its whole wait_timeout, or \
                 db.hold() is past max_holds",
            ),
            (
                Error::PoolClosed,
                "the pool is closed: db.close() was called, so nothing more runs on it",
            ),
            (
                Error::OutOfRange { field: Some("qty") },
                "a value is out of range (`qty`)",
            ),
            (
                Error::ListOutsideComp { call: "get_by" },
                "`get_by` binds one value, so it can't take `morm::List`; a list belongs only \
                 in a `get_where` or `delete_where` comp",
            ),
            (
                Error::InvalidQuery {
                    call: "limit",
                    message: "`.limit(-1)`: a limit can't be negative".into(),
                },
                "`limit`: `.limit(-1)`: a limit can't be negative",
            ),
            (
                Error::Forbidden { field: None },
                "the groups in force don't allow this model",
            ),
            (
                Error::ServerTooOld {
                    version_num: 140_009,
                },
                "the server's version is 140009; morm needs PostgreSQL 15 or later",
            ),
            (
                Error::Config {
                    message: "`timezone` isn't a setting".into(),
                },
                "configuration: `timezone` isn't a setting",
            ),
            (
                Error::SchemaMismatch(Box::new([SchemaFinding {
                    table: "shop.order".into(),
                    column: Some("qty".into()),
                    expected: "int8".into(),
                    found: "int4".into(),
                    problem: "the type differs".into(),
                }])),
                "the database doesn't match the models:\n- shop.order.qty: the type differs \
                 (the model has int8, the database int4)",
            ),
        ];
        for (error, text) in cases {
            assert_eq!(error.to_string(), text);
            assert!(std::error::Error::source(&error).is_none());
        }
        let mut v = ValidationErrors::new();
        assert!(v.is_empty());
        v.push(FieldError::new(
            Some("code"),
            "required",
            "a code is required",
        ));
        v.push(FieldError::new(None, "dates", "ends before it starts"));
        assert_eq!(
            Error::from(v).to_string(),
            "validation failed: `code`: a code is required; ends before it starts"
        );
    }
}
