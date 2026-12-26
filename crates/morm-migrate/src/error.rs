//! The engine's errors.

use std::borrow::Cow;
use std::fmt;

use morm_core::config::ConfigError;

/// What can go wrong in the engine. The connection variants match the
/// runtime's (`morm::Error`) in meaning and message, since `morm-core`
/// resolves both connections alike (R-1277), but the engine doesn't depend
/// on `morm`, so it has its own type.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The config, or a value a connection needs, is wrong or missing,
    /// naming the setting.
    Config {
        /// What's wrong, naming the setting.
        message: Cow<'static, str>,
    },
    /// A connection couldn't open: the server refused it, didn't answer, or,
    /// reached over TCP with `sslmode` asking for TLS, doesn't offer TLS, as
    /// the message then says, naming the host and the README notice on
    /// `sslmode`.
    Connect(Box<tokio_postgres::Error>),
    /// The server is older than Postgres 15: its `server_version_num`.
    ServerTooOld {
        /// The server's `server_version_num`.
        version_num: u32,
    },
    /// The scratch server refused `CREATE DATABASE`: `makemigrations` needs a
    /// Postgres where its role can create databases (R-0918).
    ScratchRefused(Box<tokio_postgres::Error>),
    /// A model's `default` can't go into database B's DDL, because it could
    /// reach past its column, naming the model and the field (R-0545).
    Default {
        /// The model's Rust name.
        model: String,
        /// The field's name.
        field: String,
        /// Why it's refused.
        reason: &'static str,
    },
    /// A migration of the chain failed when replayed into database A.
    Replay {
        /// The migration's id.
        migration: String,
        /// The step that failed, counting from 1.
        step: usize,
        /// The server's error.
        source: Box<tokio_postgres::Error>,
    },
    /// A statement building the models in database B failed.
    Build {
        /// The statement.
        statement: String,
        /// The server's error.
        source: Box<tokio_postgres::Error>,
    },
    /// A temporary database whose drop was left to a task couldn't be
    /// dropped, as [`Scratch::finish`](crate::scratch::Scratch::finish) found:
    /// it's safe to drop by hand, and `makemigrations` drops it at start once
    /// no session is on it and it's over an hour old.
    ScratchLeft {
        /// Its name.
        database: String,
        /// Why it wasn't dropped.
        reason: String,
    },
    /// Two of the models' objects in one schema share a relation name, so
    /// Postgres can't build both: refused before any SQL runs, naming both
    /// models and fields (R-0547).
    NameClash {
        /// What clashes, naming both sides and saying to give one an
        /// explicit `name`.
        message: Cow<'static, str>,
    },
    /// An op's preflight check refused it on the database it read, with
    /// nothing changed (R-1200).
    Refused {
        /// Why, naming the sequence, the column and each dependent, and
        /// what to do.
        message: Cow<'static, str>,
    },
    /// What a migration's `meta.json` holds for an op, read back by
    /// [`Preflight::from_op_data`](crate::ops::Preflight::from_op_data) or
    /// [`StoredValue::new`](crate::ops::StoredValue::new), isn't in the
    /// form step 30 writes, so it was edited or is damaged: nothing runs.
    OpData {
        /// What's wrong with it.
        message: Cow<'static, str>,
    },
    /// A decision's object isn't in the catalog, or an answer can't be
    /// used: an option the decision doesn't offer, or two renames for one
    /// name.
    Decision {
        /// What's wrong.
        message: Cow<'static, str>,
    },
    /// `morm-migrations/` can't be read or written: a file is missing or
    /// damaged, its checksum doesn't match, or the chain is broken or
    /// diverged.
    Chain {
        /// What's wrong, naming the file.
        message: Cow<'static, str>,
    },
    /// Any other database error.
    Postgres(Box<tokio_postgres::Error>),
}

impl Error {
    /// The exit code a command that stops on this error exits with: `2`
    /// for one a guard refused, R-0547's name clash and an op's preflight
    /// (R-1200), with nothing changed, or else `1`.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::NameClash { .. } | Error::Refused { .. } => 2,
            _ => 1,
        }
    }
}

/// The engine's result.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<ConfigError> for Error {
    fn from(e: ConfigError) -> Self {
        Error::Config {
            message: e.into_message(),
        }
    }
}

impl From<tokio_postgres::Error> for Error {
    fn from(e: tokio_postgres::Error) -> Self {
        Error::Postgres(Box::new(e))
    }
}

/// The driver's message with the server's detail and hint, as text.
pub(crate) fn db_text(e: &tokio_postgres::Error) -> String {
    struct D<'a>(&'a tokio_postgres::Error);
    impl fmt::Display for D<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            driver(f, self.0)
        }
    }
    D(e).to_string()
}

/// The driver's message with the server's detail and hint, when it has
/// them: its own `Display` shows only "db error".
fn driver(f: &mut fmt::Formatter<'_>, e: &tokio_postgres::Error) -> fmt::Result {
    match e.as_db_error() {
        Some(db) => {
            write!(f, "{}: {}", db.severity(), db.message())?;
            if let Some(detail) = db.detail() {
                write!(f, " ({detail})")?;
            }
            Ok(())
        }
        None => match std::error::Error::source(e) {
            Some(source) => write!(f, "{e}: {source}"),
            None => write!(f, "{e}"),
        },
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config { message } => f.write_str(message),
            Error::Connect(e) => {
                f.write_str("can't connect: ")?;
                driver(f, e)
            }
            Error::ServerTooOld { version_num } => write!(
                f,
                "the server's server_version_num is {version_num}: morm needs PostgreSQL 15 or \
                 later"
            ),
            Error::ScratchRefused(e) => {
                f.write_str(
                    "the scratch server refused CREATE DATABASE: makemigrations needs a Postgres \
                     where it can create databases, through [migrations] scratch_url or \
                     MORM_SCRATCH_URL, never staging or production (",
                )?;
                driver(f, e)?;
                f.write_str(")")
            }
            Error::Default {
                model,
                field,
                reason,
            } => write!(
                f,
                "the default of {model}.{field} can't be written into the scratch database's \
                 DDL: {reason}, so it could reach past its column"
            ),
            Error::Replay {
                migration,
                step,
                source,
            } => {
                write!(
                    f,
                    "migration {migration} failed at step {step} when replayed on scratch: "
                )?;
                driver(f, source)
            }
            Error::Build { statement, source } => {
                write!(
                    f,
                    "building the models on scratch failed at `{statement}`: "
                )?;
                driver(f, source)
            }
            Error::ScratchLeft { database, reason } => write!(
                f,
                "the temporary database {database} couldn't be dropped from the scratch server \
                 ({reason}); it's safe to drop, and makemigrations drops it at start once no \
                 session is on it and it's over an hour old"
            ),
            Error::NameClash { message } | Error::Refused { message } => f.write_str(message),
            Error::OpData { message } => write!(f, "meta.json's op_data: {message}"),
            Error::Decision { message } | Error::Chain { message } => f.write_str(message),
            Error::Postgres(e) => driver(f, e),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Connect(e) | Error::ScratchRefused(e) | Error::Postgres(e) => Some(&**e),
            Error::Replay { source, .. } | Error::Build { source, .. } => Some(&**source),
            _ => None,
        }
    }
}
