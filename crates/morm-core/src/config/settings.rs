//! The one table of every setting morm reads (R-1273).
//!
//! Each row holds the table, the key, the default, the environment variable
//! and the allowed values or bounds. The loader parses and validates every
//! value through its row, refuses every key that has none, and the test of the
//! shipped `morm.toml` (T-0320) reads the same rows, so the file, the loader
//! and the tests can't disagree. A step that adds a setting adds its row here
//! and its line in `crates/morm-core/morm.toml` in the same PR.

use std::fmt::{self, Write as _};
use std::time::Duration;

/// A table of `morm.toml`, as the settings table places each row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Table {
    /// `[database]`: the connection.
    Database,
    /// `[database.migration]`: the owner role's login.
    Migration,
    /// `[server]`: the database server, which SQL can't report.
    Server,
    /// `[pool]`: the pool's settings.
    Pool,
    /// `[pools.<name>]`'s own keys, beside every `[database]` field and every
    /// `[pool]` setting, which a profile may set too.
    Profile,
    /// `[outbox]`.
    Outbox,
    /// `[telemetry]`.
    Telemetry,
    /// `[migrations]`.
    Migrations,
    /// `[lint]`: `morm-admin mgr lint`'s accepted findings and bounds.
    Lint,
}

impl Table {
    /// The table as `morm.toml` writes it, such as `[pool]`.
    pub const fn header(self) -> &'static str {
        match self {
            Table::Database => "[database]",
            Table::Migration => "[database.migration]",
            Table::Server => "[server]",
            Table::Pool => "[pool]",
            Table::Profile => "[pools.<name>]",
            Table::Outbox => "[outbox]",
            Table::Telemetry => "[telemetry]",
            Table::Migrations => "[migrations]",
            Table::Lint => "[lint]",
        }
    }
}

/// What a setting's value may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A `postgres://` or `postgresql://` URL.
    Url,
    /// Any text.
    Text,
    /// Any text, never logged or shown.
    Secret,
    /// A `search_path`: schema names, comma-separated, as Postgres's list
    /// syntax reads them (`config::search_path`), with no ASCII control
    /// character (U+0000 to U+001F, or U+007F), which Postgres would read as
    /// the end of the value in the `options` startup parameter (R-0109). A C1
    /// control character, such as U+0085, is allowed: a value holding one is
    /// non-ASCII, so it's set just after login, never in `options`.
    SearchPath,
    /// A file or directory path.
    Path,
    /// A Unix socket directory or a hostname, or several, comma-separated.
    Hosts,
    /// A port, or one per host, comma-separated.
    Port,
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A duration with a unit, such as `"5s"`, within bounds, and `"off"`
    /// where `off` is true.
    Duration {
        /// The shortest allowed.
        min: Duration,
        /// The longest allowed, if bounded.
        max: Option<Duration>,
        /// Whether `"off"` is allowed.
        off: bool,
    },
    /// A whole number within bounds.
    Count {
        /// The smallest allowed.
        min: u64,
        /// The largest allowed, if bounded.
        max: Option<u64>,
    },
    /// `"auto"` or a whole number within bounds.
    AutoCount {
        /// The smallest allowed.
        min: u64,
        /// The largest allowed, if bounded.
        max: Option<u64>,
    },
    /// A size such as `"8G"`.
    Size,
    /// A number from 0 to 1.
    Fraction,
    /// `true` or `false`.
    Bool,
    /// A list of text, each item in quotes and not empty.
    List,
}

/// One row of the table: one setting morm reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// The table it's in.
    pub table: Table,
    /// Its key.
    pub key: &'static str,
    /// Its default, written as TOML, as the shipped `morm.toml` writes it; `None`
    /// for a setting with no default.
    pub default: Option<&'static str>,
    /// The environment variable that overrides it, if any.
    pub var: Option<&'static str>,
    /// What its value may be.
    pub kind: Kind,
    /// R-0060's value, where R-0060 shows it only as an example: `[database]`'s
    /// `name`, `user` and `password`, `[server]`'s `ram` and `cores`, and the
    /// keys the commented-out profiles show.
    pub example: Option<&'static str>,
    /// What it does and when to change it, for the shipped file's comment.
    pub about: &'static str,
}

impl Setting {
    /// A connection field a URL can also carry, written in the shipped file as
    /// the `${VAR}` placeholder of its own variable (R-1273).
    pub fn url_part(&self) -> bool {
        matches!(self.table, Table::Database | Table::Migration) && URL_PARTS.contains(&self.key)
    }

    /// The value the shipped `morm.toml` writes for it, or `None` when it
    /// writes it commented out.
    pub fn file_value(&self) -> Option<String> {
        match (self.url_part() || self.default.is_none(), self.var) {
            (true, Some(var)) => Some(format!("\"${{{var}}}\"")),
            (true, None) => None,
            (false, _) => self.default.map(str::to_owned),
        }
    }

    /// The allowed values or range, in words.
    pub fn allowed(&self) -> String {
        allowed(self.kind)
    }

    /// The comment line the shipped file writes above the setting, giving its
    /// default, an example where R-0060 shows one, its allowed values or range
    /// and its variable, as T-0320 checks.
    pub fn facts(&self) -> String {
        let mut line = String::from("# Default: ");
        line.push_str(self.default.unwrap_or("none"));
        line.push('.');
        if self.url_part() || self.example.is_some() {
            let example = self.example.or(self.default);
            if let Some(example) = example {
                let _ = write!(line, " Example: {example}.");
            }
        }
        let _ = write!(line, " Allowed: {}.", self.allowed());
        let _ = write!(line, " Variable: {}.", self.var.unwrap_or("none"));
        line
    }
}

/// The `[database]` fields a URL can also carry.
pub const URL_PARTS: &[&str] = &[
    "host",
    "port",
    "name",
    "user",
    "password",
    "sslmode",
    "sslrootcert",
    "sslcert",
    "sslkey",
    "target_session_attrs",
    "connect_timeout",
    "application_name",
];

/// The `sslmode` values, weakest first.
pub const SSLMODES: &[&str] = &["disable", "prefer", "require", "verify-ca", "verify-full"];

const MS: Duration = Duration::from_millis(1);
const TEN_MINUTES: Duration = Duration::from_secs(600);

const fn dur(min: Duration, max: Option<Duration>, off: bool) -> Kind {
    Kind::Duration { min, max, off }
}

const fn count(min: u64, max: Option<u64>) -> Kind {
    Kind::Count { min, max }
}

const fn row(
    table: Table,
    key: &'static str,
    default: Option<&'static str>,
    var: Option<&'static str>,
    kind: Kind,
    about: &'static str,
) -> Setting {
    Setting {
        table,
        key,
        default,
        var,
        kind,
        example: None,
        about,
    }
}

const fn example(mut setting: Setting, value: &'static str) -> Setting {
    setting.example = Some(value);
    setting
}

use Table::{Database, Lint, Migration, Migrations, Outbox, Pool, Profile, Server, Telemetry};

/// Every setting morm reads, grouped by table in R-0060's order.
pub const SETTINGS: &[Setting] = &[
    // [database]
    row(
        Database,
        "url",
        None,
        Some("DATABASE_URL"),
        Kind::Url,
        "The database URL. The separate fields below override its parts wherever each is set.",
    ),
    row(
        Database,
        "host",
        Some("\"/var/run/postgresql\""),
        Some("MORM_DB_HOST"),
        Kind::Hosts,
        "A Unix socket directory, starting with /, or a hostname using TCP; several, comma-separated, are tried in order. Arch and Manjaro usually use /run/postgresql.",
    ),
    row(
        Database,
        "port",
        Some("5432"),
        Some("MORM_DB_PORT"),
        Kind::Port,
        "The port; the socket file is <host>/.s.PGSQL.<port>, so it matters for a socket too.",
    ),
    example(
        row(
            Database,
            "name",
            None,
            Some("MORM_DB_NAME"),
            Kind::Text,
            "The database name. Required, here, in its variable or in the URL.",
        ),
        "\"app\"",
    ),
    example(
        row(
            Database,
            "user",
            None,
            Some("MORM_DB_USER"),
            Kind::Text,
            "The user. Required; no password is needed with peer auth on a Unix socket.",
        ),
        "\"app\"",
    ),
    example(
        row(
            Database,
            "password",
            None,
            Some("MORM_DB_PASSWORD"),
            Kind::Secret,
            "The password: keep it in the environment, or set MORM_DB_PASSWORD_FILE to a file holding it. Never logged.",
        ),
        "\"${MORM_DB_PASSWORD}\"",
    ),
    row(
        Database,
        "sslmode",
        Some("\"require\""),
        Some("MORM_DB_SSLMODE"),
        Kind::Choice(SSLMODES),
        "TLS for a TCP host; a Unix socket never uses TLS, whatever this says. Every mode but disable and prefer needs morm's tls feature for a TCP host.",
    ),
    row(
        Database,
        "sslrootcert",
        None,
        Some("MORM_DB_SSLROOTCERT"),
        Kind::Path,
        "The CA certificate file verify-ca and verify-full check the server against; with require or prefer, setting it checks the chain too.",
    ),
    row(
        Database,
        "sslcert",
        None,
        Some("MORM_DB_SSLCERT"),
        Kind::Path,
        "A client certificate file, for a server that asks for one.",
    ),
    row(
        Database,
        "sslkey",
        None,
        Some("MORM_DB_SSLKEY"),
        Kind::Path,
        "The client certificate's key file.",
    ),
    row(
        Database,
        "target_session_attrs",
        Some("\"any\""),
        Some("MORM_DB_TARGET_SESSION_ATTRS"),
        Kind::Choice(&["any", "read-write", "read-only"]),
        "\"read-write\" finds the primary among several hosts.",
    ),
    row(
        Database,
        "connect_timeout",
        Some("\"5s\""),
        Some("MORM_DB_CONNECT_TIMEOUT"),
        dur(MS, None, false),
        "The longest an open may take on each host, TLS and login included.",
    ),
    row(
        Database,
        "application_name",
        Some("\"auto\""),
        Some("MORM_DB_APPLICATION_NAME"),
        Kind::Text,
        "Shows in pg_stat_activity; \"auto\" is the binary's name.",
    ),
    row(
        Database,
        "search_path",
        Some("\"public\""),
        Some("MORM_DB_SEARCH_PATH"),
        Kind::SearchPath,
        "Set on every connection, so another role can't shadow a table or function through a schema earlier in the path: at login, or just after it, one round trip more, for a value holding a non-ASCII character. Set just after login, it isn't the session's reset value: RESET search_path, RESET ALL or DISCARD ALL in your own SQL puts that connection back on the role's search_path, so set the role's to the same value, or use ASCII schema names. With pooler = \"transaction\" it isn't sent, and the role's own applies: set it with ALTER ROLE ... SET search_path.",
    ),
    row(
        Database,
        "pooler",
        Some("\"none\""),
        Some("MORM_DB_POOLER"),
        Kind::Choice(&["none", "transaction"]),
        "\"transaction\" when connecting through PgBouncer in transaction mode.",
    ),
    // [database.migration]
    row(
        Migration,
        "url",
        None,
        Some("MORM_MIGRATION_URL"),
        Kind::Url,
        "The owner role's full URL, so the app can run with fewer privileges.",
    ),
    row(
        Migration,
        "user",
        None,
        Some("MORM_MIGRATION_USER"),
        Kind::Text,
        "The owner role's user, on [database]'s host and database when no url is set.",
    ),
    row(
        Migration,
        "password",
        None,
        Some("MORM_MIGRATION_PASSWORD"),
        Kind::Secret,
        "The owner role's password, or MORM_MIGRATION_PASSWORD_FILE naming a file holding it. Never logged.",
    ),
    // [server]
    example(
        row(
            Server,
            "ram",
            None,
            Some("MORM_SERVER_RAM"),
            Kind::Size,
            "The database server's memory, which SQL can't report; unset describes no server.",
        ),
        "\"8G\"",
    ),
    example(
        row(
            Server,
            "cores",
            None,
            Some("MORM_SERVER_CORES"),
            count(1, None),
            "The database server's CPU cores; [pool] min's \"auto\" is 2 x this, or of this machine if unset.",
        ),
        "4",
    ),
    // [pool]
    row(
        Pool,
        "min",
        Some("\"auto\""),
        Some("MORM_POOL_MIN"),
        Kind::AutoCount { min: 1, max: None },
        "Connections kept open; \"auto\" is 2 x [server] cores, or of this machine if unset. A [pools.<name>] profile's min defaults to 1, not to this.",
    ),
    row(
        Pool,
        "max",
        Some("\"auto\""),
        Some("MORM_POOL_MAX"),
        Kind::AutoCount { min: 1, max: None },
        "The most connections; \"auto\" is 10 x min.",
    ),
    row(
        Pool,
        "processes",
        Some("1"),
        Some("MORM_POOL_PROCESSES"),
        count(1, None),
        "App processes sharing this database.",
    ),
    row(
        Pool,
        "idle_timeout",
        Some("\"5m\""),
        Some("MORM_POOL_IDLE_TIMEOUT"),
        dur(MS, None, false),
        "The pool shrinks to 1 connection after this long idle.",
    ),
    row(
        Pool,
        "last_idle_timeout",
        Some("\"1h\""),
        Some("MORM_POOL_LAST_IDLE_TIMEOUT"),
        dur(MS, None, false),
        "Then it closes the last one.",
    ),
    row(
        Pool,
        "max_queries",
        Some("50000"),
        Some("MORM_POOL_MAX_QUERIES"),
        count(0, None),
        "Queries before a connection is replaced; 0 is no limit.",
    ),
    row(
        Pool,
        "max_lifetime",
        Some("\"off\""),
        Some("MORM_POOL_MAX_LIFETIME"),
        dur(MS, None, true),
        "The longest a connection lives.",
    ),
    row(
        Pool,
        "hold_warn_after",
        Some("\"1h\""),
        Some("MORM_POOL_HOLD_WARN_AFTER"),
        dur(MS, None, false),
        "Warn about a db.hold() connection held longer than this.",
    ),
    row(
        Pool,
        "wait_timeout",
        Some("\"5s\""),
        Some("MORM_POOL_WAIT_TIMEOUT"),
        dur(MS, None, false),
        "The longest wait for a connection; it can't be off.",
    ),
    row(
        Pool,
        "max_holds",
        Some("\"auto\""),
        Some("MORM_POOL_MAX_HOLDS"),
        Kind::AutoCount { min: 1, max: None },
        "The most db.hold() connections at once; \"auto\" is max / 4, at least 1.",
    ),
    row(
        Pool,
        "lock_timeout",
        Some("\"5s\""),
        Some("MORM_POOL_LOCK_TIMEOUT"),
        dur(MS, None, false),
        "The longest wait for one lock.",
    ),
    row(
        Pool,
        "statement_timeout",
        Some("\"off\""),
        Some("MORM_POOL_STATEMENT_TIMEOUT"),
        dur(MS, None, true),
        "The longest single statement.",
    ),
    row(
        Pool,
        "statement_cache",
        Some("256"),
        Some("MORM_POOL_STATEMENT_CACHE"),
        count(0, None),
        "Prepared compile-time statements per connection; 0 turns the cache off.",
    ),
    row(
        Pool,
        "shape_cache",
        Some("128"),
        Some("MORM_POOL_SHAPE_CACHE"),
        count(0, None),
        "Prepared runtime-built statements per connection; 0 turns the cache off.",
    ),
    row(
        Pool,
        "shutdown_timeout",
        Some("\"30s\""),
        Some("MORM_POOL_SHUTDOWN_TIMEOUT"),
        dur(Duration::ZERO, None, false),
        "db.close() waits this long.",
    ),
    row(
        Pool,
        "plan_cache_mode",
        Some("\"auto\""),
        Some("MORM_POOL_PLAN_CACHE_MODE"),
        Kind::Choice(&["auto", "force_custom_plan", "force_generic_plan"]),
        "Postgres's plan_cache_mode for morm's statements.",
    ),
    row(
        Pool,
        "transaction_timeout",
        Some("\"30s\""),
        Some("MORM_POOL_TRANSACTION_TIMEOUT"),
        dur(MS, None, false),
        "The longest db.transaction.",
    ),
    row(
        Pool,
        "idle_in_transaction_session_timeout",
        Some("\"1m\""),
        Some("MORM_POOL_IDLE_IN_TRANSACTION_SESSION_TIMEOUT"),
        dur(MS, None, false),
        "Postgres ends a session idle in a transaction this long.",
    ),
    row(
        Pool,
        "client_connection_check_interval",
        Some("\"5s\""),
        Some("MORM_POOL_CLIENT_CONNECTION_CHECK_INTERVAL"),
        dur(MS, None, false),
        "How often Postgres checks that the client is still there during a long query.",
    ),
    row(
        Pool,
        "tx_warn_after",
        Some("\"1s\""),
        Some("MORM_POOL_TX_WARN_AFTER"),
        dur(MS, None, false),
        "Warn about a transaction open longer than this.",
    ),
    row(
        Pool,
        "check_schema",
        Some("\"on\""),
        Some("MORM_POOL_CHECK_SCHEMA"),
        Kind::Choice(&["on", "off"]),
        "Checks at pool start that the database matches the models.",
    ),
    row(
        Pool,
        "stale_cooldown",
        Some("\"60s\""),
        Some("MORM_POOL_STALE_COOLDOWN"),
        dur(Duration::from_secs(1), Some(TEN_MINUTES), false),
        "One window for pool-wide stale repairs, the epoch, the pooler cool-down.",
    ),
    row(
        Pool,
        "stale_cooldown_max",
        Some("64"),
        Some("MORM_POOL_STALE_COOLDOWN_MAX"),
        count(1, Some(4096)),
        "Cool-down entries per pool; it matters only behind a pooler.",
    ),
    row(
        Pool,
        "stale_pending_expiry",
        Some("\"60s\""),
        Some("MORM_POOL_STALE_PENDING_EXPIRY"),
        dur(Duration::ZERO, Some(TEN_MINUTES), true),
        "How long a pending entry keeps a stale statement fresh.",
    ),
    row(
        Pool,
        "stale_pending_max",
        Some("64"),
        Some("MORM_POOL_STALE_PENDING_MAX"),
        count(0, Some(4096)),
        "Pending entries per pool.",
    ),
    row(
        Pool,
        "servers",
        Some("\"auto\""),
        Some("MORM_POOL_SERVERS"),
        Kind::Choice(&["auto", "several", "one"]),
        "How many servers the pool reaches: \"auto\" counts a read_only pool, or a host list without target_session_attrs = \"read-write\", as several.",
    ),
    // [pools.<name>]'s own keys
    example(
        row(
            Profile,
            "read_only",
            Some("false"),
            None,
            Kind::Bool,
            "A pool of read replicas.",
        ),
        "true",
    ),
    // [outbox]
    row(
        Outbox,
        "batch",
        Some("100"),
        Some("MORM_OUTBOX_BATCH"),
        count(1, None),
        "Events claimed at once.",
    ),
    row(
        Outbox,
        "poll_interval",
        Some("\"1s\""),
        Some("MORM_OUTBOX_POLL_INTERVAL"),
        dur(MS, None, false),
        "How often the worker looks for events.",
    ),
    row(
        Outbox,
        "lease",
        Some("\"60s\""),
        Some("MORM_OUTBOX_LEASE"),
        dur(MS, None, false),
        "A crashed worker's events return after this.",
    ),
    row(
        Outbox,
        "max_attempts",
        Some("10"),
        Some("MORM_OUTBOX_MAX_ATTEMPTS"),
        count(1, None),
        "Deliveries tried before an event is marked failed.",
    ),
    row(
        Outbox,
        "retention",
        Some("\"7d\""),
        Some("MORM_OUTBOX_RETENTION"),
        dur(MS, None, false),
        "How long delivered events are kept.",
    ),
    // [telemetry]
    row(
        Telemetry,
        "span_sample",
        Some("0.01"),
        Some("MORM_TELEMETRY_SPAN_SAMPLE"),
        Kind::Fraction,
        "The share of queries that get a span: 0 is none, 1 all.",
    ),
    row(
        Telemetry,
        "slow_query",
        Some("\"250ms\""),
        Some("MORM_TELEMETRY_SLOW_QUERY"),
        dur(MS, None, true),
        "Always report queries slower than this, pool wait included.",
    ),
    row(
        Telemetry,
        "metrics_interval",
        Some("\"10s\""),
        Some("MORM_TELEMETRY_METRICS_INTERVAL"),
        dur(MS, None, false),
        "How often metrics are published.",
    ),
    // [migrations]
    row(
        Migrations,
        "dir",
        Some("\"morm-migrations\""),
        Some("MORM_MIGRATIONS_DIR"),
        Kind::Path,
        "The migrations directory.",
    ),
    row(
        Migrations,
        "min_postgres",
        Some("15"),
        None,
        count(15, None),
        "The oldest Postgres major version the migrations must run on.",
    ),
    row(
        Migrations,
        "scratch_url",
        None,
        Some("MORM_SCRATCH_URL"),
        Kind::Url,
        "A Postgres where makemigrations may CREATE DATABASE; never staging or production.",
    ),
    // [lint]
    row(
        Lint,
        "accept",
        Some("[]"),
        None,
        Kind::List,
        "Findings the project has accepted, each by the key lint prints, <rule>:<subject>; lint leaves them out.",
    ),
    row(
        Lint,
        "big_table_rows",
        Some("10000"),
        Some("MORM_LINT_BIG_TABLE_ROWS"),
        count(0, None),
        "With --url, a table of this many estimated rows or more is big enough for lint's statement findings on it.",
    ),
    row(
        Lint,
        "big_table_size",
        Some("\"10M\""),
        Some("MORM_LINT_BIG_TABLE_SIZE"),
        Kind::Size,
        "With --url, so is a table of this size or more, its indexes and TOAST included.",
    ),
];

/// The settings of one table, in the table's order.
pub fn of(table: Table) -> impl Iterator<Item = &'static Setting> {
    SETTINGS.iter().filter(move |s| s.table == table)
}

/// The row for `key` in `table`.
pub fn find(table: Table, key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.table == table && s.key == key)
}

/// The allowed values or range of a kind, in words.
pub fn allowed(kind: Kind) -> String {
    match kind {
        Kind::Url => "a postgres:// or postgresql:// URL".into(),
        Kind::Text => "any text".into(),
        Kind::Secret => "any text, never logged".into(),
        Kind::SearchPath => {
            "schema names, comma-separated, a name holding a space, comma or capital in double \
             quotes, with no tab, newline or other ASCII control character (U+0000 to U+001F, \
             or U+007F)"
                .into()
        }
        Kind::Path => "a file or directory path".into(),
        Kind::Hosts => {
            "a socket directory starting with / or a hostname, or several, comma-separated".into()
        }
        Kind::Port => "a port from 1 to 65535, or one per host, comma-separated".into(),
        Kind::Choice(words) => one_of(words),
        Kind::Duration { min, max, off } => {
            let mut s = String::from("a duration with a unit, ms, s, m, h or d, ");
            match max {
                Some(max) => {
                    let _ = write!(s, "from {} to {}", Show(min), Show(max));
                }
                None => {
                    let _ = write!(s, "{} or more", Show(min));
                }
            }
            if off {
                s.push_str(", or \"off\"");
            }
            s
        }
        Kind::Count { min, max } => whole(min, max),
        Kind::AutoCount { min, max } => format!("\"auto\" or {}", whole(min, max)),
        Kind::Size => "a size with a unit, K, M, G or T, such as \"512M\" or \"8G\"".into(),
        Kind::Fraction => "a number from 0 to 1".into(),
        Kind::Bool => "true or false".into(),
        Kind::List => {
            "a list of text, each in quotes, such as [\"redundant-index:public.t.t_a\"]".into()
        }
    }
}

fn whole(min: u64, max: Option<u64>) -> String {
    match max {
        Some(max) => format!("a whole number from {min} to {max}"),
        None => format!("a whole number, {min} or more"),
    }
}

fn one_of(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// A duration written the way `morm.toml` writes one, in its largest whole
/// unit: `500ms`, `5s`, `10m`.
pub struct Show(pub Duration);

impl fmt::Display for Show {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = self.0.as_millis();
        for (unit, size) in [
            ("d", 86_400_000),
            ("h", 3_600_000),
            ("m", 60_000),
            ("s", 1000),
        ] {
            if ms >= size && ms.is_multiple_of(size) {
                return write!(f, "{}{unit}", ms / size);
            }
        }
        if ms == 0 {
            return f.write_str("0s");
        }
        write!(f, "{ms}ms")
    }
}

/// A raw value before it's parsed: a TOML scalar, or text from a variable.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Raw {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    List(Vec<String>),
}

/// A parsed value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Parsed {
    Text(String),
    Duration(Option<Duration>),
    Count(u64),
    Auto(Option<u64>),
    Size(u64),
    Fraction(f64),
    Bool(bool),
    Ports(Vec<u16>),
    List(Vec<String>),
}

/// Parses `raw` as `kind`, or says why it isn't allowed, without repeating the
/// value, so a secret never reaches a message.
pub(crate) fn parse(kind: Kind, raw: &Raw) -> Result<Parsed, String> {
    let text = match raw {
        Raw::Str(s) => Some(s.as_str()),
        _ => None,
    };
    match kind {
        Kind::Url => match text {
            Some(s) if s.starts_with("postgres://") || s.starts_with("postgresql://") => {
                Ok(Parsed::Text(s.to_owned()))
            }
            Some(_) => Err("a URL must start with postgres:// or postgresql://".into()),
            None => Err("a URL is text, in quotes".into()),
        },
        Kind::Text | Kind::Secret | Kind::Path | Kind::Hosts => match text {
            Some("") => Err("it can't be empty".into()),
            Some(s) => Ok(Parsed::Text(s.to_owned())),
            None => Err("it's text, in quotes".into()),
        },
        Kind::SearchPath => match text {
            Some("") => Err("it can't be empty".into()),
            Some(s) => match s.chars().find(char::is_ascii_control) {
                // Postgres splits the options startup parameter at every
                // whitespace character, so a tab or a newline would end the
                // value there and start another setting.
                Some(c) => Err(format!(
                    "it holds an ASCII control character, U+{:04X}, which would end the value early \
                     and let the rest change other settings; a schema name needs none",
                    u32::from(c)
                )),
                None => match super::search_path::parse(s) {
                    Ok(_) => Ok(Parsed::Text(s.to_owned())),
                    Err(e) => Err(e.to_string()),
                },
            },
            None => Err("it's text, in quotes".into()),
        },
        Kind::Port => {
            let ports = match raw {
                Raw::Int(n) => vec![port(&n.to_string())?],
                Raw::Str(s) => s
                    .split(',')
                    .map(|p| port(p.trim()))
                    .collect::<Result<_, _>>()?,
                _ => return Err("a port is a whole number".into()),
            };
            Ok(Parsed::Ports(ports))
        }
        Kind::Choice(words) => match text {
            Some(s) if words.contains(&s) => Ok(Parsed::Text(s.to_owned())),
            _ => Err(format!("it must be {}", one_of(words))),
        },
        Kind::Duration { min, max, off } => {
            let s = match raw {
                Raw::Str(s) => s.as_str(),
                Raw::Int(_) | Raw::Float(_) => {
                    return Err(
                        "a duration needs a unit, such as \"5s\"; a bare number isn't one".into(),
                    );
                }
                Raw::Bool(_) | Raw::List(_) => {
                    return Err("a duration is text, such as \"5s\"".into());
                }
            };
            if s == "off" {
                return if off {
                    Ok(Parsed::Duration(None))
                } else {
                    Err("it can't be \"off\"".into())
                };
            }
            let d = duration(s)?;
            if d < min || max.is_some_and(|max| d > max) {
                return Err(format!("it's out of range: {}", allowed(kind)));
            }
            Ok(Parsed::Duration(Some(d)))
        }
        Kind::Count { min, max } => Ok(Parsed::Count(whole_number(raw, min, max, kind)?)),
        Kind::AutoCount { min, max } => {
            if text == Some("auto") {
                return Ok(Parsed::Auto(None));
            }
            Ok(Parsed::Auto(Some(whole_number(raw, min, max, kind)?)))
        }
        Kind::Size => match text {
            Some(s) => size(s).map(Parsed::Size),
            None => Err("a size is text with a unit, such as \"8G\"".into()),
        },
        Kind::Fraction => {
            let v = match raw {
                Raw::Float(f) => *f,
                Raw::Int(n) => *n as f64,
                Raw::Str(s) => s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "it isn't a number".to_owned())?,
                Raw::Bool(_) | Raw::List(_) => return Err("it isn't a number".into()),
            };
            if !(0.0..=1.0).contains(&v) {
                return Err("it must be from 0 to 1".into());
            }
            Ok(Parsed::Fraction(v))
        }
        Kind::Bool => match raw {
            Raw::Bool(b) => Ok(Parsed::Bool(*b)),
            Raw::Str(s) if s == "true" => Ok(Parsed::Bool(true)),
            Raw::Str(s) if s == "false" => Ok(Parsed::Bool(false)),
            _ => Err("it must be true or false".into()),
        },
        Kind::List => match raw {
            Raw::List(items) if items.iter().any(String::is_empty) => {
                Err("an item can't be empty".into())
            }
            Raw::List(items) => Ok(Parsed::List(items.clone())),
            _ => Err(format!("it must be {}", allowed(kind))),
        },
    }
}

fn port(s: &str) -> Result<u16, String> {
    match s.parse::<u16>() {
        Ok(p) if p > 0 => Ok(p),
        _ => Err("a port is a whole number from 1 to 65535".into()),
    }
}

fn whole_number(raw: &Raw, min: u64, max: Option<u64>, kind: Kind) -> Result<u64, String> {
    let n = match raw {
        Raw::Int(n) => u64::try_from(*n).map_err(|_| format!("it must be {}", allowed(kind)))?,
        Raw::Str(s) => s
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("it must be {}", allowed(kind)))?,
        _ => return Err(format!("it must be {}", allowed(kind))),
    };
    if n < min || max.is_some_and(|max| n > max) {
        return Err(format!("it's out of range: {}", allowed(kind)));
    }
    Ok(n)
}

/// Parses `"250ms"`, `"5s"`, `"5m"`, `"1h"` or `"7d"`.
pub(crate) fn duration(s: &str) -> Result<Duration, String> {
    let split = s
        .find(|c: char| !c.is_ascii_digit())
        .ok_or("a duration needs a unit, such as \"5s\"; a bare number isn't one")?;
    let (digits, unit) = s.split_at(split);
    let n: u64 = digits
        .parse()
        .map_err(|_| "a duration is a whole number and a unit, such as \"5s\"".to_owned())?;
    let ms_per = match unit {
        "ms" => 1,
        "s" => 1000,
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        _ => return Err("a duration's unit is ms, s, m, h or d, such as \"5s\"".into()),
    };
    n.checked_mul(ms_per)
        .map(Duration::from_millis)
        .ok_or_else(|| "the duration is too long".to_owned())
}

/// Parses `"512M"` or `"8G"`, in powers of 1024.
fn size(s: &str) -> Result<u64, String> {
    let bad = || "a size is a whole number and a unit, K, M, G or T, such as \"8G\"".to_owned();
    let split = s.find(|c: char| !c.is_ascii_digit()).ok_or_else(bad)?;
    let (digits, unit) = s.split_at(split);
    let n: u64 = digits.parse().map_err(|_| bad())?;
    let shift = match unit {
        "K" => 10,
        "M" => 20,
        "G" => 30,
        "T" => 40,
        _ => return Err(bad()),
    };
    n.checked_mul(1 << shift).ok_or_else(bad)
}

/// The keys the plan refuses by name, with their own messages (R-1235,
/// R-1261, R-1275).
pub(crate) const TIMEZONE: &str = "timezone";
/// The removed setting (R-1261).
pub(crate) const REMOVED: &str = "stale_first_failure_max";
