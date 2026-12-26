//! The config loader's tests: the shipped `morm.toml` against the plan and the
//! settings table (T-0320), and every rule the loader follows, with the
//! environment given as a list, so no test touches the process's.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use super::settings::{self, Kind, SETTINGS, Setting, Table};
use super::*;
use crate::warn::Capture;

const SHIPPED: &str = include_str!("../../morm.toml");

fn env_of(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let vars: BTreeMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |name: &str| vars.get(name).cloned()
}

fn load(file: Option<&str>, vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let file = file.map(|text| File {
        path: "morm.toml",
        text,
    });
    Config::load_from(file, &env_of(vars))
}

fn load_ok(file: Option<&str>, vars: &[(&str, &str)]) -> Config {
    load(file, vars).unwrap_or_else(|e| panic!("{e}"))
}

fn load_err(file: &str, vars: &[(&str, &str)]) -> String {
    match load(Some(file), vars) {
        Ok(_) => panic!("loading should fail:\n{file}"),
        Err(e) => e.message().to_owned(),
    }
}

/// Loads with the warning sink captured, returning what it gave.
fn load_warned(file: Option<&str>, vars: &[(&str, &str)]) -> (Config, Vec<String>) {
    let capture = Capture::start();
    let config = load_ok(file, vars);
    (config, capture.finish())
}

fn tcp(name: &str, port: u16) -> Host {
    Host {
        kind: HostKind::Tcp(name.to_owned()),
        port,
    }
}

fn socket(dir: &str, port: u16) -> Host {
    Host {
        kind: HostKind::Socket(PathBuf::from(dir)),
        port,
    }
}

// ---------------------------------------------------------------------------
// T-0320: the shipped morm.toml stays in step with the plan and loads as no
// file does.

/// One line of the shipped file that sets or shows something.
#[derive(Debug)]
enum Line {
    Table {
        name: String,
        commented: bool,
    },
    Setting {
        table: String,
        key: String,
        value: toml::Value,
        commented: bool,
        comments: Vec<String>,
    },
}

fn toml_value(text: &str) -> toml::Value {
    let t: toml::Table = toml::from_str(&format!("v = {text}"))
        .unwrap_or_else(|e| panic!("{text} isn't a TOML value: {e}"));
    t["v"].clone()
}

/// Reads the shipped file's structure: tables and settings, active or
/// commented out (`# [table]`, `# key = value`), each setting with the comment
/// block right above it.
fn structure(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut table = String::new();
    let mut comments: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end();
        let (commented, body) = match line.strip_prefix("# ") {
            Some(body) => (true, body),
            None => (false, line),
        };
        let body_no_trailing = match body.find(" #") {
            Some(i) if !body[..i].contains('"') || body[..i].matches('"').count() % 2 == 0 => {
                body[..i].trim_end()
            }
            _ => body,
        };
        if let Some(name) = body_no_trailing
            .strip_prefix('[')
            .and_then(|b| b.strip_suffix(']'))
            .filter(|n| {
                n.chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c == '.')
            })
        {
            table = name.to_owned();
            out.push(Line::Table {
                name: name.to_owned(),
                commented,
            });
            comments.clear();
            continue;
        }
        if let Some((key, value)) = body_no_trailing.split_once(" = ")
            && key.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            && !key.is_empty()
        {
            out.push(Line::Setting {
                table: table.clone(),
                key: key.to_owned(),
                value: toml_value(value),
                commented,
                comments: std::mem::take(&mut comments),
            });
            continue;
        }
        if line.starts_with('#') {
            comments.push(line.to_owned());
        } else {
            comments.clear();
        }
    }
    out
}

/// R-0060's `toml` block, read from this step's file.
fn plan_block() -> toml::Table {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plans/plan-approved/steps/10-config.md");
    let text = std::fs::read_to_string(&step).unwrap_or_else(|e| panic!("{step:?}: {e}"));
    let start = text.find("**R-0060**").expect("R-0060 is in the step file");
    let block = &text[start..];
    let open = block.find("```toml\n").expect("R-0060 has a toml block") + "```toml\n".len();
    let close = block[open..].find("```").expect("the block ends") + open;
    toml::from_str(&block[open..close]).expect("R-0060's block is TOML")
}

/// Every key of a TOML table, with its dotted table name.
fn flatten(table: &toml::Table, prefix: &str, out: &mut Vec<(String, String, toml::Value)>) {
    for (key, value) in table {
        match value {
            toml::Value::Table(t) => {
                let name = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(t, &name, out);
            }
            v => out.push((prefix.to_owned(), key.clone(), v.clone())),
        }
    }
}

/// The settings-table rows a key of a given file table may be.
fn rows_for(table: &str) -> Vec<&'static Setting> {
    let tables: &[Table] = match table {
        "database" => &[Table::Database],
        "database.migration" => &[Table::Migration],
        "server" => &[Table::Server],
        "pool" => &[Table::Pool],
        "outbox" => &[Table::Outbox],
        "telemetry" => &[Table::Telemetry],
        "migrations" => &[Table::Migrations],
        "lint" => &[Table::Lint],
        t if t.starts_with("pools.") && t.ends_with(".server") => &[Table::Server],
        t if t.starts_with("pools.") => &[Table::Database, Table::Pool, Table::Profile],
        t => panic!("no table [{t}] in the settings table"),
    };
    SETTINGS
        .iter()
        .filter(|s| tables.contains(&s.table))
        .collect()
}

fn file_name(table: Table) -> &'static str {
    match table {
        Table::Database => "database",
        Table::Migration => "database.migration",
        Table::Server => "server",
        Table::Pool => "pool",
        Table::Profile => "pools.replica",
        Table::Outbox => "outbox",
        Table::Telemetry => "telemetry",
        Table::Migrations => "migrations",
        Table::Lint => "lint",
    }
}

/// R-1273's examples: the keys whose R-0060 value isn't their default.
fn is_example(table: &str, key: &str) -> bool {
    table.starts_with("pools.")
        || (table == "database" && ["name", "user", "password"].contains(&key))
        || (table == "server" && ["ram", "cores"].contains(&key))
}

/// A value for a variable, valid for its setting's kind.
fn sample(kind: Kind) -> &'static str {
    match kind {
        Kind::Url => "postgres://someone@sample.internal:6000/sampledb?sslmode=disable",
        Kind::Text | Kind::SearchPath => "sample",
        Kind::Secret => "sample-secret",
        Kind::Path => "/etc/morm/sample.pem",
        Kind::Hosts => "/run/postgresql",
        Kind::Port => "6001",
        Kind::Choice(words) => words[words.len() - 1],
        Kind::Duration { .. } => "7s",
        Kind::Count { min, .. } | Kind::AutoCount { min, .. } => match min {
            0 | 1 => "3",
            _ => "16",
        },
        Kind::Size => "16G",
        Kind::Fraction => "0.5",
        Kind::Bool => "true",
        Kind::List => "[]",
    }
}

// covers: T-0320, R-1273, R-0059, R-0060
#[test]
fn the_shipped_morm_toml_matches_the_plan_and_the_settings_table() {
    let lines = structure(SHIPPED);
    let settings_in = |table: &str, key: &str| -> Vec<&Line> {
        lines
            .iter()
            .filter(
                |l| matches!(l, Line::Setting { table: t, key: k, .. } if t == table && k == key),
            )
            .collect()
    };

    // The header says every value is the default, that unknown keys stop the
    // app at startup, and that a value can't hold a literal `${`.
    let header: String = SHIPPED
        .lines()
        .take_while(|l| l.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ")
        .replace("# ", "");
    for phrase in [
        "Every value in this file is the default",
        "morm refuses every key it doesn't read, in any table",
        "stops the app at startup with Error::Config",
        "where to check a key's spelling and its table",
        "a value in this file can't hold a literal \"${\"",
        "in an environment variable",
    ] {
        assert!(header.contains(phrase), "the header doesn't say {phrase:?}");
    }

    // Tables in R-0060's order, the profiles commented out.
    let tables: Vec<(String, bool)> = lines
        .iter()
        .filter_map(|l| match l {
            Line::Table { name, commented } => Some((name.clone(), *commented)),
            _ => None,
        })
        .collect();
    let expected: Vec<(String, bool)> = [
        ("database", false),
        ("database.migration", false),
        ("server", false),
        ("pool", false),
        ("pools.replica", true),
        ("pools.replica.server", true),
        ("pools.jobs", true),
        ("outbox", false),
        ("telemetry", false),
        ("migrations", false),
        ("lint", false),
    ]
    .iter()
    .map(|(n, c)| ((*n).to_owned(), *c))
    .collect();
    assert_eq!(tables, expected, "the file's tables, in order");

    // Every key of R-0060's block is in the file, in its table, as R-1273 says.
    let mut plan = Vec::new();
    flatten(&plan_block(), "", &mut plan);
    assert!(!plan.is_empty());
    for (table, key, value) in &plan {
        let found = settings_in(table, key);
        assert_eq!(found.len(), 1, "[{table}] {key} is in the file once");
        let Line::Setting {
            value: written,
            commented,
            comments,
            ..
        } = found[0]
        else {
            unreachable!()
        };
        let row = rows_for(table)
            .into_iter()
            .find(|s| s.key == key)
            .unwrap_or_else(|| {
                panic!("[{table}] {key}: R-0060 has it, the settings table doesn't")
            });
        if table.starts_with("pools.") {
            assert!(*commented, "[{table}] {key} is commented out");
            assert_eq!(written, value, "[{table}] {key} holds R-0060's value");
            continue;
        }
        assert!(!*commented, "[{table}] {key} is active");
        let file_value = row.file_value().expect("an active setting has a value");
        assert_eq!(*written, toml_value(&file_value), "[{table}] {key}'s value");
        if is_example(table, key) {
            assert!(
                comments
                    .iter()
                    .any(|c| c.contains(&format!("Example: {}.", value_text(value)))),
                "[{table}] {key}'s comment gives R-0060's {value:?} as an example"
            );
        } else {
            match row.default {
                Some(default) => assert_eq!(
                    toml_value(default),
                    *value,
                    "[{table}] {key}: the settings table's default isn't R-0060's value"
                ),
                None => assert_eq!(
                    *value,
                    toml_value(&file_value),
                    "[{table}] {key}: R-0060 shows it as its variable's placeholder"
                ),
            }
            if row.url_part() {
                assert!(
                    comments
                        .iter()
                        .any(|c| c.contains(&format!("Example: {}.", value_text(value)))),
                    "[{table}] {key}'s comment gives R-0060's value as an example"
                );
            }
        }
    }
    assert_eq!(
        settings::find(Table::Database, "port").and_then(|s| s.default),
        Some("5432"),
        "R-0102's default port"
    );

    // Every row of the settings table is in the file, with its facts line.
    for row in SETTINGS {
        let table = file_name(row.table);
        let found = settings_in(table, row.key);
        assert_eq!(found.len(), 1, "[{table}] {} is in the file once", row.key);
        let Line::Setting {
            value,
            commented,
            comments,
            ..
        } = found[0]
        else {
            unreachable!()
        };
        match (row.table, row.file_value()) {
            (Table::Profile, _) => {
                assert!(*commented, "a profile's own key shows only in the examples");
                assert!(
                    SHIPPED.lines().any(|l| l == row.facts()),
                    "{}'s facts line is in the file",
                    row.key
                );
            }
            (_, Some(file_value)) => {
                assert!(!*commented, "[{table}] {} is active", row.key);
                assert_eq!(*value, toml_value(&file_value), "[{table}] {}", row.key);
                assert!(
                    comments.contains(&row.facts()),
                    "[{table}] {}'s comment doesn't hold its row's facts:\n{}\nexpected:\n{}",
                    row.key,
                    comments.join("\n"),
                    row.facts()
                );
                let var = row.var.unwrap_or("none");
                assert!(row.facts().contains(&format!("Variable: {var}.")));
            }
            (_, None) => {
                assert!(*commented, "[{table}] {} is written commented out", row.key);
            }
        }
    }

    // The file holds no key the settings table doesn't.
    for line in &lines {
        if let Line::Setting { table, key, .. } = line {
            assert!(
                rows_for(table).iter().any(|s| s.key == key),
                "[{table}] {key} is in the file but not in the settings table"
            );
        }
    }
    assert!(!SHIPPED.contains("stale_first_failure_max"));
    assert!(!SHIPPED.contains("timezone"));

    // The loud lines beside values that turn a protection or a check off.
    let warning_of = |key: &str| -> String {
        let Line::Setting { comments, .. } = settings_in("pool", key)
            .into_iter()
            .chain(settings_in("database", key))
            .next()
            .unwrap_or_else(|| panic!("{key} is in the file"))
        else {
            unreachable!()
        };
        comments
            .iter()
            .find(|c| c.starts_with("# WARNING:"))
            .unwrap_or_else(|| panic!("{key} has no # WARNING: line"))
            .clone()
    };
    for key in ["check_schema", "stale_pending_expiry", "stale_pending_max"] {
        assert!(warning_of(key).contains("README notice"), "{key}'s warning");
    }
    assert!(warning_of("stale_pending_expiry").contains("\"0s\""));
    let sslmode = warning_of("sslmode");
    assert!(sslmode.contains("\"disable\"") && sslmode.contains("\"prefer\""));
    assert!(sslmode.contains("README notice on sslmode"));
    let servers = warning_of("servers");
    assert!(servers.contains("\"one\""));
    assert!(servers.contains("README notice beside read_only and host lists"));

    // Loading it gives the config no file gives: with no variable, with each
    // variable it names set on its own, and with URLs naming another server.
    assert_eq!(load_ok(Some(SHIPPED), &[]), load_ok(None, &[]));
    for row in SETTINGS {
        let Some(var) = row.var else { continue };
        if !SHIPPED.contains(&format!("${{{var}}}")) {
            continue;
        }
        let vars = [(var, sample(row.kind))];
        // MORM_MIGRATION_PASSWORD on its own, with no owner user or URL, is
        // refused the same way with the file and without it.
        assert_eq!(
            load(Some(SHIPPED), &vars),
            load(None, &vars),
            "with only {var} set"
        );
        if var != "MORM_MIGRATION_PASSWORD" {
            load_ok(None, &vars);
        }
    }
    let url = "postgres://other:pw@otherhost:6543/otherdb?sslmode=disable";
    for (var, which) in [
        ("DATABASE_URL", "database"),
        ("MORM_MIGRATION_URL", "migration"),
    ] {
        let vars = [(var, url)];
        let (with_file, warnings) = load_warned(Some(SHIPPED), &vars);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(with_file, load_ok(None, &vars), "with {var} set");
        let c = if which == "database" {
            with_file.database
        } else {
            with_file
                .migration
                .expect("MORM_MIGRATION_URL sets the owner role")
        };
        assert_eq!(c.hosts, [tcp("otherhost", 6543)], "{var}");
        assert_eq!(c.name.as_deref(), Some("otherdb"));
        assert_eq!(c.user.as_deref(), Some("other"));
        assert_eq!(c.password.as_ref().map(Password::expose), Some("pw"));
        assert_eq!(c.sslmode, SslMode::Disable);
    }
}

fn value_text(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!("\"{s}\""),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        other => panic!("R-0060 shows only scalars, not {other:?}"),
    }
}

// The test above fails when the file and the table disagree: a changed
// default, range or variable, a row without its line, or a line without its
// row. These check the checker on altered copies.
// covers: T-0320
#[test]
fn a_file_that_drifts_from_the_table_is_caught() {
    let lines = structure(SHIPPED);
    let check = |text: &str| -> Result<(), String> {
        let lines = structure(text);
        for row in SETTINGS.iter().filter(|r| r.table != Table::Profile) {
            let table = file_name(row.table);
            let found = lines.iter().find_map(|l| match l {
                Line::Setting {
                    table: t,
                    key,
                    value,
                    comments,
                    ..
                } if t == table && key == row.key => Some((value, comments)),
                _ => None,
            });
            let Some((value, comments)) = found else {
                return Err(format!("[{table}] {} is missing", row.key));
            };
            if let Some(file_value) = row.file_value()
                && (*value != toml_value(&file_value) || !comments.contains(&row.facts()))
            {
                return Err(format!("[{table}] {} differs", row.key));
            }
        }
        for line in &lines {
            if let Line::Setting { table, key, .. } = line
                && !rows_for(table).iter().any(|s| s.key == key)
            {
                return Err(format!("[{table}] {key} has no row"));
            }
        }
        Ok(())
    };
    assert!(!lines.is_empty());
    assert_eq!(check(SHIPPED), Ok(()));
    let drifted = SHIPPED.replace("wait_timeout = \"5s\"", "wait_timeout = \"10s\"");
    assert_eq!(check(&drifted).unwrap_err(), "[pool] wait_timeout differs");
    let bound = SHIPPED.replace("from 1s to 10m", "from 1s to 20m");
    assert_eq!(check(&bound).unwrap_err(), "[pool] stale_cooldown differs");
    let var = SHIPPED.replace("Variable: MORM_POOL_SERVERS.", "Variable: MORM_SERVERS.");
    assert_eq!(check(&var).unwrap_err(), "[pool] servers differs");
    let removed = SHIPPED.replace("servers = \"auto\"\n", "");
    assert_eq!(check(&removed).unwrap_err(), "[pool] servers is missing");
    let extra = SHIPPED.replace(
        "servers = \"auto\"\n",
        "servers = \"auto\"\nstale_first_failure_max = 8\n",
    );
    assert_eq!(
        check(&extra).unwrap_err(),
        "[pool] stale_first_failure_max has no row"
    );
}

// ---------------------------------------------------------------------------
// Loading: R-0061, R-0062, R-0063's variables, R-0102, R-0111, R-0113.

// covers: R-0061
#[test]
fn no_file_and_no_variables_give_the_defaults() {
    let config = load_ok(None, &[]);
    assert_eq!(config, Config::default());
    assert_eq!(config.database.hosts, [socket("/var/run/postgresql", 5432)]);
    assert_eq!(config.database.user, None);
    assert_eq!(config.database.sslmode, SslMode::Require);
    assert_eq!(config.migration, None);
    assert_eq!(config.pool.wait_timeout, Duration::from_secs(5));
    assert_eq!(config.migrations.dir, PathBuf::from("morm-migrations"));
}

// covers: R-0061
#[test]
fn an_unset_variable_leaves_its_field_unset_and_a_missing_required_value_names_it() {
    let file = "[database]\nuser = \"${APP_USER}\"\nname = \"app\"\nport = \"${APP_PORT}\"\n";
    let config = load_ok(Some(file), &[]);
    assert_eq!(config.database.user, None);
    assert_eq!(config.database.hosts[0].port, 5432, "the default applies");
    let e = config.database.check_required().unwrap_err();
    assert!(
        e.message().starts_with(
            "no database user is set: morm.toml: [database] user names APP_USER, which is \
             unset; set it, or"
        ),
        "the placeholder's variable comes first: {e}"
    );
    assert!(e.message().contains("MORM_DB_USER"), "{e}");
    assert!(e.message().contains("DATABASE_URL"), "{e}");
    // A placeholder naming two variables names those unset.
    let e = load_ok(
        Some("[database]\nuser = \"${APP_A}_${APP_B}\"\nname = \"app\"\n"),
        &[("APP_A", "x")],
    )
    .database
    .check_required()
    .unwrap_err();
    assert!(e.message().contains("names APP_B, which is unset"), "{e}");
    let e = load_ok(
        Some("[database]\nname = \"${APP_DB}\"\nuser = \"${APP_X}${APP_Y}\"\n"),
        &[],
    )
    .database
    .check_required()
    .unwrap_err();
    assert!(
        e.message()
            .contains("names APP_X and APP_Y, which are unset; set them"),
        "{e}"
    );
    // A profile's own placeholder, and one it inherits from [database].
    // An unset placeholder leaves the profile's field to [database]'s, so here
    // [database] has no user.
    let profiles = "[database]\nname = \"${APP_DB}\"\n\
                    [pools.jobs]\nuser = \"${APP_JOBS_USER}\"\n\
                    [pools.replica]\nhost = \"r\"\nuser = \"app\"\n";
    let config = load_ok(Some(profiles), &[("APP_DB", "app")]);
    let e = config.profiles["jobs"]
        .connection
        .check_required()
        .unwrap_err();
    assert!(
        e.message()
            .contains("[pools.jobs] user names APP_JOBS_USER, which is unset"),
        "{e}"
    );
    assert!(e.message().contains("[pools.jobs]"), "{e}");
    let config = load_ok(Some(profiles), &[("APP_JOBS_USER", "jobs")]);
    let e = config.profiles["replica"]
        .connection
        .check_required()
        .unwrap_err();
    assert!(
        e.message()
            .contains("[database] name names APP_DB, which is unset"),
        "{e}"
    );
    // [database.migration]'s own user, never [database]'s.
    let migration = "[database]\nuser = \"${APP_USER}\"\nname = \"app\"\n\
                     [database.migration]\nurl = \"postgres://db.internal/app\"\n\
                     user = \"${APP_OWNER}\"\n";
    let config = load_ok(Some(migration), &[]);
    let e = config.migration.unwrap().check_required().unwrap_err();
    assert!(
        e.message()
            .contains("[database.migration] user names APP_OWNER, which is unset"),
        "{e}"
    );
    assert!(!e.message().contains("APP_USER"), "{e}");
    assert!(e.message().contains("MORM_MIGRATION_USER"), "{e}");
    let config = load_ok(Some(file), &[("APP_USER", "me"), ("APP_PORT", "5544")]);
    assert_eq!(config.database.user.as_deref(), Some("me"));
    assert_eq!(config.database.hosts[0].port, 5544);
    config.database.check_required().unwrap();
    let e = load_ok(None, &[("MORM_DB_USER", "me")])
        .database
        .check_required()
        .unwrap_err();
    assert!(e.message().contains("no database name"), "{e}");
    assert!(e.message().contains("MORM_DB_NAME"), "{e}");
    // A placeholder can stand for a number, parsed as the setting's type, and
    // a value that doesn't parse names the setting and the variable.
    let e = load_err(file, &[("APP_PORT", "fifty")]);
    assert!(e.contains("[database] port"), "{e}");
    assert!(e.contains("APP_PORT"), "{e}");
    assert!(e.contains("\"fifty\""), "{e}");
}

// covers: R-0062
#[test]
fn the_file_overrides_the_defaults_and_the_variables_override_the_file() {
    let file = "[pool]\nwait_timeout = \"2s\"\n[database]\nsearch_path = \"app\"\n";
    let config = load_ok(Some(file), &[]);
    assert_eq!(config.pool.wait_timeout, Duration::from_secs(2));
    assert_eq!(config.database.search_path, "app");
    let config = load_ok(
        Some(file),
        &[
            ("MORM_POOL_WAIT_TIMEOUT", "9s"),
            ("MORM_DB_SEARCH_PATH", "other"),
        ],
    );
    assert_eq!(
        config.open(None).unwrap().pool.wait_timeout,
        Duration::from_secs(9)
    );
    assert_eq!(config.database.search_path, "other");
    // A URL is one value, and the separate fields override its parts wherever
    // each is set: a host written in the file overrides DATABASE_URL's, and
    // MORM_DB_HOST overrides both.
    let file = "[database]\nhost = \"/run/postgresql\"\n";
    let url = ("DATABASE_URL", "postgres://u@urlhost:5440/db");
    let (config, _) = load_warned(Some(file), &[url]);
    assert_eq!(config.database.hosts, [socket("/run/postgresql", 5440)]);
    assert_eq!(config.database.user.as_deref(), Some("u"));
    let config = load_ok(Some(file), &[url, ("MORM_DB_HOST", "envhost")]);
    assert_eq!(config.database.hosts, [tcp("envhost", 5440)]);
}

/// Each variable of R-0063's table, set on its own, and the field it sets.
// covers: R-0063, R-0065, R-0066, R-0067, R-0068, R-0069, R-0071, R-0072, R-0073, R-0074, R-0075
// covers: R-0076, R-0077, R-0078, R-0080, R-0081, R-0082, R-0083, R-0084, R-0085, R-0086
#[test]
fn each_variable_sets_its_field() {
    let db = |vars: &[(&str, &str)]| load_ok(None, vars).database;
    assert_eq!(
        db(&[("DATABASE_URL", "postgres://a:b@h:6000/d")]).hosts,
        [tcp("h", 6000)]
    );
    assert_eq!(
        db(&[("MORM_DB_HOST", "dbhost")]).hosts,
        [tcp("dbhost", 5432)]
    );
    assert_eq!(
        db(&[("MORM_DB_PORT", "6001")]).hosts,
        [socket("/var/run/postgresql", 6001)]
    );
    assert_eq!(db(&[("MORM_DB_NAME", "n")]).name.as_deref(), Some("n"));
    assert_eq!(db(&[("MORM_DB_USER", "u")]).user.as_deref(), Some("u"));
    assert_eq!(
        db(&[("MORM_DB_PASSWORD", "p")])
            .password
            .as_ref()
            .map(Password::expose),
        Some("p")
    );
    assert_eq!(
        db(&[("MORM_DB_SSLMODE", "verify-full")]).sslmode,
        SslMode::VerifyFull
    );
    assert_eq!(
        db(&[("MORM_DB_SSLROOTCERT", "/ca.pem")]).sslrootcert,
        Some(PathBuf::from("/ca.pem"))
    );
    let c = db(&[("MORM_DB_SSLCERT", "/c.pem"), ("MORM_DB_SSLKEY", "/k.pem")]);
    assert_eq!(c.sslcert, Some(PathBuf::from("/c.pem")));
    assert_eq!(c.sslkey, Some(PathBuf::from("/k.pem")));
    let c = db(&[
        ("MORM_DB_TARGET_SESSION_ATTRS", "read-write"),
        ("MORM_DB_CONNECT_TIMEOUT", "250ms"),
    ]);
    assert_eq!(c.target_session_attrs, TargetSessionAttrs::ReadWrite);
    assert_eq!(c.connect_timeout, Duration::from_millis(250));
    let c = db(&[
        ("MORM_DB_APPLICATION_NAME", "billing"),
        ("MORM_DB_SEARCH_PATH", "app, public"),
    ]);
    assert_eq!(c.application_name, "billing");
    assert_eq!(c.search_path, "app, public");
    assert_eq!(
        db(&[("MORM_DB_POOLER", "transaction")]).pooler,
        Pooler::Transaction
    );

    let config = load_ok(None, &[("MORM_MIGRATION_URL", "postgres://owner@mh/md")]);
    let m = config.migration.unwrap();
    assert_eq!(
        (m.hosts[0].clone(), m.user.as_deref()),
        (tcp("mh", 5432), Some("owner"))
    );
    let config = load_ok(
        None,
        &[
            ("DATABASE_URL", "postgres://app:apppw@h/d"),
            ("MORM_MIGRATION_USER", "owner"),
            ("MORM_MIGRATION_PASSWORD", "ownerpw"),
        ],
    );
    let m = config.migration.unwrap();
    assert_eq!(m.hosts, [tcp("h", 5432)], "the same host");
    assert_eq!(m.name.as_deref(), Some("d"), "and database");
    assert_eq!(m.user.as_deref(), Some("owner"));
    assert_eq!(m.password.as_ref().map(Password::expose), Some("ownerpw"));

    let config = load_ok(None, &[("MORM_SCRATCH_URL", "postgres://s@scratch/x")]);
    assert_eq!(
        config.migrations.scratch.unwrap().hosts,
        [tcp("scratch", 5432)]
    );
    let config = load_ok(None, &[("MORM_MIGRATIONS_DIR", "db/migrations")]);
    assert_eq!(config.migrations.dir, PathBuf::from("db/migrations"));

    let o = load_ok(
        None,
        &[
            ("MORM_OUTBOX_BATCH", "7"),
            ("MORM_OUTBOX_POLL_INTERVAL", "2s"),
            ("MORM_OUTBOX_LEASE", "3m"),
            ("MORM_OUTBOX_MAX_ATTEMPTS", "4"),
            ("MORM_OUTBOX_RETENTION", "30d"),
        ],
    )
    .outbox;
    assert_eq!(
        (
            o.batch,
            o.poll_interval,
            o.lease,
            o.max_attempts,
            o.retention
        ),
        (
            7,
            Duration::from_secs(2),
            Duration::from_secs(180),
            4,
            Duration::from_secs(30 * 86_400)
        )
    );
    let s = load_ok(
        None,
        &[("MORM_SERVER_RAM", "16G"), ("MORM_SERVER_CORES", "8")],
    )
    .server;
    assert_eq!((s.ram, s.cores), (Some(16 << 30), Some(8)));
    let t = load_ok(
        None,
        &[
            ("MORM_TELEMETRY_SPAN_SAMPLE", "0.25"),
            ("MORM_TELEMETRY_SLOW_QUERY", "off"),
            ("MORM_TELEMETRY_METRICS_INTERVAL", "1m"),
        ],
    )
    .telemetry;
    assert_eq!(t.span_sample.get(), 0.25);
    assert_eq!(t.slow_query, None);
    assert_eq!(t.metrics_interval, Duration::from_secs(60));
}

/// Each `MORM_POOL_*` variable sets its setting on the pool this process
/// opens.
// covers: R-0088, R-0089, R-0090, R-0091, R-0092, R-0093, R-0094, R-0095, R-0096, R-0097
// covers: R-0098, R-0099, R-0100, R-1118, R-1259, R-1260, R-1290
#[test]
fn each_pool_variable_sets_its_setting() {
    let vars = [
        ("MORM_POOL_MIN", "3"),
        ("MORM_POOL_MAX", "30"),
        ("MORM_POOL_PROCESSES", "2"),
        ("MORM_POOL_IDLE_TIMEOUT", "1m"),
        ("MORM_POOL_LAST_IDLE_TIMEOUT", "2h"),
        ("MORM_POOL_MAX_QUERIES", "0"),
        ("MORM_POOL_MAX_LIFETIME", "1h"),
        ("MORM_POOL_HOLD_WARN_AFTER", "10m"),
        ("MORM_POOL_WAIT_TIMEOUT", "1s"),
        ("MORM_POOL_MAX_HOLDS", "2"),
        ("MORM_POOL_LOCK_TIMEOUT", "2s"),
        ("MORM_POOL_TRANSACTION_TIMEOUT", "1m"),
        ("MORM_POOL_IDLE_IN_TRANSACTION_SESSION_TIMEOUT", "30s"),
        ("MORM_POOL_CLIENT_CONNECTION_CHECK_INTERVAL", "10s"),
        ("MORM_POOL_TX_WARN_AFTER", "500ms"),
        ("MORM_POOL_STATEMENT_TIMEOUT", "15s"),
        ("MORM_POOL_PLAN_CACHE_MODE", "force_custom_plan"),
        ("MORM_POOL_STATEMENT_CACHE", "0"),
        ("MORM_POOL_SHAPE_CACHE", "16"),
        ("MORM_POOL_SHUTDOWN_TIMEOUT", "0s"),
        ("MORM_POOL_CHECK_SCHEMA", "off"),
        ("MORM_POOL_STALE_COOLDOWN", "10m"),
        ("MORM_POOL_STALE_COOLDOWN_MAX", "4096"),
        ("MORM_POOL_STALE_PENDING_EXPIRY", "0s"),
        ("MORM_POOL_STALE_PENDING_MAX", "0"),
        ("MORM_POOL_SERVERS", "several"),
    ];
    let config = load_ok(None, &vars);
    assert_eq!(
        config.pool,
        PoolSettings::defaults(),
        "[pool] is the file's"
    );
    let p = config.open(None).unwrap().pool;
    let m = Duration::from_secs(60);
    assert_eq!((p.min, p.max), (AutoCount::Fixed(3), AutoCount::Fixed(30)));
    assert_eq!(p.processes, 2);
    assert_eq!((p.idle_timeout, p.last_idle_timeout), (m, 120 * m));
    assert_eq!((p.max_queries, p.max_lifetime), (0, Some(60 * m)));
    assert_eq!(p.hold_warn_after, 10 * m);
    assert_eq!(
        (p.wait_timeout, p.max_holds),
        (Duration::from_secs(1), AutoCount::Fixed(2))
    );
    assert_eq!(
        (p.lock_timeout, p.transaction_timeout),
        (Duration::from_secs(2), m)
    );
    assert_eq!(
        p.idle_in_transaction_session_timeout,
        Duration::from_secs(30)
    );
    assert_eq!(p.client_connection_check_interval, Duration::from_secs(10));
    assert_eq!(p.tx_warn_after, Duration::from_millis(500));
    assert_eq!(p.statement_timeout, Some(Duration::from_secs(15)));
    assert_eq!(p.plan_cache_mode, PlanCacheMode::ForceCustomPlan);
    assert_eq!((p.statement_cache, p.shape_cache), (0, 16));
    assert_eq!(p.shutdown_timeout, Duration::ZERO);
    assert!(!p.check_schema);
    assert_eq!((p.stale_cooldown, p.stale_cooldown_max), (10 * m, 4096));
    assert_eq!((p.stale_pending_expiry, p.stale_pending_max), (None, 0));
    assert_eq!(p.servers, Servers::Several);
}

// covers: R-0101, R-0087, R-0115, R-0113
#[test]
fn pool_variables_apply_to_the_pool_this_process_opens() {
    let file = "[pool]\nmax = 20\nwait_timeout = \"3s\"\n\
                [pools.jobs]\nuser = \"app_jobs\"\nmax = 4\n";
    let config = load_ok(Some(file), &[("MORM_POOL_MAX", "9")]);
    assert_eq!(config.pool.max, AutoCount::Fixed(20));
    assert_eq!(config.profiles["jobs"].pool.max, AutoCount::Fixed(4));
    assert_eq!(config.open(None).unwrap().pool.max, AutoCount::Fixed(9));
    let jobs = config.open(Some("jobs")).unwrap();
    assert_eq!(jobs.name.as_deref(), Some("jobs"));
    assert_eq!(
        jobs.pool.max,
        AutoCount::Fixed(9),
        "MORM_POOL_* apply to it"
    );
    assert_eq!(
        jobs.pool.wait_timeout,
        Duration::from_secs(3),
        "from [pool]"
    );
    assert_eq!(
        jobs.pool.min,
        AutoCount::Fixed(1),
        "a profile's min defaults to 1"
    );
    assert_eq!(jobs.connection.user.as_deref(), Some("app_jobs"));
    // MORM_POOL picks the profile plain open(None) gives.
    let config = load_ok(Some(file), &[("MORM_POOL", "jobs")]);
    assert_eq!(config.startup_pool.as_deref(), Some("jobs"));
    let opened = config.open(None).unwrap();
    assert_eq!(opened.name.as_deref(), Some("jobs"));
    assert_eq!(opened.connection.user.as_deref(), Some("app_jobs"));
    let e = load_ok(Some(file), &[("MORM_POOL", "nope")])
        .open(None)
        .unwrap_err();
    assert!(e.message().contains("MORM_POOL"), "{e}");
    assert!(e.message().contains("[pools.nope]"), "{e}");
    let e = config.open(Some("nope")).unwrap_err();
    assert!(e.message().contains("[pools.nope]"), "{e}");
}

// covers: R-0113
#[test]
fn a_profile_takes_database_fields_and_pool_settings_it_leaves_unset() {
    let file = r#"
[database]
host = "db.internal"
user = "app"
name = "shop"
sslmode = "verify-full"

[pool]
min = 6
lock_timeout = "9s"

[pools.replica]
host = "db-replica.internal"
read_only = true

[pools.replica.server]
ram = "16G"
cores = 8

[pools.jobs]
user = "app_jobs"
password = "${MORM_JOBS_PASSWORD}"
min = 2
max = 4
"#;
    let config = load_ok(
        Some(file),
        &[("MORM_JOBS_PASSWORD", "jobspw"), ("MORM_SERVER_CORES", "2")],
    );
    let replica = &config.profiles["replica"];
    assert_eq!(replica.connection.hosts, [tcp("db-replica.internal", 5432)]);
    assert_eq!(replica.connection.user.as_deref(), Some("app"));
    assert_eq!(replica.connection.name.as_deref(), Some("shop"));
    assert_eq!(replica.connection.sslmode, SslMode::VerifyFull);
    assert!(replica.pool.read_only);
    assert_eq!(replica.pool.min, AutoCount::Fixed(1), "not [pool]'s 6");
    assert_eq!(replica.pool.lock_timeout, Duration::from_secs(9));
    assert_eq!(
        (replica.server.ram, replica.server.cores),
        (Some(16 << 30), Some(8))
    );
    let jobs = &config.profiles["jobs"];
    assert_eq!(jobs.connection.hosts, [tcp("db.internal", 5432)]);
    assert_eq!(jobs.connection.user.as_deref(), Some("app_jobs"));
    assert_eq!(
        jobs.connection.password.as_ref().map(Password::expose),
        Some("jobspw")
    );
    assert_eq!(
        (jobs.pool.min, jobs.pool.max),
        (AutoCount::Fixed(2), AutoCount::Fixed(4))
    );
    assert!(!jobs.pool.read_only);
    assert_eq!(jobs.server, config.server, "no server table: [server]'s");
    assert_eq!(config.server.cores, Some(2));
}

// covers: R-0102
#[test]
fn a_host_starting_with_a_slash_is_a_socket_directory() {
    let db = |vars: &[(&str, &str)]| load_ok(None, vars).database.hosts;
    assert_eq!(db(&[]), [socket("/var/run/postgresql", 5432)]);
    assert_eq!(
        db(&[("MORM_DB_HOST", "/run/postgresql")]),
        [socket("/run/postgresql", 5432)]
    );
    assert_eq!(
        db(&[("MORM_DB_HOST", "localhost")]),
        [tcp("localhost", 5432)]
    );
    // A full socket file path gives the directory and the port.
    assert_eq!(
        db(&[("MORM_DB_HOST", "/run/postgresql/.s.PGSQL.5433")]),
        [socket("/run/postgresql", 5433)]
    );
    // A list, with one port for all or one per host.
    assert_eq!(
        db(&[
            ("MORM_DB_HOST", "/run/postgresql, db2"),
            ("MORM_DB_PORT", "5434")
        ]),
        [socket("/run/postgresql", 5434), tcp("db2", 5434)]
    );
    assert_eq!(
        db(&[("MORM_DB_HOST", "a,b"), ("MORM_DB_PORT", "1,2")]),
        [tcp("a", 1), tcp("b", 2)]
    );
    let e = load(None, &[("MORM_DB_HOST", "a,b,c"), ("MORM_DB_PORT", "1,2")]).unwrap_err();
    assert!(
        e.message()
            .contains("`host` lists 3 hosts but `port` lists 2 ports"),
        "{e}"
    );
}

// covers: R-0111, R-0070, R-0079
#[test]
fn credentials_override_the_url_and_passwords_are_never_shown() {
    let url = ("DATABASE_URL", "postgres://u:urlpw@h/d");
    let c = load_ok(None, &[url, ("MORM_DB_PASSWORD", "envpw")]).database;
    assert_eq!(c.password.as_ref().map(Password::expose), Some("envpw"));
    assert_eq!(
        c.user.as_deref(),
        Some("u"),
        "the URL keeps its other parts"
    );
    let dir = std::env::temp_dir().join(format!("morm-core-pw-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("db.pw");
    std::fs::write(&file, "filepw\n").unwrap();
    let file = file.to_str().unwrap();
    let c = load_ok(None, &[url, ("MORM_DB_PASSWORD_FILE", file)]).database;
    assert_eq!(c.password.as_ref().map(Password::expose), Some("filepw"));
    let e = load(
        None,
        &[("MORM_DB_PASSWORD", "x"), ("MORM_DB_PASSWORD_FILE", file)],
    )
    .unwrap_err();
    assert!(
        e.message()
            .contains("MORM_DB_PASSWORD and MORM_DB_PASSWORD_FILE are both set"),
        "{e}"
    );
    let m = load_ok(
        None,
        &[
            ("MORM_MIGRATION_USER", "owner"),
            ("MORM_MIGRATION_PASSWORD_FILE", file),
        ],
    )
    .migration
    .unwrap();
    assert_eq!(m.password.as_ref().map(Password::expose), Some("filepw"));
    let e = load(
        None,
        &[
            ("MORM_MIGRATION_USER", "owner"),
            ("MORM_MIGRATION_PASSWORD", "x"),
            ("MORM_MIGRATION_PASSWORD_FILE", file),
        ],
    )
    .unwrap_err();
    assert!(e.message().contains("both set"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
    // Debug masks every password, and no message repeats one.
    let config = load_ok(
        Some("[pools.jobs]\npassword = \"jobsecret\"\n"),
        &[url, ("MORM_MIGRATION_URL", "postgres://o:migsecret@h/d")],
    );
    let debug = format!("{config:?}");
    for secret in ["urlpw", "migsecret", "jobsecret"] {
        assert!(!debug.contains(secret), "{secret} in {debug}");
    }
    assert!(debug.contains("***"));
    let e = load_err("[database]\nurl = \"mysql://u:hunter2@h/d\"\n", &[]);
    assert!(!e.contains("hunter2"), "{e}");
    let e = load(
        None,
        &[("DATABASE_URL", "postgres://u:hunter2@h/d?options=1")],
    )
    .unwrap_err();
    assert!(!e.message().contains("hunter2"), "{e}");
    assert!(e.message().contains("DATABASE_URL"), "{e}");
}

// ---------------------------------------------------------------------------
// Refusals: R-1275, R-1235, R-1261, and the rows' bounds.

// covers: T-0322, R-1275
#[test]
fn every_key_morm_doesnt_read_is_refused_naming_it_and_its_table() {
    for (file, key, table, close) in [
        (
            "[database]\nhots = \"h\"\n",
            "hots",
            "[database]",
            Some("host"),
        ),
        (
            "[database.migration]\nusr = \"o\"\n",
            "usr",
            "[database.migration]",
            Some("user"),
        ),
        ("[server]\nrams = \"8G\"\n", "rams", "[server]", Some("ram")),
        (
            "[pool]\nstale_cooldwn = \"60s\"\n",
            "stale_cooldwn",
            "[pool]",
            Some("stale_cooldown"),
        ),
        (
            "[pool]\nwait_timout = \"5s\"\n",
            "wait_timout",
            "[pool]",
            Some("wait_timeout"),
        ),
        (
            "[pools.jobs]\nmaxx = 4\n",
            "maxx",
            "[pools.jobs]",
            Some("max"),
        ),
        (
            "[pools.jobs.server]\ncoress = 4\n",
            "coress",
            "[pools.jobs.server]",
            Some("cores"),
        ),
        ("[outbox]\nbatch_size = 4\n", "batch_size", "[outbox]", None),
        (
            "[telemetry]\nslow_querys = \"1s\"\n",
            "slow_querys",
            "[telemetry]",
            Some("slow_query"),
        ),
        (
            "[migrations]\ndirr = \"m\"\n",
            "dirr",
            "[migrations]",
            Some("dir"),
        ),
    ] {
        let e = load_err(file, &[]);
        assert!(
            e.contains(&format!("unknown key `{key}` in {table}")),
            "{e}"
        );
        if let Some(close) = close {
            assert!(e.contains(&format!("Did you mean `{close}`?")), "{e}");
        }
        assert!(e.contains("the morm.toml morm ships"), "{e}");
        assert!(e.contains("crates/morm-core/morm.toml"), "{e}");
    }
    // A misspelt table morm reads inside another is suggested as a table
    // (S10-3), and so is a profile written under [pool].
    for (file, key, table, close) in [
        (
            "[database.migratoin]\nuser = \"o\"\n",
            "migratoin",
            "[database]",
            "[database.migration]",
        ),
        (
            "[pools.jobs.servr]\ncores = 4\n",
            "servr",
            "[pools.jobs]",
            "[pools.jobs.server]",
        ),
        ("[pool.jobs]\nmax = 4\n", "jobs", "[pool]", "[pools.jobs]"),
    ] {
        let e = load_err(file, &[]);
        assert!(
            e.contains(&format!("unknown key `{key}` in {table}")),
            "{e}"
        );
        assert!(
            e.contains(&format!("did you mean {close}?"))
                || e.contains(&format!("Did you mean {close}?")),
            "{e}"
        );
        assert!(!e.contains("Did you mean `"), "not a setting: {e}");
        assert!(e.contains("the morm.toml morm ships"), "{e}");
    }
    let e = load_err("[pol]\nmax = 4\n", &[]);
    assert!(
        e.contains("unknown table `pol` at the top of the file"),
        "{e}"
    );
    assert!(e.contains("Did you mean [pool]?"), "{e}");
    assert!(e.contains("the morm.toml morm ships"), "{e}");
    let e = load_err("verbose = true\n", &[]);
    assert!(
        e.contains("unknown key `verbose` at the top of the file"),
        "{e}"
    );
    // A key that's right in one table but sits in another.
    let e = load_err("[database]\nwait_timeout = \"5s\"\n", &[]);
    assert!(
        e.contains("unknown key `wait_timeout` in [database]"),
        "{e}"
    );
    assert!(
        e.contains("is a setting of [pool], not of [database]"),
        "{e}"
    );
    let e = load_err("[pool]\nread_only = true\n", &[]);
    assert!(
        e.contains("is a setting of [pools.<name>], not of [pool]"),
        "{e}"
    );
    let e = load_err("[pool]\nhost = \"h\"\n", &[]);
    assert!(e.contains("unknown key `host` in [pool]"), "{e}");
    // Every key the structs read loads: R-0060's whole block, profiles active.
    let mut every = String::new();
    for table in [
        "database",
        "database.migration",
        "server",
        "pool",
        "outbox",
        "telemetry",
        "migrations",
    ] {
        every.push_str(&format!("[{table}]\n"));
        for row in rows_for(table) {
            let value = match row.default {
                Some(default) => default.to_owned(),
                None => format!("\"{}\"", sample(row.kind)),
            };
            every.push_str(&format!("{} = {value}\n", row.key));
        }
    }
    every.push_str("[pools.all]\n");
    for row in rows_for("pools.all") {
        let value = row
            .default
            .map_or_else(|| format!("\"{}\"", sample(row.kind)), str::to_owned);
        every.push_str(&format!("{} = {value}\n", row.key));
    }
    every.push_str("[pools.all.server]\nram = \"1G\"\ncores = 2\n");
    load_ok(Some(&every), &[]);
    // The shipped file with its example profiles uncommented loads too.
    let start = SHIPPED.find("# [pools.replica]").unwrap();
    let end = SHIPPED.find("# max = 4\n").unwrap() + "# max = 4\n".len();
    let block: String = SHIPPED[start..end]
        .lines()
        .map(|l| l.strip_prefix("# ").or(l.strip_prefix('#')).unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n");
    let uncommented = format!("{}{block}\n{}", &SHIPPED[..start], &SHIPPED[end..]);
    let config = load_ok(Some(&uncommented), &[("MORM_JOBS_PASSWORD", "x")]);
    assert_eq!(config.profiles.len(), 2);
    assert!(config.profiles["replica"].pool.read_only);
    // An unread MORM_* variable is ignored.
    load_ok(
        Some(SHIPPED),
        &[("MORM_JOBS_PASSWORD", "x"), ("MORM_NOT_A_SETTING", "1")],
    );
}

// covers: R-1235, T-0298
#[test]
fn a_timezone_key_is_refused_in_every_table() {
    for (file, table) in [
        ("[database]\ntimezone = \"UTC\"\n", "[database]"),
        (
            "[database.migration]\ntimezone = \"UTC\"\n",
            "[database.migration]",
        ),
        ("[pool]\ntimezone = \"UTC\"\n", "[pool]"),
        ("[pools.jobs]\ntimezone = \"Asia/Dhaka\"\n", "[pools.jobs]"),
        ("[migrations]\ntimezone = \"UTC\"\n", "[migrations]"),
        ("timezone = \"UTC\"\n", "the top of the file"),
    ] {
        let e = load_err(file, &[]);
        assert!(e.contains(&format!("`timezone` in {table}")), "{e}");
        assert!(e.contains("always run in UTC"), "{e}");
    }
}

// covers: T-0322, R-1275
#[test]
fn the_removed_setting_gets_its_own_message_wherever_it_is() {
    for (file, table) in [
        ("[database]\nstale_first_failure_max = 8\n", "[database]"),
        ("[pool]\nstale_first_failure_max = 8\n", "[pool]"),
        (
            "[pools.jobs]\nstale_first_failure_max = 8\n",
            "[pools.jobs]",
        ),
        (
            "[migrations]\nstale_first_failure_max = 8\n",
            "[migrations]",
        ),
    ] {
        let e = load_err(file, &[]);
        assert!(
            e.contains(&format!("`stale_first_failure_max` in {table} was removed")),
            "{e}"
        );
        assert!(e.contains("no longer has this setting"), "{e}");
    }
}

// covers: R-1259, R-1260, R-1290, R-1118
#[test]
fn values_outside_a_rows_bounds_are_refused_naming_the_key_and_the_limit() {
    for (line, needle) in [
        ("stale_cooldown = \"0s\"", "from 1s to 10m"),
        ("stale_cooldown = \"off\"", "can't be \"off\""),
        ("stale_cooldown = \"11m\"", "from 1s to 10m"),
        ("stale_cooldown = 60", "a bare number isn't one"),
        ("stale_cooldown_max = 0", "from 1 to 4096"),
        ("stale_cooldown_max = 4097", "from 1 to 4096"),
        ("stale_pending_expiry = 0", "a bare number isn't one"),
        ("stale_pending_expiry = \"0\"", "a bare number isn't one"),
        ("stale_pending_expiry = \"601s\"", "from 0s to 10m"),
        ("stale_pending_max = 4097", "from 0 to 4096"),
        ("servers = \"two\"", "\"auto\", \"several\" or \"one\""),
        ("check_schema = \"no\"", "\"on\" or \"off\""),
        ("wait_timeout = \"off\"", "can't be \"off\""),
        ("wait_timeout = \"5 s\"", "unit is ms, s, m, h or d"),
        ("max = 0", "1 or more"),
        ("min = \"lots\"", "\"auto\" or a whole number"),
    ] {
        let e = load_err(&format!("[pool]\n{line}\n"), &[]);
        let key = line.split(' ').next().unwrap();
        assert!(e.contains(&format!("[pool] {key}")), "{line}: {e}");
        assert!(e.contains(needle), "{line}: {e}");
    }
    // The same bounds through a variable, naming it.
    let e = load(None, &[("MORM_POOL_STALE_COOLDOWN", "20m")]).unwrap_err();
    assert!(e.message().contains("MORM_POOL_STALE_COOLDOWN"), "{e}");
    assert!(e.message().contains("from 1s to 10m"), "{e}");
    let e = load(None, &[("MORM_POOL_SERVERS", "many")]).unwrap_err();
    assert!(e.message().contains("MORM_POOL_SERVERS"), "{e}");
    let e = load(None, &[("MORM_POOL_CHECK_SCHEMA", "maybe")]).unwrap_err();
    assert!(e.message().contains("MORM_POOL_CHECK_SCHEMA"), "{e}");
    // "off" and "0s" both turn pending checks off.
    for v in ["\"off\"", "\"0s\""] {
        let c = load_ok(Some(&format!("[pool]\nstale_pending_expiry = {v}\n")), &[]);
        assert_eq!(c.pool.stale_pending_expiry, None);
    }
    let c = load_ok(
        Some("[pool]\nservers = \"one\"\ncheck_schema = \"off\"\n"),
        &[],
    );
    assert_eq!((c.pool.servers, c.pool.check_schema), (Servers::One, false));
}

// covers: R-0109, R-1205, R-1206
#[test]
fn a_search_path_holding_a_control_character_is_refused_wherever_it_comes_from() {
    // Postgres splits the options startup parameter at every whitespace
    // character, so a tab or a newline would end search_path there and let
    // the rest override TimeZone (S10-1).
    for value in [
        "public\t-c\tTimeZone=Asia/Dhaka",
        "public\n-c\nstatement_timeout=1ms",
        "public\r-c\rTimeZone=Asia/Dhaka",
        "public\u{b}x",
        "public\u{c}x",
        "public\u{7f}",
        "public\u{0}",
    ] {
        let code = format!(
            "U+{:04X}",
            u32::from(value.chars().find(char::is_ascii_control).unwrap())
        );
        // A TOML basic string, with each control character as \uXXXX.
        let toml: String = std::iter::once("\"".to_owned())
            .chain(value.chars().map(|c| match c {
                c if c.is_ascii_control() => format!("\\u{:04X}", u32::from(c)),
                c => c.to_string(),
            }))
            .chain(std::iter::once("\"".to_owned()))
            .collect();
        let e = load_err(&format!("[database]\nsearch_path = {toml}\n"), &[]);
        assert!(e.contains("[database] search_path"), "{e}");
        assert!(e.contains(&code), "{e}");
        assert!(!e.contains(value), "the value is shown escaped: {e}");
        let e = load(None, &[("MORM_DB_SEARCH_PATH", value)]).unwrap_err();
        assert!(e.message().contains("MORM_DB_SEARCH_PATH"), "{e}");
        assert!(e.message().contains("`search_path` in [database]"), "{e}");
        assert!(e.message().contains(&code), "{e}");
        let e = load_err(&format!("[pools.jobs]\nsearch_path = {toml}\n"), &[]);
        assert!(e.contains("[pools.jobs] search_path"), "{e}");
        // Through a placeholder, the variable is named.
        let e = load_err(
            "[database]\nsearch_path = \"${APP_SEARCH_PATH}\"\n",
            &[("APP_SEARCH_PATH", value)],
        );
        assert!(e.contains("APP_SEARCH_PATH"), "{e}");
        assert!(e.contains(&code), "{e}");
    }
    // A space stays allowed.
    let c = load_ok(Some("[database]\nsearch_path = \"app, public\"\n"), &[]);
    assert_eq!(c.database.search_path, "app, public");
    let c = load_ok(None, &[("MORM_DB_SEARCH_PATH", "\"$user\", public")]);
    assert_eq!(c.database.search_path, "\"$user\", public");
    // Only ASCII control characters are refused (S10-18): a C1 one, such as
    // U+0085, makes the value non-ASCII, so it's set just after login, never
    // in options, and is allowed.
    let c = load_ok(Some("[database]\nsearch_path = \"x\\u0085y\"\n"), &[]);
    assert_eq!(c.database.search_path, "x\u{85}y");
    let c = load_ok(None, &[("MORM_DB_SEARCH_PATH", "x\u{85}y")]);
    assert_eq!(c.database.search_path, "x\u{85}y");
}

// covers: R-0109
#[test]
fn a_search_path_postgres_cant_read_as_a_list_is_refused_wherever_it_comes_from() {
    // Postgres's list syntax refuses each, so straight to Postgres the open
    // would fail, and behind PgBouncer step 41's comparison would have no
    // list to compare (S10-16).
    for (value, toml, what) in [
        ("app,,public", "\"app,,public\"", "is empty"),
        ("app,", "\"app,\"", "is empty"),
        ("\"unterminated", "'\"unterminated'", "nothing closes it"),
        ("a b", "\"a b\"", "other than a comma"),
        ("\"a\"b", "'\"a\"b'", "other than a comma"),
    ] {
        let e = load_err(&format!("[database]\nsearch_path = {toml}\n"), &[]);
        assert!(e.contains("[database] search_path"), "{e}");
        assert!(e.contains("Postgres can't read it as a list"), "{e}");
        assert!(e.contains(what), "{e}");
        let e = load(None, &[("MORM_DB_SEARCH_PATH", value)]).unwrap_err();
        assert!(e.message().contains("MORM_DB_SEARCH_PATH"), "{e}");
        assert!(e.message().contains("`search_path` in [database]"), "{e}");
        assert!(e.message().contains(what), "{e}");
        let e = load_err(&format!("[pools.jobs]\nsearch_path = {toml}\n"), &[]);
        assert!(e.contains("[pools.jobs] search_path"), "{e}");
        assert!(e.contains(what), "{e}");
        let e = load_err(
            "[database]\nsearch_path = \"${APP_SEARCH_PATH}\"\n",
            &[("APP_SEARCH_PATH", value)],
        );
        assert!(e.contains("APP_SEARCH_PATH"), "{e}");
        assert!(e.contains(what), "{e}");
    }
    // What Postgres reads is accepted, the shipped default, a quoted name,
    // and a non-ASCII one, which is set just after login (S10-15).
    for value in [
        "public",
        "\"$user\", public",
        "  APP ,Public ",
        "\"a, b\", \"x\"\"y\"",
        "città, public",
        "xà-cTimeZone=America/Lima",
    ] {
        let c = load_ok(None, &[("MORM_DB_SEARCH_PATH", value)]);
        assert_eq!(c.database.search_path, value);
    }
    let c = load_ok(Some("[database]\nsearch_path = \"città\"\n"), &[]);
    assert_eq!(c.database.search_path, "città");
}

// covers: R-0064, R-0061
#[test]
fn a_file_that_cant_be_read_names_morm_config_only_when_it_named_the_file() {
    let dir = std::env::temp_dir().join(format!("morm-read-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_str().unwrap();
    // ./morm.toml that exists but can't be read, here a directory, with
    // MORM_CONFIG unset (S10-9).
    let e = read_file(path, false).unwrap_err();
    assert!(
        e.message().starts_with(&format!("{path} can't be read: ")),
        "{e}"
    );
    assert!(!e.message().contains("MORM_CONFIG"), "{e}");
    let e = read_file(path, true).unwrap_err();
    assert!(
        e.message()
            .starts_with(&format!("MORM_CONFIG names {path}, which can't be read: ")),
        "{e}"
    );
    // Missing: no file unless MORM_CONFIG named it.
    let missing = dir.join("missing.toml");
    let missing = missing.to_str().unwrap();
    assert_eq!(read_file(missing, false).unwrap(), None);
    let e = read_file(missing, true).unwrap_err();
    assert!(e.message().contains("MORM_CONFIG names"), "{e}");
    let file = dir.join("morm.toml");
    std::fs::write(&file, "[pool]\nmax = 4\n").unwrap();
    assert_eq!(
        read_file(file.to_str().unwrap(), false).unwrap().as_deref(),
        Some("[pool]\nmax = 4\n")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

// covers: R-0064
#[test]
fn a_bad_file_names_its_path_and_line_without_quoting_it() {
    let file = File {
        path: "conf/app.toml",
        text: "[database]\npassword = \"hunter2\nport = 5432\n",
    };
    let e = Config::load_from(Some(file), &|_| None).unwrap_err();
    assert!(
        e.message()
            .starts_with("conf/app.toml: not valid TOML at line 2"),
        "{e}"
    );
    assert!(!e.message().contains("hunter2"), "{e}");
}

// ---------------------------------------------------------------------------
// sslmode: R-1277, the mode per host and for a URL given on its own.

// covers: R-1277, T-0323
#[test]
fn sslmode_defaults_to_require_for_tcp_and_a_socket_never_uses_tls() {
    let c = load_ok(None, &[("MORM_DB_HOST", "/run/postgresql,db.internal")]).database;
    assert_eq!(c.sslmode, SslMode::Require);
    let modes: Vec<SslMode> = c.hosts.iter().map(|h| c.sslmode_for(h)).collect();
    assert_eq!(modes, [SslMode::Disable, SslMode::Require]);
    for mode in ["require", "verify-ca", "verify-full", "prefer"] {
        let c = load_ok(None, &[("MORM_DB_SSLMODE", mode)]).database;
        assert_eq!(
            c.sslmode_for(&c.hosts[0]),
            SslMode::Disable,
            "{mode} on a socket"
        );
    }
    // A migration URL and a profile on a TCP host get the same default.
    let config = load_ok(
        Some("[pools.replica]\nhost = \"replica.internal\"\n"),
        &[("MORM_MIGRATION_URL", "postgres://o@mh/d")],
    );
    let m = config.migration.unwrap();
    assert_eq!(m.sslmode_for(&m.hosts[0]), SslMode::Require);
    let r = &config.profiles["replica"].connection;
    assert_eq!(r.sslmode_for(&r.hosts[0]), SslMode::Require);
    // A URL given on its own, scratch_url among them, takes its mode from the
    // URL alone, whatever [database] or MORM_DB_SSLMODE say.
    let file = "[database]\nsslmode = \"disable\"\n";
    for (url, expected) in [
        ("postgres://u@scratch/x", SslMode::Require),
        ("postgres://u@%2Frun%2Fpostgresql/x", SslMode::Disable),
        (
            "postgres://u@scratch/x?sslmode=verify-ca",
            SslMode::VerifyCa,
        ),
        ("postgres://u@scratch/x?sslmode=disable", SslMode::Disable),
    ] {
        let config = load_ok(
            Some(file),
            &[("MORM_SCRATCH_URL", url), ("MORM_DB_SSLMODE", "prefer")],
        );
        let s = config.migrations.scratch.as_ref().unwrap();
        assert_eq!(s.sslmode_for(&s.hosts[0]), expected, "{url}");
        let alone = Connection::from_url(url, "an admin URL").unwrap();
        assert_eq!(alone.sslmode_for(&alone.hosts[0]), expected, "{url}");
        let opened = config.open_url(url).unwrap();
        assert_eq!(
            opened.connection.sslmode_for(&opened.connection.hosts[0]),
            expected
        );
    }
}

// ---------------------------------------------------------------------------
// R-1282: a [database] value written in morm.toml that overrides DATABASE_URL.

// covers: T-0325, R-1282
#[test]
fn a_database_value_written_in_the_file_that_overrides_database_url_is_warned_about() {
    let url = (
        "DATABASE_URL",
        "postgres://urluser:urlpw@urlhost:6432/urldb?sslmode=require",
    );
    // host and port written as values: the file wins, one warning per field.
    let (config, warnings) = load_warned(
        Some("[database]\nurl = \"${DATABASE_URL}\"\nhost = \"/run/postgresql\"\nport = 5433\n"),
        &[url],
    );
    assert_eq!(config.database.hosts, [socket("/run/postgresql", 5433)]);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let notice = "A `[database]` value written in `morm.toml` overrides `DATABASE_URL`";
    for (field, file_value, url_value) in [
        ("host", "\"/run/postgresql\"", "\"urlhost\""),
        ("port", "5433", "\"6432\""),
    ] {
        let w = warnings
            .iter()
            .find(|w| w.contains(&format!("`{field}`")))
            .unwrap_or_else(|| panic!("no warning for {field}: {warnings:?}"));
        assert!(w.contains("morm.toml"), "{w}");
        assert!(w.contains(file_value), "{w}");
        assert!(w.contains(url_value), "{w}");
        assert!(w.contains(notice), "{w}");
    }
    // DATABASE_URL read directly warns the same.
    let (_, warnings) = load_warned(Some("[database]\nport = 5433\n"), &[url]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    // user and password: the user's warning names both users, the password's
    // neither password.
    let (config, warnings) = load_warned(
        Some("[database]\nuser = \"fileuser\"\npassword = \"filepw\"\n"),
        &[url],
    );
    assert_eq!(config.database.user.as_deref(), Some("fileuser"));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let user = warnings.iter().find(|w| w.contains("`user`")).unwrap();
    assert!(
        user.contains("fileuser") && user.contains("urluser"),
        "{user}"
    );
    let password = warnings.iter().find(|w| w.contains("`password`")).unwrap();
    assert!(
        !password.contains("filepw") && !password.contains("urlpw"),
        "{password}"
    );
    assert!(password.contains(notice), "{password}");
    // [database.migration]'s user against MORM_MIGRATION_URL.
    let (config, warnings) = load_warned(
        Some("[database.migration]\nuser = \"fileowner\"\n"),
        &[("MORM_MIGRATION_URL", "postgres://urlowner@mh/md")],
    );
    assert_eq!(config.migration.unwrap().user.as_deref(), Some("fileowner"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("[database.migration] `user`"),
        "{warnings:?}"
    );
    assert!(warnings[0].contains("fileowner") && warnings[0].contains("urlowner"));
    assert!(warnings[0].contains("MORM_MIGRATION_URL"));
    // sslmode = "disable" written against ?sslmode=require: the file wins.
    let (config, warnings) = load_warned(Some("[database]\nsslmode = \"disable\"\n"), &[url]);
    assert_eq!(config.database.sslmode, SslMode::Disable);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let w = &warnings[0];
    assert!(w.contains("`sslmode`") && w.contains("\"disable\"") && w.contains("\"require\""));
    assert!(w.contains("morm.toml") && w.contains(notice), "{w}");

    // No warning, and R-0062's result, in each of these.
    let quiet = |file: &str, vars: &[(&str, &str)]| -> Config {
        let (config, warnings) = load_warned(Some(file), vars);
        assert!(warnings.is_empty(), "{file}: {warnings:?}");
        config
    };
    let same = quiet("[database]\nhost = \"urlhost\"\nport = 6432\n", &[url]);
    assert_eq!(same.database.hosts, [tcp("urlhost", 6432)]);
    let no_port = quiet(
        "[database]\nport = 5433\n",
        &[("DATABASE_URL", "postgres://u@urlhost/d")],
    );
    assert_eq!(no_port.database.hosts, [tcp("urlhost", 5433)]);
    let placeholders = quiet(
        "[database]\nhost = \"${MORM_DB_HOST}\"\nport = \"${MORM_DB_PORT}\"\n",
        &[url],
    );
    assert_eq!(placeholders.database.hosts, [tcp("urlhost", 6432)]);
    let env_wins = quiet(
        "[database]\nhost = \"/run/postgresql\"\nport = 5433\n",
        &[url, ("MORM_DB_HOST", "envhost"), ("MORM_DB_PORT", "7000")],
    );
    assert_eq!(env_wins.database.hosts, [tcp("envhost", 7000)]);
    let profile = quiet("[pools.replica]\nhost = \"replica\"\n", &[url]);
    assert_eq!(
        profile.profiles["replica"].connection.hosts,
        [tcp("replica", 6432)]
    );
    let url_in_file = quiet(
        "[database]\nurl = \"postgres://u@filehost:6000/d\"\nport = 5433\n",
        &[],
    );
    assert_eq!(url_in_file.database.hosts, [tcp("filehost", 5433)]);
    quiet(SHIPPED, &[url]);
    quiet(
        SHIPPED,
        &[("DATABASE_URL", "postgres://x@y:1/z?sslmode=disable")],
    );
}

// ---------------------------------------------------------------------------
// Placeholders and a few kinds.

#[test]
fn placeholders_fill_in_anywhere_in_a_string() {
    let file = "[database]\nurl = \"postgres://${U}@${H}/app\"\n";
    let c = load_ok(Some(file), &[("U", "me"), ("H", "dbh")]).database;
    assert_eq!(c.hosts, [tcp("dbh", 5432)]);
    assert_eq!(c.user.as_deref(), Some("me"));
    let c = load_ok(Some(file), &[("U", "me")]).database;
    assert_eq!(
        c.hosts,
        [socket("/var/run/postgresql", 5432)],
        "one unset leaves it unset"
    );
    let e = load_err("[database]\nuser = \"${OPEN\"\n", &[]);
    assert!(
        e.contains("[database] user") && e.contains("no closing"),
        "{e}"
    );
    let e = load_err("[database]\nuser = \"${1X}\"\n", &[]);
    assert!(e.contains("doesn't name a variable"), "{e}");
}

// covers: R-0061, R-1273
#[test]
fn a_value_written_in_the_file_cant_hold_a_literal_placeholder_start() {
    // S10-12 (b): the message for an unclosed `${` says so and where such a
    // value goes; the password itself is never repeated.
    let e = load_err("[database]\npassword = \"a${b\"\n", &[]);
    assert!(e.contains("[database] password"), "{e}");
    assert!(e.contains("can't hold a literal `${`"), "{e}");
    assert!(e.contains("environment variable"), "{e}");
    assert!(!e.contains("a${b"), "{e}");
    // A variable's value is used as it is, `${` and all.
    let c = load_ok(
        Some("[database]\npassword = \"${APP_PASSWORD}\"\n"),
        &[("APP_PASSWORD", "a${b}c")],
    );
    assert_eq!(c.database.password.unwrap().expose(), "a${b}c");
    let c = load_ok(None, &[("MORM_DB_PASSWORD", "x${Y")]);
    assert_eq!(c.database.password.unwrap().expose(), "x${Y");
    // The shipped file's header says so too, as T-0320's test checks.
}

#[test]
fn the_settings_table_has_one_row_per_key_and_every_default_is_valid() {
    let mut seen = std::collections::BTreeSet::new();
    for row in SETTINGS {
        assert!(
            seen.insert((row.table, row.key)),
            "{:?} {} twice",
            row.table,
            row.key
        );
        if let Some(raw) = default_raw(row) {
            settings::parse(row.kind, &raw).unwrap_or_else(|e| panic!("{}: {e}", row.key));
        }
    }
    assert_eq!(
        settings::Show(Duration::from_millis(250)).to_string(),
        "250ms"
    );
    assert_eq!(settings::Show(Duration::from_secs(600)).to_string(), "10m");
}

// ---------------------------------------------------------------------------
// Step 31: `[lint]`, `mgr lint`'s accepted findings and its bounds.

// covers: R-1315
#[test]
fn lint_reads_its_accepted_findings_and_bounds() {
    let lint = load_ok(None, &[]).lint;
    assert!(lint.accept.is_empty());
    assert_eq!(
        (lint.big_table_rows, lint.big_table_size),
        (10_000, 10 << 20)
    );

    let file = "[lint]\naccept = [\"redundant-index:public.t.t_a\", \"data-loss:${WHICH}\"]\n\
                big_table_rows = 500\nbig_table_size = \"1G\"\n";
    let lint = load_ok(Some(file), &[("WHICH", "drop_column public.t")]).lint;
    assert_eq!(
        lint.accept,
        [
            "redundant-index:public.t.t_a",
            "data-loss:drop_column public.t"
        ]
    );
    assert_eq!((lint.big_table_rows, lint.big_table_size), (500, 1 << 30));
    // A variable it names that's unset leaves the setting at its default.
    assert!(load_ok(Some(file), &[]).lint.accept.is_empty());
    // The bounds' variables win over the file.
    let lint = load_ok(
        Some(file),
        &[
            ("MORM_LINT_BIG_TABLE_ROWS", "0"),
            ("MORM_LINT_BIG_TABLE_SIZE", "64K"),
        ],
    )
    .lint;
    assert_eq!((lint.big_table_rows, lint.big_table_size), (0, 64 << 10));

    // Anything but a list of text that isn't empty is refused, naming the key.
    for (bad, why) in [
        ("accept = \"data-loss:x\"", "it must be a list of text"),
        ("accept = [1]", "it must be a list of text"),
        ("accept = [\"\"]", "an item can't be empty"),
        ("big_table_rows = -1", "it must be a whole number"),
        ("big_table_size = 10", "a size is text"),
        ("accepts = []", "unknown key `accepts` in [lint]"),
    ] {
        let e = load_err(&format!("[lint]\n{bad}\n"), &[]);
        assert!(e.contains(why), "{bad}: {e}");
        assert!(e.contains("[lint]"), "{bad}: {e}");
    }
}
