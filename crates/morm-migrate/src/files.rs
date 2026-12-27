//! `morm-migrations/` (R-0595, R-0596): one folder per migration, its
//! number cosmetic, each with `up.sql` and `down.sql`, split into steps by
//! `-- morm:step tx | no-tx | batch size=N` markers, and `meta.json`:
//! `format`, `id`, `parent`, `phase`, `pg_major`, `schema_before`,
//! `schema_after`, `checksum`, `decisions`, `data_effect`,
//! `down_data_effect` and `op_data`.
//!
//! `id` is permanent and `parent` forms a chain, so two branches that each
//! add a migration on the same parent are found when merged (`diverged`),
//! and `rebase-chain` puts one after the other. Every file is written the
//! same way for the same input: keys in a fixed order, lists sorted, so a
//! rerun on the same models writes the same bytes. `checksum` is the
//! SHA-256 of `up.sql`, `down.sql` and `meta.json` with an empty checksum,
//! so an edit to any of them is found.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use morm_core::json::{self, Value};

use crate::error::{Error, Result};
use crate::plan::Plan;
use crate::scratch::{ChainMigration, ChainStep, StepKind};

/// The `format` this morm writes and the newest it reads.
pub const FORMAT: u32 = 1;

/// The marker that starts a step, before its kind.
pub const MARKER: &str = "-- morm:step ";

/// The rows a `batch` step morm writes takes at a time.
pub const BATCH_SIZE: u32 = 5000;

fn chain_error(message: impl Into<String>) -> Error {
    Error::Chain {
        message: message.into().into(),
    }
}

/// One decision as `meta.json` records it: its ID, kind, direction and
/// answer, and for a list, the lines it accepted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Recorded {
    /// Its ID.
    pub id: String,
    /// Its kind.
    pub kind: String,
    /// `up` or `down`.
    pub direction: String,
    /// The option chosen.
    pub answer: String,
    /// A list's lines `<signature> <hash>`.
    pub lines: Vec<String>,
}

/// A migration's `meta.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    /// The file format.
    pub format: u32,
    /// The permanent id.
    pub id: String,
    /// The migration before it, or `None` for the first.
    pub parent: Option<String>,
    /// `expand` or `contract` once step 41 splits them; `None` until then.
    pub phase: Option<String>,
    /// The scratch server's major version it was proven on.
    pub pg_major: u32,
    /// The fingerprint of the schema before its up.
    pub schema_before: String,
    /// The fingerprint of the schema after its up.
    pub schema_after: String,
    /// The SHA-256 of its files.
    pub checksum: String,
    /// Its decisions, sorted.
    pub decisions: Vec<Recorded>,
    /// The worst of its up's ops' effects on data: `none`, `retires`,
    /// `lossy` or `irreversible`.
    pub data_effect: String,
    /// The same for its down's ops, so `rollback` knows a down that loses
    /// data with the files gone (step 32's question 6).
    pub down_data_effect: String,
    /// What its ops store of their own (R-0989): `{"up": [..], "down": [..]}`.
    pub op_data: Value,
}

/// A migration read from `morm-migrations/`.
#[derive(Clone, Debug, PartialEq)]
pub struct Migration {
    /// Its folder.
    pub dir: PathBuf,
    /// Its `meta.json`.
    pub meta: Meta,
    /// Its `up.sql`.
    pub up: String,
    /// Its `down.sql`.
    pub down: String,
}

impl Migration {
    /// Its up, as the scratch replay runs it (R-0544).
    pub fn chain_migration(&self) -> Result<ChainMigration> {
        Ok(ChainMigration {
            id: self.meta.id.clone(),
            steps: split(&self.up)
                .map_err(|e| chain_error(format!("{}: {e}", self.dir.join("up.sql").display())))?,
        })
    }
}

/// Splits `sql` at its `-- morm:step` markers: each step's kind and its
/// SQL. Only blank lines and comments may come before the first marker.
pub fn split(sql: &str) -> Result<Vec<ChainStep>, String> {
    let mut steps: Vec<ChainStep> = Vec::new();
    for (n, line) in sql.lines().enumerate() {
        if let Some(kind) = line.trim_end().strip_prefix(MARKER) {
            let kind = match kind.trim() {
                "tx" => StepKind::Tx,
                "no-tx" => StepKind::NoTx,
                b if b
                    .strip_prefix("batch size=")
                    .is_some_and(|s| s.parse::<u32>().is_ok_and(|n| n > 0)) =>
                {
                    StepKind::Batch
                }
                other => {
                    return Err(format!(
                        "line {}: `{MARKER}{other}` isn't tx, no-tx or batch size=N",
                        n + 1
                    ));
                }
            };
            steps.push(ChainStep::new(kind, String::new()));
            continue;
        }
        match steps.last_mut() {
            Some(step) => {
                step.sql.push_str(line);
                step.sql.push('\n');
            }
            None if line.trim().is_empty() || line.trim_start().starts_with("--") => {}
            None => {
                return Err(format!(
                    "line {}: SQL before the first `{MARKER}` marker",
                    n + 1
                ));
            }
        }
    }
    Ok(steps)
}

/// `plan`'s steps as `up.sql` or `down.sql` holds them: each a marker,
/// then its statements, one per line ending with `;`. An empty plan is one
/// empty `tx` step, for hand-written SQL.
pub fn render(plan: &Plan) -> String {
    let mut out = String::new();
    if plan.steps.is_empty() {
        out.push_str(MARKER);
        out.push_str("tx\n");
        return out;
    }
    for step in &plan.steps {
        out.push_str(MARKER);
        match step.mode {
            crate::ops::TxMode::Batch => {
                let _ = write!(out, "batch size={BATCH_SIZE}");
            }
            mode => out.push_str(mode.as_str()),
        }
        out.push('\n');
        for statement in step.statements() {
            out.push_str(&statement);
            out.push_str(";\n");
        }
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in morm_core::names::sha256(bytes) {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// The checksum of a migration's files: the SHA-256 of `up.sql`, a NUL,
/// `down.sql`, a NUL, and `meta.json` as [`Meta::to_json`] writes it with
/// an empty checksum.
pub fn checksum(up: &str, down: &str, meta: &Meta) -> String {
    let mut blank = meta.clone();
    blank.checksum = String::new();
    let mut bytes = Vec::with_capacity(up.len() + down.len() + 1024);
    bytes.extend_from_slice(up.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(down.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(blank.to_json().as_bytes());
    sha256_hex(&bytes)
}

/// Writes `value` as JSON, at `indent` levels of two spaces.
pub fn write_value(out: &mut String, value: &Value, indent: usize) {
    let pad = |out: &mut String, n: usize| {
        for _ in 0..n {
            out.push_str("  ");
        }
    };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(n),
        Value::String(s) => json::write_str(out, s),
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                pad(out, indent + 1);
                write_value(out, item, indent + 1);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            pad(out, indent);
            out.push(']');
        }
        Value::Object(fields) if fields.is_empty() => out.push_str("{}"),
        Value::Object(fields) => {
            out.push_str("{\n");
            for (i, (k, v)) in fields.iter().enumerate() {
                pad(out, indent + 1);
                json::write_str(out, k);
                out.push_str(": ");
                write_value(out, v, indent + 1);
                out.push_str(if i + 1 < fields.len() { ",\n" } else { "\n" });
            }
            pad(out, indent);
            out.push('}');
        }
    }
}

fn string(s: &str) -> Value {
    Value::String(s.to_owned())
}

impl Meta {
    /// As `meta.json` holds it: keys in their fixed order, two spaces of
    /// indent, and a newline at the end.
    pub fn to_json(&self) -> String {
        let opt = |s: &Option<String>| s.as_deref().map_or(Value::Null, string);
        let decisions = self
            .decisions
            .iter()
            .map(|d| {
                let mut fields = vec![
                    ("id".to_owned(), string(&d.id)),
                    ("kind".to_owned(), string(&d.kind)),
                    ("direction".to_owned(), string(&d.direction)),
                    ("answer".to_owned(), string(&d.answer)),
                ];
                if !d.lines.is_empty() {
                    fields.push((
                        "lines".to_owned(),
                        Value::Array(d.lines.iter().map(|l| string(l)).collect()),
                    ));
                }
                Value::Object(fields)
            })
            .collect();
        let value = Value::Object(vec![
            ("format".to_owned(), Value::Number(self.format.to_string())),
            ("id".to_owned(), string(&self.id)),
            ("parent".to_owned(), opt(&self.parent)),
            ("phase".to_owned(), opt(&self.phase)),
            (
                "pg_major".to_owned(),
                Value::Number(self.pg_major.to_string()),
            ),
            ("schema_before".to_owned(), string(&self.schema_before)),
            ("schema_after".to_owned(), string(&self.schema_after)),
            ("checksum".to_owned(), string(&self.checksum)),
            ("decisions".to_owned(), Value::Array(decisions)),
            ("data_effect".to_owned(), string(&self.data_effect)),
            (
                "down_data_effect".to_owned(),
                string(&self.down_data_effect),
            ),
            ("op_data".to_owned(), self.op_data.clone()),
        ]);
        let mut out = String::new();
        write_value(&mut out, &value, 0);
        out.push('\n');
        out
    }

    /// Reads `meta.json`'s text, refusing a missing, unknown, repeated or
    /// mistyped key, and a format newer than this morm reads.
    pub fn from_json(text: &str) -> Result<Meta, String> {
        let value = json::parse(text).map_err(|e| e.to_string())?;
        let Value::Object(fields) = &value else {
            return Err("it isn't a JSON object".to_owned());
        };
        const KEYS: [&str; 12] = [
            "format",
            "id",
            "parent",
            "phase",
            "pg_major",
            "schema_before",
            "schema_after",
            "checksum",
            "decisions",
            "data_effect",
            "down_data_effect",
            "op_data",
        ];
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        if keys != KEYS {
            return Err(format!("its keys are {keys:?}, not {KEYS:?}"));
        }
        let get = |k: &str| value.get(k).expect("checked above");
        let text = |k: &str| {
            get(k)
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("`{k}` isn't text"))
        };
        let opt = |k: &str| match get(k) {
            Value::Null => Ok(None),
            v => v
                .as_str()
                .map(|s| Some(s.to_owned()))
                .ok_or_else(|| format!("`{k}` isn't text or null")),
        };
        let format = get("format").as_u32().ok_or("`format` isn't a number")?;
        if format == 0 || format > FORMAT {
            return Err(format!(
                "its format is {format}, and this morm-admin reads format {FORMAT}: upgrade \
                 morm-admin"
            ));
        }
        let mut decisions = Vec::new();
        for d in get("decisions")
            .as_array()
            .ok_or("`decisions` isn't a list")?
        {
            let field = |k: &str| {
                d.get(k)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| format!("a decision's `{k}` isn't text"))
            };
            let lines = match d.get("lines") {
                None => Vec::new(),
                Some(v) => v
                    .as_array()
                    .ok_or("a decision's `lines` isn't a list")?
                    .iter()
                    .map(|l| l.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                    .ok_or("a decision's `lines` holds something that isn't text")?,
            };
            decisions.push(Recorded {
                id: field("id")?,
                kind: field("kind")?,
                direction: field("direction")?,
                answer: field("answer")?,
                lines,
            });
        }
        Ok(Meta {
            format,
            id: text("id")?,
            parent: opt("parent")?,
            phase: opt("phase")?,
            pg_major: get("pg_major")
                .as_u32()
                .ok_or("`pg_major` isn't a number")?,
            schema_before: text("schema_before")?,
            schema_after: text("schema_after")?,
            checksum: text("checksum")?,
            decisions,
            data_effect: text("data_effect")?,
            down_data_effect: text("down_data_effect")?,
            op_data: get("op_data").clone(),
        })
    }
}

/// The migrations in `dir`, `[migrations] dir`, in chain order: none when
/// it doesn't exist or holds none. Each folder in it is a migration; a
/// file beside them is ignored. A folder that isn't a whole migration, a
/// checksum that doesn't match, a `parent` no migration has, two
/// migrations with one id, and a chain that forks (`diverged`, fixed with
/// `rebase-chain`) are refused, naming the folders.
pub fn read_chain(dir: &Path) -> Result<Vec<Migration>> {
    let found = read_all(dir)?;
    order(found)
}

/// Every migration folder in `dir`, by folder name.
pub fn read_all(dir: &Path) -> Result<Vec<Migration>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(chain_error(format!("{}: {e}", dir.display()))),
    };
    let mut dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| chain_error(format!("{}: {e}", dir.display())))?;
        if entry.path().is_dir() {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    let mut out = Vec::with_capacity(dirs.len());
    for d in dirs {
        out.push(read_one(&d)?);
    }
    Ok(out)
}

fn read_one(dir: &Path) -> Result<Migration> {
    let file = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path).map_err(|e| {
            chain_error(format!(
                "{} isn't a whole migration: {}: {e}",
                dir.display(),
                path.display()
            ))
        })
    };
    let (up, down, text) = (file("up.sql")?, file("down.sql")?, file("meta.json")?);
    let meta = Meta::from_json(&text)
        .map_err(|e| chain_error(format!("{}: {e}", dir.join("meta.json").display())))?;
    let sum = checksum(&up, &down, &meta);
    if sum != meta.checksum {
        return Err(chain_error(format!(
            "{}: the checksum in meta.json doesn't match its files, so one was edited or \
             damaged: put it back, or repair the chain",
            dir.display()
        )));
    }
    for (name, text) in [("up.sql", &up), ("down.sql", &down)] {
        split(text).map_err(|e| chain_error(format!("{}: {e}", dir.join(name).display())))?;
    }
    Ok(Migration {
        dir: dir.to_owned(),
        meta,
        up,
        down,
    })
}

/// A chain that forks: the migration both branches start from, or `None`
/// for two first migrations, and each branch's first migration's folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diverged {
    /// The id both branches' first migrations name as `parent`.
    pub parent: Option<String>,
    /// Each branch's first migration's folder, sorted.
    pub branches: Vec<PathBuf>,
}

fn diverged_error(d: &Diverged) -> Error {
    let folders: Vec<String> = d.branches.iter().map(|b| b.display().to_string()).collect();
    chain_error(format!(
        "the migration chain is diverged: {} each follow {}, as when two branches each added \
         a migration and were merged; run `morm-admin mgr rebase-chain` to put one after the \
         other",
        folders.join(" and "),
        d.parent
            .as_deref()
            .map_or("nothing".to_owned(), |p| format!("migration {p}"))
    ))
}

/// Children of each parent, by id.
fn children(found: &[Migration]) -> Result<BTreeMap<Option<&str>, Vec<usize>>> {
    let mut ids: BTreeMap<&str, &Path> = BTreeMap::new();
    for m in found {
        if let Some(other) = ids.insert(&m.meta.id, &m.dir) {
            return Err(chain_error(format!(
                "{} and {} have the same id {}",
                other.display(),
                m.dir.display(),
                m.meta.id
            )));
        }
    }
    let mut by: BTreeMap<Option<&str>, Vec<usize>> = BTreeMap::new();
    for (i, m) in found.iter().enumerate() {
        if let Some(p) = &m.meta.parent
            && !ids.contains_key(p.as_str())
        {
            return Err(chain_error(format!(
                "{}'s parent {p} is no migration in the chain",
                m.dir.display()
            )));
        }
        by.entry(m.meta.parent.as_deref()).or_default().push(i);
    }
    Ok(by)
}

/// Where `found` forks, if it does.
pub fn fork(found: &[Migration]) -> Result<Option<Diverged>> {
    let by = children(found)?;
    Ok(by.iter().find(|(_, c)| c.len() > 1).map(|(p, c)| Diverged {
        parent: p.map(str::to_owned),
        branches: c.iter().map(|i| found[*i].dir.clone()).collect(),
    }))
}

fn order(found: Vec<Migration>) -> Result<Vec<Migration>> {
    if found.is_empty() {
        return Ok(found);
    }
    if let Some(d) = fork(&found)? {
        return Err(diverged_error(&d));
    }
    let by = children(&found)?;
    let mut ordered = Vec::with_capacity(found.len());
    let mut at: Option<&str> = None;
    while let Some(next) = by.get(&at).and_then(|c| c.first()) {
        ordered.push(*next);
        at = Some(&found[*next].meta.id);
    }
    if ordered.len() != found.len() {
        return Err(chain_error(
            "the migration chain has a loop: a migration's parent follows it",
        ));
    }
    let mut slots: Vec<Option<Migration>> = found.into_iter().map(Some).collect();
    Ok(ordered
        .into_iter()
        .map(|i| slots[i].take().expect("each once"))
        .collect())
}

/// The folder name for the `number`th migration called `name`: four
/// digits, an underscore and the name, its characters other than letters,
/// digits, `-` and `_` written `_`.
pub fn folder_name(number: usize, name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{number:04}_{clean}")
}

/// Writes a migration into `dir`, refusing a folder that's already there:
/// its files are written into a hidden folder beside it first, then moved
/// into place, so a stopped run never leaves half a migration.
pub fn write(dir: &Path, folder: &str, up: &str, down: &str, meta: &Meta) -> Result<PathBuf> {
    let target = dir.join(folder);
    if target.exists() {
        return Err(chain_error(format!("{} already exists", target.display())));
    }
    std::fs::create_dir_all(dir).map_err(|e| chain_error(format!("{}: {e}", dir.display())))?;
    let staging = dir.join(format!(".{folder}.writing"));
    let io = |e: std::io::Error| chain_error(format!("{}: {e}", staging.display()));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(io)?;
    }
    std::fs::create_dir(&staging).map_err(io)?;
    std::fs::write(staging.join("up.sql"), up).map_err(io)?;
    std::fs::write(staging.join("down.sql"), down).map_err(io)?;
    std::fs::write(staging.join("meta.json"), meta.to_json()).map_err(io)?;
    std::fs::rename(&staging, &target).map_err(io)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: &str, parent: Option<&str>) -> Meta {
        Meta {
            format: FORMAT,
            id: id.to_owned(),
            parent: parent.map(str::to_owned),
            phase: None,
            pg_major: 18,
            schema_before: "a".repeat(64),
            schema_after: "b".repeat(64),
            checksum: String::new(),
            decisions: vec![Recorded {
                id: format!("{id}/lossy/public.t.c/0123456789abcdef"),
                kind: "lossy".into(),
                direction: "up".into(),
                answer: "accept".into(),
                lines: Vec::new(),
            }],
            data_effect: "lossy".into(),
            down_data_effect: "none".into(),
            op_data: Value::Object(vec![
                ("up".into(), Value::Array(Vec::new())),
                ("down".into(), Value::Array(Vec::new())),
            ]),
        }
    }

    fn put(dir: &Path, folder: &str, id: &str, parent: Option<&str>) {
        let up = "-- morm:step tx\nCREATE TABLE t (a int);\n";
        let down = "-- morm:step tx\nDROP TABLE t;\n";
        let mut m = meta(id, parent);
        m.checksum = checksum(up, down, &m);
        write(dir, folder, up, down, &m).unwrap();
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("morm-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    // covers: R-0595
    #[test]
    fn up_sql_splits_at_its_markers() {
        let steps = split(
            "-- a comment\n\n-- morm:step tx\nA;\nB;\n-- morm:step no-tx\nC;\n\
             -- morm:step batch size=5000\nD;\n",
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                ChainStep::new(StepKind::Tx, "A;\nB;\n"),
                ChainStep::new(StepKind::NoTx, "C;\n"),
                ChainStep::new(StepKind::Batch, "D;\n"),
            ]
        );
        assert!(
            split("SELECT 1;\n")
                .unwrap_err()
                .contains("before the first")
        );
        assert!(
            split("-- morm:step batch size=0\n")
                .unwrap_err()
                .contains("isn't tx")
        );
        assert_eq!(render(&Plan { steps: Vec::new() }), "-- morm:step tx\n");
    }

    // covers: R-0596
    #[test]
    fn meta_json_reads_back_and_its_checksum_covers_every_file() {
        let mut m = meta("aa", None);
        m.checksum = checksum("u", "d", &m);
        let text = m.to_json();
        assert!(text.starts_with("{\n  \"format\": 1,\n  \"id\": \"aa\",\n  \"parent\": null,"));
        assert_eq!(Meta::from_json(&text).unwrap(), m);
        assert_ne!(checksum("u ", "d", &m), m.checksum);
        assert_ne!(checksum("u", "d ", &m), m.checksum);
        let mut other = m.clone();
        other.data_effect = "none".into();
        assert_ne!(checksum("u", "d", &other), m.checksum);
        let mut other = m.clone();
        other.down_data_effect = "lossy".into();
        assert_ne!(checksum("u", "d", &other), m.checksum);
        let newer = text.replacen("\"format\": 1", "\"format\": 2", 1);
        assert!(Meta::from_json(&newer).unwrap_err().contains("upgrade"));
        let extra = text.replacen("{\n", "{\n  \"x\": 1,\n", 1);
        assert!(Meta::from_json(&extra).unwrap_err().contains("keys"));
    }

    // covers: R-0596
    #[test]
    fn the_chain_follows_parents_and_a_fork_is_diverged() {
        let dir = temp("chain");
        assert!(read_chain(&dir).unwrap().is_empty());
        // The folder number is cosmetic: the chain follows parent.
        put(&dir, "0002_first", "aa", None);
        put(&dir, "0001_second", "bb", Some("aa"));
        let chain = read_chain(&dir).unwrap();
        let ids: Vec<&str> = chain.iter().map(|m| m.meta.id.as_str()).collect();
        assert_eq!(ids, ["aa", "bb"]);
        put(&dir, "0002_other", "cc", Some("aa"));
        let e = read_chain(&dir).unwrap_err().to_string();
        assert!(e.contains("diverged") && e.contains("rebase-chain"), "{e}");
        let d = fork(&read_all(&dir).unwrap()).unwrap().unwrap();
        assert_eq!(d.parent.as_deref(), Some("aa"));
        assert_eq!(d.branches.len(), 2);
        // An edited file is found.
        std::fs::write(dir.join("0002_other/up.sql"), "-- morm:step tx\nX;\n").unwrap();
        let e = read_chain(&dir).unwrap_err().to_string();
        assert!(e.contains("checksum"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(folder_name(7, "add products!"), "0007_add_products_");
    }
}
