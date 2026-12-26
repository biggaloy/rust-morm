//! Reading `morm.toml`: every table and key is checked against the settings
//! table, `${VAR}` placeholders are filled in from the environment, and every
//! key the table doesn't hold is refused, naming the key and its table
//! (R-1275), with the plan's own messages for `timezone` (R-1235) and
//! `stale_first_failure_max` (R-1261).

use std::collections::BTreeMap;

use super::settings::{self, Kind, REMOVED, Raw, SETTINGS, TIMEZONE, Table};
use super::{ConfigError, Env};

/// One value written in the file.
#[derive(Clone, Debug)]
pub(crate) struct FileValue {
    /// The value, or `None` when a `${VAR}` it names is unset, which leaves the
    /// setting unset (R-0061).
    pub(crate) raw: Option<Raw>,
    /// Written as a value, with no `${VAR}` in it.
    pub(crate) literal: bool,
    /// The variables its placeholders name, in order.
    pub(crate) vars: Vec<String>,
    /// The one variable it names, when the whole value is `"${VAR}"`.
    pub(crate) whole_var: Option<String>,
    /// Where it's written, such as `morm.toml: [pool] wait_timeout`.
    pub(crate) at: String,
}

/// The values of one table, by key.
pub(crate) type Values = BTreeMap<&'static str, FileValue>;

/// One `[pools.<name>]` profile.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProfileValues {
    pub(crate) values: Values,
    pub(crate) server: Option<Values>,
}

/// Everything the file sets.
#[derive(Clone, Debug, Default)]
pub(crate) struct FileTables {
    pub(crate) database: Values,
    pub(crate) migration: Values,
    pub(crate) server: Values,
    pub(crate) pool: Values,
    pub(crate) profiles: BTreeMap<String, ProfileValues>,
    pub(crate) outbox: Values,
    pub(crate) telemetry: Values,
    pub(crate) migrations: Values,
    pub(crate) lint: Values,
}

/// The tables at the top of the file.
const TOP: &[&str] = &[
    "database",
    "server",
    "pool",
    "pools",
    "outbox",
    "telemetry",
    "migrations",
    "lint",
];

/// Where the shipped file is, for every unknown-key message.
pub(crate) const SHIPPED: &str = "the morm.toml morm ships, crates/morm-core/morm.toml in the \
     morm-core package, lists every setting morm reads, in its table";

/// Reads `text`, the file at `path`.
pub(crate) fn read(path: &str, text: &str, env: &Env<'_>) -> Result<FileTables, ConfigError> {
    let top: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        let at = e
            .span()
            .map(|span| {
                let line = text[..span.start].matches('\n').count() + 1;
                format!(" at line {line}")
            })
            .unwrap_or_default();
        // The error's own Display quotes the line, which could hold a password,
        // so only its message and the line number are given.
        ConfigError::new(format!(
            "{path}: not valid TOML{at}: {}",
            e.message().trim_end()
        ))
    })?;
    let reader = Reader { path, env };
    let mut out = FileTables::default();
    for (key, value) in &top {
        reader.refused_by_name(key, "the top of the file")?;
        if !TOP.contains(&key.as_str()) {
            return Err(reader.unknown_table(key, value));
        }
        let table = reader.table(value, &format!("[{key}]"))?;
        match key.as_str() {
            "database" => {
                for (k, v) in table {
                    if k == "migration" {
                        let migration = reader.table(v, "[database.migration]")?;
                        out.migration = reader.values(
                            migration,
                            &[Table::Migration],
                            "[database.migration]",
                        )?;
                    }
                }
                let rest: toml::Table = table
                    .iter()
                    .filter(|(k, _)| *k != "migration")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                out.database = reader.values(&rest, &[Table::Database], "[database]")?;
            }
            "server" => out.server = reader.values(table, &[Table::Server], "[server]")?,
            "pool" => out.pool = reader.values(table, &[Table::Pool], "[pool]")?,
            "pools" => {
                for (name, profile) in table {
                    let header = format!("[pools.{name}]");
                    reader.refused_by_name(name, "[pools]")?;
                    let profile = reader.table(profile, &header)?;
                    let mut values = ProfileValues::default();
                    if let Some(server) = profile.get("server") {
                        let header = format!("[pools.{name}.server]");
                        // A `server` that isn't a table is a misspelt
                        // `servers`, the pool setting (R-1289): say so.
                        let server = reader.table(server, &header).map_err(|e| {
                            ConfigError::new(format!(
                                "{e}; for how many servers the pool reaches, the setting is \
                                 `servers`, as in servers = \"several\""
                            ))
                        })?;
                        values.server = Some(reader.values(server, &[Table::Server], &header)?);
                    }
                    let rest: toml::Table = profile
                        .iter()
                        .filter(|(k, _)| *k != "server")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    values.values = reader.values(
                        &rest,
                        &[Table::Database, Table::Pool, Table::Profile],
                        &header,
                    )?;
                    out.profiles.insert(name.clone(), values);
                }
            }
            "outbox" => out.outbox = reader.values(table, &[Table::Outbox], "[outbox]")?,
            "telemetry" => {
                out.telemetry = reader.values(table, &[Table::Telemetry], "[telemetry]")?;
            }
            "migrations" => {
                out.migrations = reader.values(table, &[Table::Migrations], "[migrations]")?;
            }
            "lint" => out.lint = reader.values(table, &[Table::Lint], "[lint]")?,
            _ => unreachable!("TOP lists every table"),
        }
    }
    Ok(out)
}

struct Reader<'a> {
    path: &'a str,
    env: &'a Env<'a>,
}

impl Reader<'_> {
    fn table<'v>(
        &self,
        value: &'v toml::Value,
        header: &str,
    ) -> Result<&'v toml::Table, ConfigError> {
        value.as_table().ok_or_else(|| {
            ConfigError::new(format!(
                "{}: {header} must be a table, written as {header} on a line of its own",
                self.path
            ))
        })
    }

    /// The keys the plan refuses by name, wherever they are.
    fn refused_by_name(&self, key: &str, table: &str) -> Result<(), ConfigError> {
        if key == TIMEZONE {
            return Err(ConfigError::new(format!(
                "{}: `timezone` in {table} isn't a setting: morm's sessions always run in UTC, \
                 sending TimeZone = 'UTC' on every connection, and nothing changes it, so a time \
                 zone set here would do nothing. Remove the key; SQL that needs a local time \
                 passes the zone itself, as in `AT TIME ZONE ${{zone: String}}`",
                self.path
            )));
        }
        if key == REMOVED {
            return Err(ConfigError::new(format!(
                "{}: `stale_first_failure_max` in {table} was removed: morm no longer has this \
                 setting, because one epoch per pool now decides which connections a \
                 stale-session failure may replace. Remove the key",
                self.path
            )));
        }
        Ok(())
    }

    fn unknown_table(&self, key: &str, value: &toml::Value) -> ConfigError {
        let what = if value.is_table() { "table" } else { "key" };
        let mut message = format!(
            "{}: unknown {what} `{key}` at the top of the file; morm refuses every table and key \
             it doesn't read",
            self.path
        );
        if let Some(close) = closest(key, TOP.iter().copied()) {
            message.push_str(&format!(". Did you mean [{close}]?"));
        }
        message.push_str(&format!(" ({SHIPPED})"));
        ConfigError::new(message)
    }

    /// Reads one table's keys, each of which must be a row of one of `tables`.
    fn values(
        &self,
        table: &toml::Table,
        tables: &[Table],
        header: &str,
    ) -> Result<Values, ConfigError> {
        let mut out = Values::new();
        for (key, value) in table {
            self.refused_by_name(key, header)?;
            let Some(setting) = tables.iter().find_map(|t| settings::find(*t, key)) else {
                return Err(self.unknown_key(key, value.is_table(), tables, header));
            };
            let at = format!("{}: {header} {key}", self.path);
            let fv = match value {
                toml::Value::String(s) => {
                    let (filled, vars) = interpolate(s, self.env)
                        .map_err(|e| ConfigError::new(format!("{at}: {e}")))?;
                    let whole_var = match vars.as_slice() {
                        [var] if s == &format!("${{{var}}}") => Some(var.clone()),
                        _ => None,
                    };
                    FileValue {
                        raw: filled.map(Raw::Str),
                        literal: vars.is_empty(),
                        vars,
                        whole_var,
                        at,
                    }
                }
                toml::Value::Integer(n) => literal(Raw::Int(*n), at),
                toml::Value::Float(f) => literal(Raw::Float(*f), at),
                toml::Value::Boolean(b) => literal(Raw::Bool(*b), at),
                toml::Value::Array(items) if setting.kind == Kind::List => {
                    self.list(items, &setting.allowed(), at)?
                }
                toml::Value::Table(_) | toml::Value::Array(_) | toml::Value::Datetime(_) => {
                    return Err(ConfigError::new(format!(
                        "{at}: it must be {}",
                        setting.allowed()
                    )));
                }
            };
            out.insert(setting.key, fv);
        }
        Ok(out)
    }

    /// A list of text, each item's `${VAR}` placeholders filled in; a
    /// variable that's unset leaves the setting unset, as for text (R-0061).
    fn list(
        &self,
        items: &[toml::Value],
        allowed: &str,
        at: String,
    ) -> Result<FileValue, ConfigError> {
        let mut out = Vec::with_capacity(items.len());
        let mut vars = Vec::new();
        let mut unset = false;
        for item in items {
            let Some(text) = item.as_str() else {
                return Err(ConfigError::new(format!("{at}: it must be {allowed}")));
            };
            let (filled, named) =
                interpolate(text, self.env).map_err(|e| ConfigError::new(format!("{at}: {e}")))?;
            vars.extend(named);
            match filled {
                Some(f) => out.push(f),
                None => unset = true,
            }
        }
        Ok(FileValue {
            raw: (!unset).then_some(Raw::List(out)),
            literal: vars.is_empty(),
            vars,
            whole_var: None,
            at,
        })
    }

    /// `table` is whether the unknown key holds a table, such as
    /// `[database.migratoin]`.
    fn unknown_key(&self, key: &str, table: bool, tables: &[Table], header: &str) -> ConfigError {
        let mut message = format!(
            "{}: unknown key `{key}` in {header}; morm refuses every key it doesn't read",
            self.path
        );
        // The tables morm reads inside this one: [database.migration] and
        // each profile's [pools.<name>.server].
        let inner: &[&str] = if header == "[database]" {
            &["migration"]
        } else if tables.contains(&Table::Profile) {
            &["server"]
        } else {
            &[]
        };
        let here = SETTINGS
            .iter()
            .filter(|s| tables.contains(&s.table))
            .map(|s| s.key);
        let inside = header.trim_start_matches('[').trim_end_matches(']');
        if table && let Some(close) = closest(key, inner.iter().copied()) {
            message.push_str(&format!(". Did you mean [{inside}.{close}]?"));
        } else if table && header == "[pool]" {
            message.push_str(&format!(
                ". A named pool's profile is a table of [pools]: did you mean [pools.{key}]?"
            ));
        } else if let Some(close) = closest(key, here) {
            message.push_str(&format!(". Did you mean `{close}`?"));
        } else {
            let elsewhere: Vec<&str> = SETTINGS
                .iter()
                .filter(|s| s.key == key && !tables.contains(&s.table))
                .map(|s| s.table.header())
                .collect();
            if !elsewhere.is_empty() {
                message.push_str(&format!(
                    ". `{key}` is a setting of {}, not of {header}",
                    elsewhere.join(" and ")
                ));
            }
        }
        message.push_str(&format!(" ({SHIPPED})"));
        ConfigError::new(message)
    }
}

fn literal(raw: Raw, at: String) -> FileValue {
    FileValue {
        raw: Some(raw),
        literal: true,
        vars: Vec::new(),
        whole_var: None,
        at,
    }
}

/// The message for a `${` with no closing `}`: a value written in the file
/// can't hold a literal `${`, as the shipped file's header says (S10-12).
const LITERAL: &str = "a `${` in it has no closing `}`. Every `${` in a value written in \
     morm.toml starts a `${VAR}` placeholder, so a value can't hold a literal `${`: put such a \
     value in an environment variable, its own MORM_* variable or one this setting names as \
     \"${VAR}\", since a variable's value is used as it is";

/// Fills in every `${VAR}` in `s`. Returns `None` when a variable it names is
/// unset, which leaves the setting unset (R-0061), and the variables named.
pub(crate) fn interpolate(s: &str, env: &Env<'_>) -> Result<(Option<String>, Vec<String>), String> {
    let mut out = String::with_capacity(s.len());
    let mut vars = Vec::new();
    let mut unset = false;
    let mut rest = s;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find('}').ok_or(LITERAL)?;
        let name = &after[..end];
        let valid = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err("a `${...}` in it doesn't name a variable: letters, digits and _".into());
        }
        match env.get(name) {
            Some(value) => out.push_str(&value),
            None => unset = true,
        }
        vars.push(name.to_owned());
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(((!unset).then_some(out), vars))
}

/// The candidate closest to `key`, when it's close enough to be a misspelling.
pub(crate) fn closest<'c>(key: &str, candidates: impl Iterator<Item = &'c str>) -> Option<&'c str> {
    let limit = if key.chars().count() >= 5 { 2 } else { 1 };
    candidates
        .map(|c| (distance(key, c), c))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c)
}

/// The edit distance between `a` and `b`, counting a swap of two neighbours as
/// one edit.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}
