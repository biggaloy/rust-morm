//! The config structs, read from `morm.toml` and the environment (`MORM_*`,
//! `DATABASE_URL`) by `morm`, `morm-migrate` and `morm-admin`, which so read
//! the same file the same way.
//!
//! Precedence is defaults, then `morm.toml`, then environment variables, then
//! code (R-0062). A missing `morm.toml` isn't an error unless `MORM_CONFIG`
//! names it (R-0061). Every key the settings table doesn't hold is refused at
//! load (R-1275). A URL is one value, and the separate fields override its
//! parts wherever each is set.
//!
//! Each struct is `#[non_exhaustive]`, so the crates that read it can't build
//! one by hand, and a later step's fields break no code written against it.

mod file;
pub mod search_path;
pub mod settings;
mod url;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use file::{FileTables, FileValue, Values};
use settings::{Kind, Parsed, Raw, Setting, Table};

use crate::warn::warn;

/// What's wrong with the configuration, naming the setting. `morm` turns it
/// into `Error::Config`.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfigError {
    message: Cow<'static, str>,
}

impl ConfigError {
    /// An error with this message, which names the setting.
    pub fn new(message: impl Into<Cow<'static, str>>) -> Self {
        ConfigError {
            message: message.into(),
        }
    }

    /// The message, naming the setting.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The message, by value.
    pub fn into_message(self) -> Cow<'static, str> {
        self.message
    }
}

impl fmt::Debug for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ConfigError").field(&self.message).finish()
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

/// The environment the loader reads: an unset or empty variable is unset.
pub(crate) struct Env<'a>(&'a dyn Fn(&str) -> Option<String>);

impl Env<'_> {
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        (self.0)(name).filter(|v| !v.is_empty())
    }
}

/// `sslmode`: TLS for a TCP host. A Unix socket never negotiates TLS,
/// whatever this says (R-1277).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SslMode {
    /// No TLS.
    Disable,
    /// TLS when the server offers it, otherwise none.
    Prefer,
    /// TLS, refusing a server that doesn't offer it; the default.
    Require,
    /// TLS, checking the server's certificate against `sslrootcert`.
    VerifyCa,
    /// TLS, checking the certificate and that it names the host.
    VerifyFull,
}

impl SslMode {
    /// The value as `morm.toml` writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            SslMode::Disable => "disable",
            SslMode::Prefer => "prefer",
            SslMode::Require => "require",
            SslMode::VerifyCa => "verify-ca",
            SslMode::VerifyFull => "verify-full",
        }
    }

    /// Whether a connection in this mode can't open without TLS: every mode
    /// but `disable` and `prefer`.
    pub const fn needs_tls(self) -> bool {
        !matches!(self, SslMode::Disable | SslMode::Prefer)
    }

    fn parse(s: &str) -> SslMode {
        match s {
            "disable" => SslMode::Disable,
            "prefer" => SslMode::Prefer,
            "verify-ca" => SslMode::VerifyCa,
            "verify-full" => SslMode::VerifyFull,
            _ => SslMode::Require,
        }
    }
}

/// `target_session_attrs`: which server of a host list to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetSessionAttrs {
    /// The first that answers.
    Any,
    /// The first that allows writes: the primary.
    ReadWrite,
    /// The first that allows only reads.
    ReadOnly,
}

/// `pooler`: what sits between morm and Postgres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pooler {
    /// Nothing: straight to Postgres.
    None,
    /// PgBouncer in transaction mode.
    Transaction,
}

/// Where a host is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HostKind {
    /// A Unix socket directory: the socket file is `<dir>/.s.PGSQL.<port>`.
    Socket(PathBuf),
    /// A hostname or address, reached over TCP.
    Tcp(String),
}

/// One host of a connection, with its port.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Host {
    /// A socket directory or a TCP host.
    pub kind: HostKind,
    /// The port; for a socket, the number in the socket file's name.
    pub port: u16,
}

impl Host {
    /// Whether this is a Unix socket.
    pub fn is_socket(&self) -> bool {
        matches!(self.kind, HostKind::Socket(_))
    }

    /// The mode a connection to this host uses: `configured` for a TCP host,
    /// and always [`SslMode::Disable`] for a Unix socket, which never
    /// negotiates TLS, so the driver gets no TLS request to fail (R-1277).
    pub fn sslmode(&self, configured: SslMode) -> SslMode {
        if self.is_socket() {
            SslMode::Disable
        } else {
            configured
        }
    }
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            HostKind::Socket(dir) => write!(f, "{}/.s.PGSQL.{}", dir.display(), self.port),
            HostKind::Tcp(name) if name.contains(':') => write!(f, "[{name}]:{}", self.port),
            HostKind::Tcp(name) => write!(f, "{name}:{}", self.port),
        }
    }
}

/// A password: shown as `***` by `Debug`, and never logged.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    /// The password itself, for the driver.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// Which connection a [`Connection`] is, for messages naming where a missing
/// value is set.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Role {
    Database,
    Migration,
    Profile(String),
    Url(String),
}

/// One connection's settings, resolved: `[database]`, `[database.migration]`,
/// a `[pools.<name>]` profile, or a URL given on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Connection {
    /// The hosts, tried one at a time, in order.
    pub hosts: Vec<Host>,
    /// The database name; required at connect.
    pub name: Option<String>,
    /// The user; required at connect.
    pub user: Option<String>,
    /// The password, if any.
    pub password: Option<Password>,
    /// The mode for TCP hosts; see [`Host::sslmode`].
    pub sslmode: SslMode,
    /// The CA certificate file.
    pub sslrootcert: Option<PathBuf>,
    /// The client certificate file.
    pub sslcert: Option<PathBuf>,
    /// The client certificate's key file.
    pub sslkey: Option<PathBuf>,
    /// Which server of the host list to keep.
    pub target_session_attrs: TargetSessionAttrs,
    /// The longest an open may take on each host.
    pub connect_timeout: Duration,
    /// `application_name`, with `"auto"` resolved to the binary's name.
    pub application_name: String,
    /// `search_path`, set on every connection.
    pub search_path: String,
    /// What sits between morm and Postgres.
    pub pooler: Pooler,
    role: Role,
    unset: Unset,
}

/// The fields written in the file as a `${VAR}` placeholder whose variable
/// is unset, each with where it's written and the variables left unset, so a
/// required value that ends up missing names them (R-0061). It's for messages
/// only, not part of what a connection is, so two connections that differ
/// only here are equal.
#[derive(Clone, Debug, Default)]
struct Unset(Vec<(&'static str, String, Vec<String>)>);

impl PartialEq for Unset {
    fn eq(&self, _: &Unset) -> bool {
        true
    }
}

impl Eq for Unset {}

impl Unset {
    /// Forgets `key`'s entries, for a field a later layer starts again.
    fn clear(&mut self, key: &str) {
        self.0.retain(|(k, _, _)| *k != key);
    }

    /// What's written for `key` and left unset, as a sentence, and whether it
    /// names more than one variable, if anything.
    fn about(&self, key: &str) -> Option<(String, bool)> {
        let count: usize = self
            .0
            .iter()
            .filter(|(k, _, _)| *k == key)
            .map(|(_, _, vars)| vars.len())
            .sum();
        let found: Vec<String> = self
            .0
            .iter()
            .filter(|(k, _, _)| *k == key)
            .map(|(_, at, vars)| {
                let (names, verb) = match vars.as_slice() {
                    [one] => (one.clone(), "is"),
                    many => (many.join(" and "), "are"),
                };
                format!("{at} names {names}, which {verb} unset")
            })
            .collect();
        (!found.is_empty()).then(|| (found.join("; "), count > 1))
    }
}

impl Connection {
    /// A connection from a URL given on its own, such as `[migrations]
    /// scratch_url`, an admin URL or `import`'s: every part comes from the URL
    /// alone, `sslmode` among them, and the defaults fill in the rest, whatever
    /// `[database]` or `MORM_DB_*` say (R-1277). `source` names the URL in
    /// messages, such as `"MORM_SCRATCH_URL"`; the URL itself is never shown.
    pub fn from_url(url: &str, source: &str) -> Result<Connection, ConfigError> {
        let mut b = Build::defaults();
        b.apply_url(url, &Origin::Named(source.to_owned()))?;
        b.finish(Role::Url(source.to_owned()))
    }

    /// The mode a connection to `host` uses (R-1277).
    pub fn sslmode_for(&self, host: &Host) -> SslMode {
        host.sslmode(self.sslmode)
    }

    /// Fails, naming the setting and where it's set, when a value a connection
    /// can't open without is missing: the user and the database name
    /// (R-0061).
    pub fn check_required(&self) -> Result<(), ConfigError> {
        for (field, missing) in [("user", self.user.is_none()), ("name", self.name.is_none())] {
            if missing {
                let (var, url_word) = match field {
                    "user" => ("USER", "its user"),
                    _ => ("NAME", "its database name"),
                };
                let where_ = match &self.role {
                    Role::Database => format!(
                        "set `{field}` in [database] of morm.toml, MORM_DB_{var}, or {url_word} \
                         in DATABASE_URL"
                    ),
                    Role::Migration => match field {
                        "user" => "set `user` in [database.migration] of morm.toml, \
                                   MORM_MIGRATION_USER, or its user in MORM_MIGRATION_URL"
                            .to_owned(),
                        _ => "set its database name in MORM_MIGRATION_URL, or `name` in \
                              [database] of morm.toml or MORM_DB_NAME"
                            .to_owned(),
                    },
                    Role::Profile(name) => format!(
                        "set `{field}` in [pools.{name}] or [database] of morm.toml, \
                         MORM_DB_{var}, or {url_word} in DATABASE_URL"
                    ),
                    Role::Url(source) => format!("{source} has none; add {url_word} to it"),
                };
                let what = if field == "user" {
                    "database user"
                } else {
                    "database name"
                };
                // A placeholder left unset is the likeliest cause, so it
                // comes first, naming its variable (R-0061).
                return Err(ConfigError::new(match self.unset.about(field) {
                    Some((unset, several)) => {
                        let them = if several { "them" } else { "it" };
                        format!("no {what} is set: {unset}; set {them}, or {where_}")
                    }
                    None => format!("no {what} is set: {where_}"),
                }));
            }
        }
        Ok(())
    }
}

/// `"auto"` or a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoCount {
    /// Worked out at pool start.
    Auto,
    /// This number.
    Fixed(u32),
}

/// `plan_cache_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlanCacheMode {
    /// Postgres's own choice.
    Auto,
    /// `force_custom_plan`.
    ForceCustomPlan,
    /// `force_generic_plan`.
    ForceGenericPlan,
}

/// `servers`: how many servers a pool reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Servers {
    /// Several when `read_only`, or a host list without `target_session_attrs
    /// = "read-write"`; otherwise one.
    Auto,
    /// Several, whatever the host list says.
    Several,
    /// One, whatever `read_only` and the host list say.
    One,
}

/// A pool's settings: `[pool]`, or a profile's, which takes `[pool]`'s for
/// each it leaves unset, apart from `min`, which defaults to 1 (R-0113).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PoolSettings {
    /// `min`.
    pub min: AutoCount,
    /// `max`.
    pub max: AutoCount,
    /// `processes`.
    pub processes: u32,
    /// `idle_timeout`.
    pub idle_timeout: Duration,
    /// `last_idle_timeout`.
    pub last_idle_timeout: Duration,
    /// `max_queries`; 0 is no limit.
    pub max_queries: u64,
    /// `max_lifetime`; `None` is off.
    pub max_lifetime: Option<Duration>,
    /// `hold_warn_after`.
    pub hold_warn_after: Duration,
    /// `wait_timeout`.
    pub wait_timeout: Duration,
    /// `max_holds`.
    pub max_holds: AutoCount,
    /// `lock_timeout`.
    pub lock_timeout: Duration,
    /// `statement_timeout`; `None` is off.
    pub statement_timeout: Option<Duration>,
    /// `statement_cache`; 0 is off.
    pub statement_cache: u32,
    /// `shape_cache`; 0 is off.
    pub shape_cache: u32,
    /// `shutdown_timeout`.
    pub shutdown_timeout: Duration,
    /// `plan_cache_mode`.
    pub plan_cache_mode: PlanCacheMode,
    /// `transaction_timeout`.
    pub transaction_timeout: Duration,
    /// `idle_in_transaction_session_timeout`.
    pub idle_in_transaction_session_timeout: Duration,
    /// `client_connection_check_interval`.
    pub client_connection_check_interval: Duration,
    /// `tx_warn_after`.
    pub tx_warn_after: Duration,
    /// `check_schema`.
    pub check_schema: bool,
    /// `stale_cooldown`.
    pub stale_cooldown: Duration,
    /// `stale_cooldown_max`.
    pub stale_cooldown_max: u32,
    /// `stale_pending_expiry`; `None` is off, as `"0s"` turns pending checks
    /// off too.
    pub stale_pending_expiry: Option<Duration>,
    /// `stale_pending_max`; 0 is off.
    pub stale_pending_max: u32,
    /// `servers`.
    pub servers: Servers,
    /// `read_only`, a profile's.
    pub read_only: bool,
}

/// `[server]`: the database server, which SQL can't report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Server {
    /// `ram`, in bytes.
    pub ram: Option<u64>,
    /// `cores`.
    pub cores: Option<u32>,
}

/// A `[pools.<name>]` profile.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Profile {
    /// Its connection: its own fields, then `[database]`'s.
    pub connection: Connection,
    /// Its pool settings: its own, then `[pool]`'s, `min` defaulting to 1.
    pub pool: PoolSettings,
    /// Its `[pools.<name>.server]`, or `[server]`.
    pub server: Server,
}

/// `[outbox]`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Outbox {
    /// `batch`.
    pub batch: u32,
    /// `poll_interval`.
    pub poll_interval: Duration,
    /// `lease`.
    pub lease: Duration,
    /// `max_attempts`.
    pub max_attempts: u32,
    /// `retention`.
    pub retention: Duration,
}

/// A share from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Fraction(f64);

impl Fraction {
    /// The share.
    pub fn get(self) -> f64 {
        self.0
    }
}

// Validation refuses NaN, so equality is total.
impl Eq for Fraction {}

/// `[telemetry]`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Telemetry {
    /// `span_sample`.
    pub span_sample: Fraction,
    /// `slow_query`; `None` is off.
    pub slow_query: Option<Duration>,
    /// `metrics_interval`.
    pub metrics_interval: Duration,
}

/// `[migrations]`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Migrations {
    /// `dir`.
    pub dir: PathBuf,
    /// `min_postgres`.
    pub min_postgres: u32,
    /// `scratch_url`'s connection, from that URL alone (R-1277).
    pub scratch: Option<Connection>,
}

/// `[lint]`, which `morm-admin mgr lint` reads.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Lint {
    /// `accept`: the keys of the findings the project has accepted,
    /// `<rule>:<subject>`.
    pub accept: Vec<String>,
    /// `big_table_rows`: with `--url`, the estimated rows at which a table is
    /// big enough for a statement finding on it to matter.
    pub big_table_rows: u64,
    /// `big_table_size`: with `--url`, the bytes, its indexes and TOAST
    /// included, at which it is.
    pub big_table_size: u64,
}

/// The file to load: its path, for messages, and its text.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// The path, as messages name it.
    pub path: &'a str,
    /// The text.
    pub text: &'a str,
}

/// Everything `morm.toml` and the environment configure.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {
    /// `[database]`.
    pub database: Connection,
    /// `[database.migration]`, when a URL or a user is set for it.
    pub migration: Option<Connection>,
    /// `[server]`.
    pub server: Server,
    /// `[pool]`, from the file and the defaults; `MORM_POOL_*` apply to the
    /// pool this process opens, through [`Config::open`].
    pub pool: PoolSettings,
    /// Each `[pools.<name>]` profile.
    pub profiles: BTreeMap<String, Profile>,
    /// `[outbox]`.
    pub outbox: Outbox,
    /// `[telemetry]`.
    pub telemetry: Telemetry,
    /// `[migrations]`.
    pub migrations: Migrations,
    /// `[lint]`.
    pub lint: Lint,
    /// `MORM_POOL`: the profile `Db::connect()` opens instead of `[pool]`.
    pub startup_pool: Option<String>,
    pool_env: Vec<(&'static Setting, &'static str, String)>,
    path: String,
}

impl Default for Config {
    /// The config no file and no variable give: every setting at its default.
    fn default() -> Self {
        Config::load_from(None, &|_| None).expect("the defaults are valid")
    }
}

/// The pool this process opens: its connection and settings, with
/// `MORM_POOL_*` applied (R-0101).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Opened {
    /// The profile's name, or `None` for `[database]` and `[pool]`.
    pub name: Option<String>,
    /// Its connection.
    pub connection: Connection,
    /// Its pool settings.
    pub pool: PoolSettings,
    /// Its server.
    pub server: Server,
}

impl Config {
    /// Loads `morm.toml`, or the file `MORM_CONFIG` names, and the process's
    /// environment. A missing `morm.toml` isn't an error unless `MORM_CONFIG`
    /// names it (R-0061).
    pub fn load() -> Result<Config, ConfigError> {
        let env = |name: &str| std::env::var(name).ok();
        let named = env("MORM_CONFIG").filter(|p| !p.is_empty());
        let path = named.clone().unwrap_or_else(|| "morm.toml".to_owned());
        let text = read_file(&path, named.is_some())?;
        let file = text.as_deref().map(|text| File { path: &path, text });
        Config::load_from(file, &env)
    }

    /// Loads `file`, or no file, with `env` as the environment. Warnings go to
    /// the warning sink, as for [`Config::load`].
    pub fn load_from(
        file: Option<File<'_>>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Config, ConfigError> {
        let env = Env(env);
        let path = file.map_or("morm.toml", |f| f.path).to_owned();
        let tables = match file {
            Some(f) => file::read(f.path, f.text, &env)?,
            None => FileTables::default(),
        };
        let loader = Loader {
            env: &env,
            tables: &tables,
            path: &path,
        };
        loader.load()
    }

    /// The pool this process opens at startup: `name`'s profile, or with
    /// `None`, `MORM_POOL`'s, or else `[database]` and `[pool]`. `MORM_POOL_*`
    /// variables apply to it (R-0101).
    pub fn open(&self, name: Option<&str>) -> Result<Opened, ConfigError> {
        let (chosen, by) = match (name, &self.startup_pool) {
            (Some(name), _) => (Some(name), "named in code"),
            (None, Some(name)) => (Some(name.as_str()), "named by MORM_POOL"),
            (None, None) => (None, ""),
        };
        let mut opened = match chosen {
            None => Opened {
                name: None,
                connection: self.database.clone(),
                pool: self.pool.clone(),
                server: self.server.clone(),
            },
            Some(name) => {
                let profile = self.profiles.get(name).ok_or_else(|| {
                    ConfigError::new(format!(
                        "the pool `{name}`, {by}, has no [pools.{name}] in {}: a profile must \
                         exist to be opened",
                        self.path
                    ))
                })?;
                Opened {
                    name: Some(name.to_owned()),
                    connection: profile.connection.clone(),
                    pool: profile.pool.clone(),
                    server: profile.server.clone(),
                }
            }
        };
        for (setting, var, value) in &self.pool_env {
            set_pool(
                &mut opened.pool,
                setting,
                &Raw::Str(value.clone()),
                &Origin::Env(var),
            )?;
        }
        Ok(opened)
    }

    /// The pool `Db::connect_to(url)` opens: its connection from `url` alone,
    /// apart from `search_path` and `pooler`, which a URL can't carry and come
    /// from `[database]`, and `[pool]`'s settings with `MORM_POOL_*` applied.
    pub fn open_url(&self, url: &str) -> Result<Opened, ConfigError> {
        let mut connection = Connection::from_url(url, "the URL given to connect_to")?;
        connection.search_path = self.database.search_path.clone();
        connection.pooler = self.database.pooler;
        let mut opened = Opened {
            name: None,
            connection,
            pool: self.pool.clone(),
            server: self.server.clone(),
        };
        for (setting, var, value) in &self.pool_env {
            set_pool(
                &mut opened.pool,
                setting,
                &Raw::Str(value.clone()),
                &Origin::Env(var),
            )?;
        }
        Ok(opened)
    }

    /// The pool `db.pool(name)` opens beside the one this process opened:
    /// `[pools.<name>]` as the file and the defaults give it. `MORM_POOL_*`
    /// don't apply: they set the pool this process opens, through
    /// [`Config::open`], not the others.
    pub fn profile(&self, name: &str) -> Result<Opened, ConfigError> {
        let profile = self.profiles.get(name).ok_or_else(|| {
            ConfigError::new(format!(
                "the pool `{name}`, named in db.pool(), has no [pools.{name}] in {}: a \
                 profile must exist to be opened",
                self.path
            ))
        })?;
        Ok(Opened {
            name: Some(name.to_owned()),
            connection: profile.connection.clone(),
            pool: profile.pool.clone(),
            server: profile.server.clone(),
        })
    }

    /// The path of the file loaded, or `morm.toml` when there was none, for
    /// messages; `morm-admin` resolves a relative `[migrations] dir`
    /// against its folder.
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// Reads the config file at `path`, which `MORM_CONFIG` names when `named`.
/// A missing file is `None` unless it's named (R-0061); any other failure
/// names the file, and `MORM_CONFIG` only when it named it.
fn read_file(path: &str, named: bool) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !named => Ok(None),
        Err(e) if named => Err(ConfigError::new(format!(
            "MORM_CONFIG names {path}, which can't be read: {e}"
        ))),
        Err(e) => Err(ConfigError::new(format!("{path} can't be read: {e}"))),
    }
}

/// Where a value came from, for messages.
#[derive(Clone, Debug)]
enum Origin {
    Default,
    File {
        at: String,
        vars: Vec<String>,
    },
    Env(&'static str),
    /// A URL's part, or a URL given on its own, by the name of its source.
    Named(String),
}

impl Origin {
    fn file(fv: &FileValue) -> Origin {
        Origin::File {
            at: fv.at.clone(),
            vars: fv.vars.clone(),
        }
    }
}

/// The error for a value its row refuses. The value is repeated only when
/// it's neither a secret nor a URL.
fn bad_value(setting: &Setting, origin: &Origin, raw: &Raw, reason: &str) -> ConfigError {
    let shown = match (setting.kind, raw) {
        (Kind::Secret | Kind::Url, _) => None,
        // Escaped, so a control character can't break the message's line.
        (_, Raw::Str(s)) => Some(format!("\"{}\"", s.escape_debug())),
        (_, Raw::Int(n)) => Some(n.to_string()),
        (_, Raw::Float(f)) => Some(f.to_string()),
        (_, Raw::Bool(b)) => Some(b.to_string()),
        (_, Raw::List(items)) => Some(format!("{items:?}")),
    };
    let key = setting.key;
    let allowed = setting.allowed();
    let message = match origin {
        Origin::File { at, vars } if vars.is_empty() => match shown {
            Some(v) => format!("{at} = {v}: {reason}. Allowed: {allowed}"),
            None => format!("{at}: {reason}"),
        },
        Origin::File { at, vars } => {
            let vars = vars.join(", ");
            match shown {
                Some(v) => format!(
                    "{at} is filled in from {vars}, which gives {v}: {reason}. Allowed: {allowed}"
                ),
                None => format!("{at} is filled in from {vars}: {reason}"),
            }
        }
        Origin::Env(var) => match shown {
            Some(v) => format!(
                "{var} = {v}, which sets `{key}` in {}: {reason}. Allowed: {allowed}",
                setting.table.header()
            ),
            None => format!(
                "{var}, which sets `{key}` in {}: {reason}",
                setting.table.header()
            ),
        },
        Origin::Named(source) => format!("{source}: its {key}: {reason}"),
        Origin::Default => format!("the default of `{key}`: {reason}"),
    };
    ConfigError::new(message)
}

fn parse(setting: &Setting, raw: &Raw, origin: &Origin) -> Result<Parsed, ConfigError> {
    settings::parse(setting.kind, raw).map_err(|reason| bad_value(setting, origin, raw, &reason))
}

fn row(table: Table, key: &str) -> &'static Setting {
    settings::find(table, key).expect("the settings table has this key")
}

fn default_raw(setting: &Setting) -> Option<Raw> {
    let text = setting.default?;
    let value: toml::Value = toml::from_str(&format!("v = {text}"))
        .ok()
        .and_then(|t: toml::Table| t.get("v").cloned())
        .expect("a default is a TOML value");
    Some(match value {
        toml::Value::String(s) => Raw::Str(s),
        toml::Value::Integer(n) => Raw::Int(n),
        toml::Value::Float(f) => Raw::Float(f),
        toml::Value::Boolean(b) => Raw::Bool(b),
        toml::Value::Array(items) => Raw::List(
            items
                .iter()
                .map(|i| i.as_str().expect("a default list holds text").to_owned())
                .collect(),
        ),
        other => panic!("a default is a scalar or a list, not {other:?}"),
    })
}

fn text(p: Parsed) -> String {
    match p {
        Parsed::Text(s) => s,
        other => unreachable!("a text kind gives text, not {other:?}"),
    }
}

fn dur(p: Parsed) -> Option<Duration> {
    match p {
        Parsed::Duration(d) => d,
        other => unreachable!("a duration kind gives a duration, not {other:?}"),
    }
}

fn count32(p: Parsed, setting: &Setting, raw: &Raw, origin: &Origin) -> Result<u32, ConfigError> {
    let n = match p {
        Parsed::Count(n) => n,
        other => unreachable!("a count kind gives a count, not {other:?}"),
    };
    u32::try_from(n).map_err(|_| bad_value(setting, origin, raw, "it's too large"))
}

fn auto(
    p: Parsed,
    setting: &Setting,
    raw: &Raw,
    origin: &Origin,
) -> Result<AutoCount, ConfigError> {
    match p {
        Parsed::Auto(None) => Ok(AutoCount::Auto),
        Parsed::Auto(Some(n)) => u32::try_from(n)
            .map(AutoCount::Fixed)
            .map_err(|_| bad_value(setting, origin, raw, "it's too large")),
        other => unreachable!("an auto kind gives an auto count, not {other:?}"),
    }
}

/// Sets one pool setting from `raw`, through its row.
fn set_pool(
    p: &mut PoolSettings,
    setting: &Setting,
    raw: &Raw,
    origin: &Origin,
) -> Result<(), ConfigError> {
    let v = parse(setting, raw, origin)?;
    let need = |d: Option<Duration>| d.expect("a setting that can't be off gives a duration");
    match setting.key {
        "min" => p.min = auto(v, setting, raw, origin)?,
        "max" => p.max = auto(v, setting, raw, origin)?,
        "processes" => p.processes = count32(v, setting, raw, origin)?,
        "idle_timeout" => p.idle_timeout = need(dur(v)),
        "last_idle_timeout" => p.last_idle_timeout = need(dur(v)),
        "max_queries" => {
            p.max_queries = match v {
                Parsed::Count(n) => n,
                other => unreachable!("{other:?}"),
            }
        }
        "max_lifetime" => p.max_lifetime = dur(v),
        "hold_warn_after" => p.hold_warn_after = need(dur(v)),
        "wait_timeout" => p.wait_timeout = need(dur(v)),
        "max_holds" => p.max_holds = auto(v, setting, raw, origin)?,
        "lock_timeout" => p.lock_timeout = need(dur(v)),
        "statement_timeout" => p.statement_timeout = dur(v),
        "statement_cache" => p.statement_cache = count32(v, setting, raw, origin)?,
        "shape_cache" => p.shape_cache = count32(v, setting, raw, origin)?,
        "shutdown_timeout" => p.shutdown_timeout = need(dur(v)),
        "plan_cache_mode" => {
            p.plan_cache_mode = match text(v).as_str() {
                "force_custom_plan" => PlanCacheMode::ForceCustomPlan,
                "force_generic_plan" => PlanCacheMode::ForceGenericPlan,
                _ => PlanCacheMode::Auto,
            }
        }
        "transaction_timeout" => p.transaction_timeout = need(dur(v)),
        "idle_in_transaction_session_timeout" => {
            p.idle_in_transaction_session_timeout = need(dur(v));
        }
        "client_connection_check_interval" => {
            p.client_connection_check_interval = need(dur(v));
        }
        "tx_warn_after" => p.tx_warn_after = need(dur(v)),
        "check_schema" => p.check_schema = text(v) == "on",
        "stale_cooldown" => p.stale_cooldown = need(dur(v)),
        "stale_cooldown_max" => p.stale_cooldown_max = count32(v, setting, raw, origin)?,
        "stale_pending_expiry" => {
            // "0s" turns pending checks off, as "off" does.
            p.stale_pending_expiry = dur(v).filter(|d| !d.is_zero());
        }
        "stale_pending_max" => p.stale_pending_max = count32(v, setting, raw, origin)?,
        "servers" => {
            p.servers = match text(v).as_str() {
                "several" => Servers::Several,
                "one" => Servers::One,
                _ => Servers::Auto,
            }
        }
        "read_only" => {
            p.read_only = match v {
                Parsed::Bool(b) => b,
                other => unreachable!("{other:?}"),
            }
        }
        other => unreachable!("{other} isn't a pool setting"),
    }
    Ok(())
}

impl PoolSettings {
    fn defaults() -> PoolSettings {
        let mut p = PoolSettings {
            min: AutoCount::Auto,
            max: AutoCount::Auto,
            processes: 1,
            idle_timeout: Duration::ZERO,
            last_idle_timeout: Duration::ZERO,
            max_queries: 0,
            max_lifetime: None,
            hold_warn_after: Duration::ZERO,
            wait_timeout: Duration::ZERO,
            max_holds: AutoCount::Auto,
            lock_timeout: Duration::ZERO,
            statement_timeout: None,
            statement_cache: 0,
            shape_cache: 0,
            shutdown_timeout: Duration::ZERO,
            plan_cache_mode: PlanCacheMode::Auto,
            transaction_timeout: Duration::ZERO,
            idle_in_transaction_session_timeout: Duration::ZERO,
            client_connection_check_interval: Duration::ZERO,
            tx_warn_after: Duration::ZERO,
            check_schema: true,
            stale_cooldown: Duration::ZERO,
            stale_cooldown_max: 0,
            stale_pending_expiry: None,
            stale_pending_max: 0,
            servers: Servers::Auto,
            read_only: false,
        };
        // Every field from its row's default, so the table is the one source.
        for setting in settings::of(Table::Pool).chain(settings::of(Table::Profile)) {
            let raw = default_raw(setting).expect("every pool setting has a default");
            set_pool(&mut p, setting, &raw, &Origin::Default).expect("a default is valid");
        }
        p
    }
}

/// A connection being built, layer by layer.
#[derive(Clone)]
struct Build {
    hosts: String,
    ports: Vec<u16>,
    name: Option<String>,
    user: Option<String>,
    password: Option<Password>,
    sslmode: SslMode,
    sslrootcert: Option<PathBuf>,
    sslcert: Option<PathBuf>,
    sslkey: Option<PathBuf>,
    target_session_attrs: TargetSessionAttrs,
    connect_timeout: Duration,
    application_name: String,
    search_path: String,
    pooler: Pooler,
    unset: Unset,
}

impl Build {
    fn defaults() -> Build {
        let mut b = Build {
            hosts: String::new(),
            ports: Vec::new(),
            name: None,
            user: None,
            password: None,
            sslmode: SslMode::Require,
            sslrootcert: None,
            sslcert: None,
            sslkey: None,
            target_session_attrs: TargetSessionAttrs::Any,
            connect_timeout: Duration::ZERO,
            application_name: String::new(),
            search_path: String::new(),
            pooler: Pooler::None,
            unset: Unset::default(),
        };
        for setting in settings::of(Table::Database) {
            if let Some(raw) = default_raw(setting) {
                b.set(setting, &raw, &Origin::Default)
                    .expect("a default is valid");
            }
        }
        b
    }

    /// Sets one field from `raw`, through its `[database]` row.
    fn set(&mut self, setting: &Setting, raw: &Raw, origin: &Origin) -> Result<(), ConfigError> {
        let setting = row(Table::Database, setting.key);
        let v = parse(setting, raw, origin)?;
        match setting.key {
            "host" => self.hosts = text(v),
            "port" => {
                self.ports = match v {
                    Parsed::Ports(p) => p,
                    other => unreachable!("{other:?}"),
                }
            }
            "name" => self.name = Some(text(v)),
            "user" => self.user = Some(text(v)),
            "password" => self.password = Some(Password(text(v))),
            "sslmode" => self.sslmode = SslMode::parse(&text(v)),
            "sslrootcert" => self.sslrootcert = Some(text(v).into()),
            "sslcert" => self.sslcert = Some(text(v).into()),
            "sslkey" => self.sslkey = Some(text(v).into()),
            "target_session_attrs" => {
                self.target_session_attrs = match text(v).as_str() {
                    "read-write" => TargetSessionAttrs::ReadWrite,
                    "read-only" => TargetSessionAttrs::ReadOnly,
                    _ => TargetSessionAttrs::Any,
                }
            }
            "connect_timeout" => {
                self.connect_timeout = dur(v).expect("connect_timeout can't be off");
            }
            "application_name" => self.application_name = text(v),
            "search_path" => self.search_path = text(v),
            "pooler" => {
                self.pooler = if text(v) == "transaction" {
                    Pooler::Transaction
                } else {
                    Pooler::None
                }
            }
            other => unreachable!("{other} isn't a connection field"),
        }
        Ok(())
    }

    /// Sets every part `url` carries; `origin` names the URL's source.
    fn apply_url(&mut self, url: &str, origin: &Origin) -> Result<(), ConfigError> {
        let source = match origin {
            Origin::File { at, .. } => at.clone(),
            Origin::Env(var) => (*var).to_owned(),
            Origin::Named(name) => name.clone(),
            Origin::Default => "the default URL".to_owned(),
        };
        if let Err(reason) = settings::parse(Kind::Url, &Raw::Str(url.to_owned())) {
            return Err(ConfigError::new(format!("{source}: {reason}")));
        }
        let parts = url::parse(url).map_err(|e| ConfigError::new(format!("{source}: {e}")))?;
        let named = Origin::Named(source);
        for (key, value) in &parts.fields {
            self.set(row(Table::Database, key), &Raw::Str(value.clone()), &named)?;
        }
        Ok(())
    }

    fn finish(self, role: Role) -> Result<Connection, ConfigError> {
        let label = match &role {
            Role::Database => "[database]".to_owned(),
            Role::Migration => "[database.migration]".to_owned(),
            Role::Profile(name) => format!("[pools.{name}]"),
            Role::Url(source) => source.clone(),
        };
        let names: Vec<&str> = self.hosts.split(',').map(str::trim).collect();
        if names.iter().any(|h| h.is_empty()) {
            return Err(ConfigError::new(format!(
                "{label}: `host` has an empty entry in its list"
            )));
        }
        let ports = match self.ports.len() {
            1 => vec![self.ports[0]; names.len()],
            n if n == names.len() => self.ports.clone(),
            n => {
                return Err(ConfigError::new(format!(
                    "{label}: `host` lists {} hosts but `port` lists {n} ports; give one port, \
                     or one per host",
                    names.len()
                )));
            }
        };
        let hosts = names
            .iter()
            .zip(ports)
            .map(|(name, port)| host(name, port))
            .collect();
        let application_name = if self.application_name == "auto" {
            binary_name()
        } else {
            self.application_name
        };
        Ok(Connection {
            hosts,
            name: self.name,
            user: self.user,
            password: self.password,
            sslmode: self.sslmode,
            sslrootcert: self.sslrootcert,
            sslcert: self.sslcert,
            sslkey: self.sslkey,
            target_session_attrs: self.target_session_attrs,
            connect_timeout: self.connect_timeout,
            application_name,
            search_path: self.search_path,
            pooler: self.pooler,
            role,
            unset: self.unset,
        })
    }

    /// Sets `key` from the file's value, or, when it's a placeholder whose
    /// variable is unset, records that for the message a missing required
    /// value gives (R-0061).
    fn set_file(
        &mut self,
        setting: &Setting,
        fv: &FileValue,
        env: &Env<'_>,
    ) -> Result<(), ConfigError> {
        match &fv.raw {
            Some(raw) => self.set(setting, raw, &Origin::file(fv)),
            None => {
                let unset = fv
                    .vars
                    .iter()
                    .filter(|v| env.get(v).is_none())
                    .cloned()
                    .collect();
                self.unset.0.push((setting.key, fv.at.clone(), unset));
                Ok(())
            }
        }
    }

    /// The parsed value of a URL-carried field, for comparing.
    fn value_of(&self, key: &str) -> Option<String> {
        match key {
            "host" => Some(self.hosts.clone()),
            "port" => Some(format!("{:?}", self.ports)),
            "name" => self.name.clone(),
            "user" => self.user.clone(),
            "password" => self.password.as_ref().map(|p| p.0.clone()),
            "sslmode" => Some(self.sslmode.as_str().to_owned()),
            "sslrootcert" => self.sslrootcert.as_ref().map(|p| p.display().to_string()),
            "sslcert" => self.sslcert.as_ref().map(|p| p.display().to_string()),
            "sslkey" => self.sslkey.as_ref().map(|p| p.display().to_string()),
            "target_session_attrs" => Some(format!("{:?}", self.target_session_attrs)),
            "connect_timeout" => Some(format!("{:?}", self.connect_timeout)),
            "application_name" => Some(self.application_name.clone()),
            _ => None,
        }
    }
}

/// One host: a path starting with `/` is a socket directory, or a full socket
/// file path, whose directory and port morm takes (R-0102); anything else is
/// a TCP host.
fn host(name: &str, port: u16) -> Host {
    if name.starts_with('/') {
        let path = Path::new(name);
        if let Some(file) = path.file_name().and_then(|f| f.to_str())
            && let Some(p) = file.strip_prefix(".s.PGSQL.")
            && let Ok(p) = p.parse::<u16>()
        {
            let dir = path.parent().unwrap_or(Path::new("/")).to_path_buf();
            return Host {
                kind: HostKind::Socket(dir),
                port: p,
            };
        }
        return Host {
            kind: HostKind::Socket(PathBuf::from(name)),
            port,
        };
    }
    Host {
        kind: HostKind::Tcp(name.to_owned()),
        port,
    }
}

/// `application_name = "auto"`: the binary's name.
fn binary_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .unwrap_or_else(|| "morm".to_owned())
}

struct Loader<'a> {
    env: &'a Env<'a>,
    tables: &'a FileTables,
    path: &'a str,
}

/// A URL in effect, and whether it came from the variable R-1282 watches.
struct UrlIn {
    url: String,
    origin: Origin,
    from_watched: bool,
}

impl Loader<'_> {
    fn load(&self) -> Result<Config, ConfigError> {
        let (database_build, database_url) = self.database(true)?;
        let database = database_build.clone().finish(Role::Database)?;
        if let Some(url) = &database_url {
            self.warn_overrides(
                &database_build,
                url,
                &self.tables.database,
                "[database]",
                "DATABASE_URL",
                "MORM_DB",
            )?;
        }
        let migration = self.migration(&database_build)?;
        let server = self.server()?;
        let pool = self.pool()?;
        let mut profiles = BTreeMap::new();
        for (name, values) in &self.tables.profiles {
            profiles.insert(
                name.clone(),
                self.profile(name, values, &database_build, &pool, &server)?,
            );
        }
        let pool_env = self.pool_env()?;
        let outbox = self.outbox()?;
        let telemetry = self.telemetry()?;
        let migrations = self.migrations()?;
        let lint = self.lint()?;
        Ok(Config {
            database,
            migration,
            server,
            pool,
            profiles,
            outbox,
            telemetry,
            migrations,
            lint,
            startup_pool: self.env.get("MORM_POOL"),
            pool_env,
            path: self.path.to_owned(),
        })
    }

    /// The URL `[database]` or `[database.migration]` takes: its variable, or
    /// the file's `url`.
    fn url(&self, values: &Values, var: &'static str) -> Option<UrlIn> {
        if let Some(url) = self.env.get(var) {
            return Some(UrlIn {
                url,
                origin: Origin::Env(var),
                from_watched: true,
            });
        }
        let fv = values.get("url")?;
        let Some(Raw::Str(url)) = &fv.raw else {
            return None;
        };
        Some(UrlIn {
            url: url.clone(),
            origin: Origin::file(fv),
            from_watched: fv.whole_var.as_deref() == Some(var),
        })
    }

    /// `[database]`: defaults, then the URL's parts (when `with_url`), then
    /// the file's fields, then `MORM_DB_*`.
    fn database(&self, with_url: bool) -> Result<(Build, Option<(UrlIn, Build)>), ConfigError> {
        let mut b = Build::defaults();
        let mut url_parts = None;
        if with_url && let Some(url) = self.url(&self.tables.database, "DATABASE_URL") {
            let mut only_url = Build::defaults();
            only_url.apply_url(&url.url, &url.origin)?;
            b.apply_url(&url.url, &url.origin)?;
            url_parts = Some((url, only_url));
        }
        for setting in settings::of(Table::Database).filter(|s| s.key != "url") {
            if let Some(fv) = self.tables.database.get(setting.key) {
                b.set_file(setting, fv, self.env)?;
            }
        }
        self.env_layer(&mut b, Table::Database, "MORM_DB_PASSWORD_FILE")?;
        Ok((b, url_parts))
    }

    /// Applies each variable of `table`'s connection fields, and the password
    /// file variable.
    fn env_layer(
        &self,
        b: &mut Build,
        table: Table,
        password_file: &'static str,
    ) -> Result<(), ConfigError> {
        for setting in settings::of(table).filter(|s| s.key != "url") {
            let var = setting.var.expect("every connection field has a variable");
            if let Some(value) = self.env.get(var) {
                b.set(setting, &Raw::Str(value), &Origin::Env(var))?;
            }
        }
        if let Some(path) = self.env.get(password_file) {
            let password_var = if table == Table::Database {
                "MORM_DB_PASSWORD"
            } else {
                "MORM_MIGRATION_PASSWORD"
            };
            if self.env.get(password_var).is_some() {
                return Err(ConfigError::new(format!(
                    "{password_var} and {password_file} are both set; set one"
                )));
            }
            let text = std::fs::read_to_string(&path).map_err(|e| {
                ConfigError::new(format!(
                    "{password_file} names {path}, which can't be read: {e}"
                ))
            })?;
            let text = text
                .strip_suffix('\n')
                .map(|t| t.strip_suffix('\r').unwrap_or(t))
                .unwrap_or(&text);
            if text.is_empty() {
                return Err(ConfigError::new(format!(
                    "{password_file} names {path}, which is empty"
                )));
            }
            b.password = Some(Password(text.to_owned()));
        }
        Ok(())
    }

    /// R-1282: warns once per field written in the file as a value that
    /// overrides a different part of the URL from `var`.
    fn warn_overrides(
        &self,
        effective: &Build,
        url: &(UrlIn, Build),
        values: &Values,
        header: &str,
        var: &str,
        prefix: &str,
    ) -> Result<(), ConfigError> {
        let (url_in, only_url) = url;
        if !url_in.from_watched {
            return Ok(());
        }
        let parts = url::parse(&url_in.url).map_err(ConfigError::new)?;
        for key in settings::URL_PARTS {
            let Some(fv) = values.get(key) else { continue };
            if !fv.literal || parts.get(key).is_none() {
                continue;
            }
            let setting = row(Table::Database, key);
            let field_var = match (header, *key) {
                ("[database.migration]", "user") => "MORM_MIGRATION_USER",
                ("[database.migration]", "password") => "MORM_MIGRATION_PASSWORD",
                _ => setting.var.expect("a URL part has a variable"),
            };
            let overridden = self.env.get(field_var).is_some()
                || (*key == "password"
                    && self.env.get(&format!("{prefix}_PASSWORD_FILE")).is_some());
            if overridden {
                continue;
            }
            let (Some(file), Some(from_url)) = (effective.value_of(key), only_url.value_of(key))
            else {
                continue;
            };
            if file == from_url {
                continue;
            }
            let notice = "the README notice \"A `[database]` value written in `morm.toml` \
                          overrides `DATABASE_URL`\"";
            let advice = format!(
                "to use {var}'s, write it as \"${{{field_var}}}\" or delete the line, or set \
                 {field_var}, which overrides both"
            );
            if *key == "password" {
                warn(format_args!(
                    "{}: {header} `password` is written as a value, which overrides the password \
                     in {var}; see {notice}; {advice}",
                    self.path
                ));
            } else {
                let shown = |v: &str| -> String {
                    match *key {
                        "port" => v.trim_matches(['[', ']']).replace(", ", ","),
                        _ => v.to_owned(),
                    }
                };
                let file_text = match &fv.raw {
                    Some(Raw::Str(s)) => format!("\"{s}\""),
                    Some(Raw::Int(n)) => n.to_string(),
                    _ => shown(&file),
                };
                let url_text = parts.get(key).unwrap_or_default();
                warn(format_args!(
                    "{}: {header} `{key}` = {file_text}, written as a value, overrides the {key} \
                     in {var}, \"{url_text}\"; see {notice}; {advice}",
                    self.path
                ));
            }
        }
        Ok(())
    }

    /// `[database.migration]`: with a URL, that URL's parts over `[database]`'s
    /// own fields and defaults, never `DATABASE_URL`'s; with only a user,
    /// `[database]`'s connection with that login. Either way its own `user`
    /// and `password` win, its variables over its file values.
    fn migration(&self, database: &Build) -> Result<Option<Connection>, ConfigError> {
        let values = &self.tables.migration;
        let url = self.url(values, "MORM_MIGRATION_URL");
        let file_user = values.get("user").and_then(|fv| fv.raw.as_ref());
        let file_password = values.get("password").and_then(|fv| fv.raw.as_ref());
        let env_user = self.env.get("MORM_MIGRATION_USER");
        let env_password = self
            .env
            .get("MORM_MIGRATION_PASSWORD")
            .or_else(|| self.env.get("MORM_MIGRATION_PASSWORD_FILE"));
        let mut b = match &url {
            Some(url) => {
                let (mut b, _) = self.database(false)?;
                b.user = None;
                b.password = None;
                b.unset.clear("user");
                b.unset.clear("password");
                b.apply_url(&url.url, &url.origin)?;
                b
            }
            None if file_user.is_some() || env_user.is_some() => {
                let mut b = database.clone();
                b.user = None;
                b.password = None;
                b.unset.clear("user");
                b.unset.clear("password");
                b
            }
            None if file_password.is_some() || env_password.is_some() => {
                return Err(ConfigError::new(
                    "[database.migration] has a password but no user or url: set `user` in \
                     [database.migration] or MORM_MIGRATION_USER, or `url` or MORM_MIGRATION_URL",
                ));
            }
            None => return Ok(None),
        };
        for key in ["user", "password"] {
            if let Some(fv) = values.get(key) {
                b.set_file(row(Table::Migration, key), fv, self.env)?;
            }
        }
        self.env_layer(&mut b, Table::Migration, "MORM_MIGRATION_PASSWORD_FILE")?;
        if let Some(url) = url {
            let mut only_url = Build::defaults();
            only_url.apply_url(&url.url, &url.origin)?;
            self.warn_overrides(
                &b,
                &(url, only_url),
                values,
                "[database.migration]",
                "MORM_MIGRATION_URL",
                "MORM_MIGRATION",
            )?;
        }
        b.finish(Role::Migration).map(Some)
    }

    /// Defaults, then the file's values, then the variables, for a table of
    /// plain settings, through `set`.
    fn plain<T>(
        &self,
        table: Table,
        values: &Values,
        target: &mut T,
        set: fn(&mut T, &Setting, &Raw, &Origin) -> Result<(), ConfigError>,
    ) -> Result<(), ConfigError> {
        for setting in settings::of(table) {
            if let Some(raw) = default_raw(setting) {
                set(target, setting, &raw, &Origin::Default)?;
            }
            if let Some(fv) = values.get(setting.key)
                && let Some(raw) = &fv.raw
            {
                set(target, setting, raw, &Origin::file(fv))?;
            }
            if let Some(var) = setting.var
                && let Some(value) = self.env.get(var)
            {
                set(target, setting, &Raw::Str(value), &Origin::Env(var))?;
            }
        }
        Ok(())
    }

    fn server(&self) -> Result<Server, ConfigError> {
        let mut s = Server::default();
        self.plain(Table::Server, &self.tables.server, &mut s, set_server)?;
        Ok(s)
    }

    /// `[pool]`: defaults, then the file. `MORM_POOL_*` apply in `open`.
    fn pool(&self) -> Result<PoolSettings, ConfigError> {
        let mut p = PoolSettings::defaults();
        for (key, fv) in &self.tables.pool {
            if let Some(raw) = &fv.raw {
                set_pool(&mut p, row(Table::Pool, key), raw, &Origin::file(fv))?;
            }
        }
        Ok(p)
    }

    /// Each `MORM_POOL_*` variable set, checked now so a bad one fails at load.
    fn pool_env(&self) -> Result<Vec<(&'static Setting, &'static str, String)>, ConfigError> {
        let mut out = Vec::new();
        let mut scratch = PoolSettings::defaults();
        for setting in settings::of(Table::Pool) {
            let var = setting.var.expect("every pool setting has a variable");
            if let Some(value) = self.env.get(var) {
                set_pool(
                    &mut scratch,
                    setting,
                    &Raw::Str(value.clone()),
                    &Origin::Env(var),
                )?;
                out.push((setting, var, value));
            }
        }
        Ok(out)
    }

    fn profile(
        &self,
        name: &str,
        values: &file::ProfileValues,
        database: &Build,
        pool: &PoolSettings,
        server: &Server,
    ) -> Result<Profile, ConfigError> {
        let mut b = database.clone();
        if let Some(fv) = values.values.get("url")
            && let Some(Raw::Str(url)) = &fv.raw
        {
            b.apply_url(url, &Origin::file(fv))?;
        }
        let mut p = pool.clone();
        p.min = AutoCount::Fixed(1);
        for (key, fv) in &values.values {
            if *key == "url" {
                continue;
            }
            if let Some(setting) = settings::find(Table::Database, key) {
                b.set_file(setting, fv, self.env)?;
                continue;
            }
            let Some(raw) = &fv.raw else { continue };
            let setting = settings::find(Table::Pool, key)
                .or_else(|| settings::find(Table::Profile, key))
                .expect("the reader checked the key");
            set_pool(&mut p, setting, raw, &Origin::file(fv))?;
        }
        let server = match &values.server {
            Some(values) => {
                let mut s = Server::default();
                for (key, fv) in values {
                    if let Some(raw) = &fv.raw {
                        set_server(&mut s, row(Table::Server, key), raw, &Origin::file(fv))?;
                    }
                }
                s
            }
            None => server.clone(),
        };
        Ok(Profile {
            connection: b.finish(Role::Profile(name.to_owned()))?,
            pool: p,
            server,
        })
    }

    fn outbox(&self) -> Result<Outbox, ConfigError> {
        let mut o = Outbox {
            batch: 0,
            poll_interval: Duration::ZERO,
            lease: Duration::ZERO,
            max_attempts: 0,
            retention: Duration::ZERO,
        };
        self.plain(
            Table::Outbox,
            &self.tables.outbox,
            &mut o,
            |o, s, raw, origin| {
                let v = parse(s, raw, origin)?;
                match s.key {
                    "batch" => o.batch = count32(v, s, raw, origin)?,
                    "max_attempts" => o.max_attempts = count32(v, s, raw, origin)?,
                    "poll_interval" => o.poll_interval = dur(v).expect("can't be off"),
                    "lease" => o.lease = dur(v).expect("can't be off"),
                    "retention" => o.retention = dur(v).expect("can't be off"),
                    other => unreachable!("{other}"),
                }
                Ok(())
            },
        )?;
        Ok(o)
    }

    fn telemetry(&self) -> Result<Telemetry, ConfigError> {
        let mut t = Telemetry {
            span_sample: Fraction(0.0),
            slow_query: None,
            metrics_interval: Duration::ZERO,
        };
        self.plain(
            Table::Telemetry,
            &self.tables.telemetry,
            &mut t,
            |t, s, raw, origin| {
                let v = parse(s, raw, origin)?;
                match (s.key, v) {
                    ("span_sample", Parsed::Fraction(f)) => t.span_sample = Fraction(f),
                    ("slow_query", v) => t.slow_query = dur(v),
                    ("metrics_interval", v) => t.metrics_interval = dur(v).expect("can't be off"),
                    (other, _) => unreachable!("{other}"),
                }
                Ok(())
            },
        )?;
        Ok(t)
    }

    fn migrations(&self) -> Result<Migrations, ConfigError> {
        let mut m = Migrations {
            dir: PathBuf::new(),
            min_postgres: 0,
            scratch: None,
        };
        self.plain(
            Table::Migrations,
            &self.tables.migrations,
            &mut m,
            |m, s, raw, origin| {
                let v = parse(s, raw, origin)?;
                match s.key {
                    "dir" => m.dir = text(v).into(),
                    "min_postgres" => m.min_postgres = count32(v, s, raw, origin)?,
                    "scratch_url" => {
                        let source = match origin {
                            Origin::Env(var) => (*var).to_owned(),
                            Origin::File { at, .. } => at.clone(),
                            _ => "scratch_url".to_owned(),
                        };
                        m.scratch = Some(Connection::from_url(&text(v), &source)?);
                    }
                    other => unreachable!("{other}"),
                }
                Ok(())
            },
        )?;
        Ok(m)
    }

    fn lint(&self) -> Result<Lint, ConfigError> {
        let mut l = Lint {
            accept: Vec::new(),
            big_table_rows: 0,
            big_table_size: 0,
        };
        self.plain(
            Table::Lint,
            &self.tables.lint,
            &mut l,
            |l, s, raw, origin| {
                match (s.key, parse(s, raw, origin)?) {
                    ("accept", Parsed::List(items)) => l.accept = items,
                    ("big_table_rows", Parsed::Count(n)) => l.big_table_rows = n,
                    ("big_table_size", Parsed::Size(n)) => l.big_table_size = n,
                    (other, v) => unreachable!("{other}: {v:?}"),
                }
                Ok(())
            },
        )?;
        Ok(l)
    }
}

fn set_server(
    s: &mut Server,
    setting: &Setting,
    raw: &Raw,
    origin: &Origin,
) -> Result<(), ConfigError> {
    let v = parse(setting, raw, origin)?;
    match (setting.key, v) {
        ("ram", Parsed::Size(n)) => s.ram = Some(n),
        ("cores", v) => s.cores = Some(count32(v, setting, raw, origin)?),
        (other, v) => unreachable!("{other}: {v:?}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests;
