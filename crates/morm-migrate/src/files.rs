//! `morm-migrations/` (R-0595, R-0596): one folder per migration, its
//! number cosmetic, each with `up.sql` and `down.sql`, split into steps by
//! `-- morm:step tx | no-tx | batch size=N` markers, and `meta.json`:
//! `format`, `id`, `parent`, `phase`, `pg_major`, `schema_before`,
//! `schema_after`, `objects`, `checksum`, `decisions`, `data_effect`,
//! `down_data_effect`, `hand_written` and `op_data`.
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
    /// The objects the chain manages after its up, sorted, each as
    /// [`Schema::objects`](crate::schema::Schema::objects) names it: what
    /// step 33's live read covers after its up, with its parent's, and
    /// before the next migration's, so the fingerprint it builds there is
    /// of these alone (S32-8, S32-24). What a fresh database has of its own
    /// is among them only once a migration changed it
    /// ([`managed`](crate::fingerprint::managed), S32-43).
    pub objects: Vec<String>,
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
    /// Whether `makemigrations --empty` wrote it, for SQL written by hand:
    /// while it's the chain's last migration, an edit to its `up.sql` or
    /// `down.sql` is proven by the next `makemigrations`, which writes its
    /// fingerprints, data effects and checksum again (S32-4).
    pub hand_written: bool,
    /// What its ops store of their own (R-0989): `{"up": [..], "down": [..]}`.
    pub op_data: Value,
}

/// The values `data_effect` and `down_data_effect` may hold.
pub const DATA_EFFECTS: [&str; 4] = ["none", "retires", "lossy", "irreversible"];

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
    /// A migration `makemigrations --empty` wrote whose files were edited
    /// since: its checksum no longer matches, and only `makemigrations`,
    /// which proves it, reads it, while it's the chain's last (S32-4).
    pub edited: bool,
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
            (
                "objects".to_owned(),
                Value::Array(self.objects.iter().map(|o| string(o)).collect()),
            ),
            ("checksum".to_owned(), string(&self.checksum)),
            ("decisions".to_owned(), Value::Array(decisions)),
            ("data_effect".to_owned(), string(&self.data_effect)),
            (
                "down_data_effect".to_owned(),
                string(&self.down_data_effect),
            ),
            ("hand_written".to_owned(), Value::Bool(self.hand_written)),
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
        const KEYS: [&str; 14] = [
            "format",
            "id",
            "parent",
            "phase",
            "pg_major",
            "schema_before",
            "schema_after",
            "objects",
            "checksum",
            "decisions",
            "data_effect",
            "down_data_effect",
            "hand_written",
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
        // `rollback` reads these to refuse a down that loses data (R-0951),
        // so a value it wouldn't know is refused here.
        let effect = |k: &str| {
            let v = text(k)?;
            if DATA_EFFECTS.contains(&v.as_str()) {
                Ok(v)
            } else {
                Err(format!(
                    "`{k}` is {v:?}, which isn't one of {}",
                    DATA_EFFECTS.join(", ")
                ))
            }
        };
        let objects = get("objects")
            .as_array()
            .ok_or("`objects` isn't a list")?
            .iter()
            .map(|o| o.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or("`objects` holds something that isn't text")?;
        let hand_written = match get("hand_written") {
            Value::Bool(b) => *b,
            _ => return Err("`hand_written` isn't true or false".to_owned()),
        };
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
            objects,
            checksum: text("checksum")?,
            decisions,
            data_effect: effect("data_effect")?,
            down_data_effect: effect("down_data_effect")?,
            hand_written,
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
    let chain = order(read_all(dir)?)?;
    if let Some(m) = chain.iter().find(|m| m.edited) {
        return Err(edited_error(m, &chain));
    }
    Ok(chain)
}

/// [`read_chain`], but the chain's last migration may be one
/// `makemigrations --empty` wrote and a person edited since
/// ([`Migration::edited`]), which `makemigrations` proves (S32-4).
pub fn read_chain_to_prove(dir: &Path) -> Result<Vec<Migration>> {
    let chain = order(read_all(dir)?)?;
    let last = chain.len().saturating_sub(1);
    if let Some((_, m)) = chain
        .iter()
        .enumerate()
        .find(|(i, m)| m.edited && *i != last)
    {
        return Err(edited_error(m, &chain));
    }
    Ok(chain)
}

fn edited_error(m: &Migration, chain: &[Migration]) -> Error {
    let last = chain.last().is_some_and(|l| l.dir == m.dir);
    chain_error(if last {
        format!(
            "{} was written by makemigrations --empty and its SQL was edited since, so it isn't \
             proven: run `morm-admin mgr makemigrations`, which proves it on scratch and writes \
             its fingerprints and checksum",
            m.dir.display()
        )
    } else {
        format!(
            "{}: the checksum in meta.json doesn't match its files, and a migration follows it, \
             so it was edited after makemigrations proved it: put it back, or repair the chain",
            m.dir.display()
        )
    })
}

/// Every migration folder in `dir`, by folder name. A folder whose name
/// starts with `.` is never a migration: it's a writer's staging folder
/// ([`write()`]'s `.<folder>.writing`, which a run stopped while writing can
/// leave and the next [`write()`] removes), or one a person hid. A
/// `rebase-chain` stopped part way is named, with how to finish it.
pub fn read_all(dir: &Path) -> Result<Vec<Migration>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(chain_error(format!("{}: {e}", dir.display()))),
    };
    if dir.join(REBASE).join(READY).exists() {
        return Err(chain_error(format!(
            "{}: a rebase-chain stopped part way, with its new folders ready in {}: run \
             `morm-admin mgr rebase-chain` again to finish it",
            dir.display(),
            dir.join(REBASE).display()
        )));
    }
    let mut dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| chain_error(format!("{}: {e}", dir.display())))?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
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
    let edited = sum != meta.checksum;
    if edited && !meta.hand_written {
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
        edited,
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

/// Two folders holding one migration id: the same change made on two
/// branches, since an id is built from the parent, the schema before and
/// the models (R-0596). `same` when their three files match, the folder
/// apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twins {
    /// The folder that sorts first, which `rebase-chain` keeps.
    pub kept: PathBuf,
    /// The other.
    pub other: PathBuf,
    /// Whether their files match.
    pub same: bool,
}

impl Twins {
    /// What it means and how to go on.
    pub fn message(&self) -> String {
        if self.same {
            format!(
                "{} and {} are the same migration, as when two branches made the same change \
                 and were merged: their files match, so one is enough; run `morm-admin mgr \
                 rebase-chain`, which removes {}, or delete that folder yourself",
                self.kept.display(),
                self.other.display(),
                self.other.display()
            )
        } else {
            format!(
                "{} and {} have the same id and parent, as when two branches made the same \
                 change and were merged, but made it differently (their files differ, such as \
                 one answering a decision rename and the other drop): keep one and delete the \
                 other's folder, then run makemigrations again; on a database that applied the \
                 deleted one, put it back to the kept one's schema by hand and repair its \
                 ledger row with `morm-admin mgr repair`",
                self.kept.display(),
                self.other.display()
            )
        }
    }
}

/// Every pair of folders in `found` holding one id.
pub fn twins(found: &[Migration]) -> Vec<Twins> {
    let mut out = Vec::new();
    for (i, a) in found.iter().enumerate() {
        for b in &found[i + 1..] {
            if a.meta.id == b.meta.id {
                let (kept, other) = if a.dir <= b.dir { (a, b) } else { (b, a) };
                out.push(Twins {
                    kept: kept.dir.clone(),
                    other: other.dir.clone(),
                    same: a.up == b.up && a.down == b.down && a.meta.to_json() == b.meta.to_json(),
                });
            }
        }
    }
    out
}

/// Children of each parent, by id.
fn children(found: &[Migration]) -> Result<BTreeMap<Option<&str>, Vec<usize>>> {
    if let Some(t) = twins(found).first() {
        return Err(chain_error(format!(
            "the migration chain is diverged: {}",
            t.message()
        )));
    }
    let mut ids: BTreeMap<&str, &Path> = BTreeMap::new();
    for m in found {
        ids.insert(&m.meta.id, &m.dir);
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

/// Writes `text` to `path` and flushes it to disk.
fn write_synced(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut f = std::fs::File::create(path)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}

/// Flushes a folder's entries to disk, so a rename in it survives a power
/// cut. Where a folder can't be opened as a file, as on Windows, it's left
/// to the file system.
fn sync_dir(dir: &Path) -> std::io::Result<()> {
    match std::fs::File::open(dir) {
        Ok(f) => f.sync_all().or(Ok(())),
        Err(_) => Ok(()),
    }
}

/// The staging folders [`write()`] leaves when a run stops while writing:
/// each `.<folder>.writing` in `dir`, and a [`REBASE`] with no [`READY`].
pub fn stale_staging(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(std::result::Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with('.')
                && n.ends_with(".writing")
                && e.path().is_dir()
                // A rebase to finish is never stale.
                && !(n == REBASE && e.path().join(READY).exists())
        })
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// Writes one migration's three files into `folder`, a new folder, each
/// flushed to disk, and then the folder's entries.
fn write_files(folder: &Path, up: &str, down: &str, meta: &Meta) -> std::io::Result<()> {
    std::fs::create_dir(folder)?;
    write_synced(&folder.join("up.sql"), up)?;
    write_synced(&folder.join("down.sql"), down)?;
    write_synced(&folder.join("meta.json"), &meta.to_json())?;
    sync_dir(folder)
}

/// Writes a migration into `dir`, refusing a folder that's already there:
/// its files are written into a hidden folder beside it first, each
/// flushed to disk, then the folder is moved into place, so a stopped run,
/// or a power cut, never leaves half a migration where the chain reads
/// one. Staging folders an earlier run left are removed first.
pub fn write(dir: &Path, folder: &str, up: &str, down: &str, meta: &Meta) -> Result<PathBuf> {
    let target = dir.join(folder);
    if target.exists() {
        return Err(chain_error(format!("{} already exists", target.display())));
    }
    std::fs::create_dir_all(dir).map_err(|e| chain_error(format!("{}: {e}", dir.display())))?;
    for stale in stale_staging(dir) {
        std::fs::remove_dir_all(&stale)
            .map_err(|e| chain_error(format!("{}: {e}", stale.display())))?;
    }
    let staging = dir.join(format!(".{folder}.writing"));
    let io = |e: std::io::Error| chain_error(format!("{}: {e}", staging.display()));
    write_files(&staging, up, down, meta).map_err(io)?;
    std::fs::rename(&staging, &target).map_err(io)?;
    sync_dir(dir).map_err(io)?;
    Ok(target)
}

/// Writes `meta` as the `meta.json` of the migration in `folder`, through a
/// hidden file beside it, flushed, then moved over it, so a stop leaves the
/// old file or the new one.
pub fn rewrite_meta(folder: &Path, meta: &Meta) -> Result<()> {
    let staged = folder.join(".meta.json.writing");
    let io = |e: std::io::Error| chain_error(format!("{}: {e}", staged.display()));
    write_synced(&staged, &meta.to_json()).map_err(io)?;
    std::fs::rename(&staged, folder.join("meta.json")).map_err(io)?;
    sync_dir(folder).map_err(io)
}

/// The folder `rebase-chain` works in, in `dir`: its new folders in
/// [`NEW`], the old ones it takes out in [`OLD`], and [`READY`].
pub const REBASE: &str = ".rebase-chain.writing";

/// The file in [`REBASE`] that says every new folder is written, so the
/// rebase is finished by moving them in. It lists every old folder the
/// rebase takes out, one name a line, and is there from the last new
/// folder's writing to the last move, never half written.
pub const READY: &str = "ready";

/// The folder in [`REBASE`] that holds each new folder until it's moved in.
pub const NEW: &str = "new";

/// The folder in [`REBASE`] each old folder is moved to, whole, until the
/// rebase is done.
pub const OLD: &str = "old";

/// One moved migration, as [`rebase`] writes it: its old folder, its new
/// one, and its files.
#[derive(Clone, Debug)]
pub struct Moving {
    /// Its folder now.
    pub from: PathBuf,
    /// Its folder after, in the same `dir`.
    pub to: PathBuf,
    /// Its `up.sql`.
    pub up: String,
    /// Its `down.sql`.
    pub down: String,
    /// Its new `meta.json`.
    pub meta: Meta,
    /// A folder to remove: a second copy of one migration (R-0596).
    pub remove: bool,
}

/// Each change a rebase makes to the disk goes through one of these, so a
/// test can stop it before any one of them, as a kill would.
mod disk {
    use std::io::Result;
    use std::path::Path;

    #[cfg(test)]
    std::thread_local! {
        /// How many more changes this thread makes before every one fails.
        pub static LEFT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    }

    fn step() -> Result<()> {
        #[cfg(test)]
        if let Some(n) = LEFT.get() {
            if n == 0 {
                return Err(std::io::Error::other("stopped here"));
            }
            LEFT.set(Some(n - 1));
        }
        Ok(())
    }

    pub fn create_dir(path: &Path) -> Result<()> {
        step()?;
        std::fs::create_dir(path)
    }

    /// Two changes: the file made, and its text written and flushed.
    pub fn write(path: &Path, text: &str) -> Result<()> {
        use std::io::Write as _;
        step()?;
        let mut f = std::fs::File::create(path)?;
        step()?;
        f.write_all(text.as_bytes())?;
        f.sync_all()
    }

    pub fn rename(from: &Path, to: &Path) -> Result<()> {
        step()?;
        std::fs::rename(from, to)
    }

    pub fn remove_file(path: &Path) -> Result<()> {
        step()?;
        std::fs::remove_file(path)
    }

    /// Removes a folder and all in it, one entry at a time.
    pub fn remove_tree(path: &Path) -> Result<()> {
        for e in std::fs::read_dir(path)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                remove_tree(&e.path())?;
            } else {
                remove_file(&e.path())?;
            }
        }
        step()?;
        std::fs::remove_dir(path)
    }
}

fn folder_of(path: &Path) -> &str {
    path.file_name().and_then(|f| f.to_str()).unwrap_or("")
}

/// Moves migrations in `dir` as `rebase-chain` decided, all or none: every
/// new folder is written into [`REBASE`] first, each file flushed, then
/// [`READY`], which lists every old folder by name; only then is anything
/// in `dir` touched, as [`finish_rebase`] says. A failure or a stop before
/// [`READY`] leaves the chain as it was; a stop after it is named by
/// [`read_all`] and finished by [`finish_rebase`], which `rebase-chain`
/// runs first.
pub fn rebase(dir: &Path, moves: &[Moving]) -> Result<()> {
    let staging = dir.join(REBASE);
    let io = |e: std::io::Error| chain_error(format!("{}: {e}", staging.display()));
    if staging.exists() {
        disk::remove_tree(&staging).map_err(io)?;
    }
    let written = (|| {
        disk::create_dir(&staging)?;
        let new = staging.join(NEW);
        disk::create_dir(&new)?;
        disk::create_dir(&staging.join(OLD))?;
        let mut old = String::new();
        for m in moves {
            old.push_str(folder_of(&m.from));
            old.push('\n');
            if m.remove {
                continue;
            }
            let folder = new.join(folder_of(&m.to));
            disk::create_dir(&folder)?;
            disk::write(&folder.join("up.sql"), &m.up)?;
            disk::write(&folder.join("down.sql"), &m.down)?;
            disk::write(&folder.join("meta.json"), &m.meta.to_json())?;
            sync_dir(&folder)?;
        }
        sync_dir(&new)?;
        let listed = staging.join("ready.writing");
        disk::write(&listed, &old)?;
        sync_dir(&staging)?;
        sync_dir(dir)?;
        disk::rename(&listed, &staging.join(READY))?;
        sync_dir(&staging)
    })();
    if let Err(e) = written {
        if !staging.join(READY).exists() {
            let _ = disk::remove_tree(&staging);
        }
        return Err(io(e));
    }
    finish_rebase(dir).map(|_| ())
}

/// Finishes a [`rebase`] whose new folders are all written, from wherever
/// it stopped, and says whether there was one to finish. Each old folder
/// [`READY`] lists is renamed into [`OLD`], whole, so none is ever half
/// removed where the chain is read; then each new one is renamed in; then
/// [`READY`] goes, and only after it, the rest of [`REBASE`] is removed. A
/// listed name already in [`OLD`] is done: a folder in `dir` with that name
/// is a new one that took it. A [`REBASE`] with no [`READY`] is one whose
/// moves never began or are all made, and is removed.
pub fn finish_rebase(dir: &Path) -> Result<bool> {
    let staging = dir.join(REBASE);
    let io = |e: std::io::Error| chain_error(format!("{}: {e}", staging.display()));
    let ready = staging.join(READY);
    if !ready.exists() {
        if staging.exists() {
            disk::remove_tree(&staging).map_err(io)?;
        }
        return Ok(false);
    }
    let old = staging.join(OLD);
    let listed = std::fs::read_to_string(&ready).map_err(io)?;
    for name in listed.lines().filter(|n| !n.is_empty()) {
        let (from, to) = (dir.join(name), old.join(name));
        if !to.exists() && from.exists() {
            disk::rename(&from, &to).map_err(io)?;
        }
    }
    sync_dir(&old).map_err(io)?;
    sync_dir(dir).map_err(io)?;
    let mut new: Vec<PathBuf> = std::fs::read_dir(staging.join(NEW))
        .map_err(io)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()
        .map_err(io)?;
    new.sort();
    for path in &new {
        let target = dir.join(folder_of(path));
        if target.exists() {
            return Err(chain_error(format!(
                "{} is in the way of the rebase-chain that stopped part way, which moves its own \
                 folder of that name there: move it out of {}, and run `morm-admin mgr \
                 rebase-chain` again to finish it",
                target.display(),
                dir.display()
            )));
        }
        disk::rename(path, &target).map_err(io)?;
    }
    sync_dir(dir).map_err(io)?;
    disk::remove_file(&ready).map_err(io)?;
    sync_dir(&staging).map_err(io)?;
    disk::remove_tree(&staging).map_err(io)?;
    sync_dir(dir).map_err(io)?;
    Ok(true)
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
            objects: vec!["table \"public\" \"t\"".into()],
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
            hand_written: false,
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
        // S32-15: a data effect rollback wouldn't know is refused.
        let odd = text.replacen(
            "\"data_effect\": \"lossy\"",
            "\"data_effect\": \"loosy\"",
            1,
        );
        let e = Meta::from_json(&odd).unwrap_err();
        assert!(e.contains("`data_effect` is \"loosy\""), "{e}");
        let odd = text.replacen(
            "\"down_data_effect\": \"none\"",
            "\"down_data_effect\": \"some\"",
            1,
        );
        assert!(
            Meta::from_json(&odd)
                .unwrap_err()
                .contains("down_data_effect")
        );
    }

    // S32-7: a staging folder a stopped run left is never read as a
    // migration, whole or not, and the next write removes it.
    // covers: R-0595
    #[test]
    fn a_stopped_writes_staging_folder_is_skipped_and_cleaned() {
        let dir = temp("staging");
        put(&dir, "0001_first", "aa", None);
        let half = dir.join(".0002_x.writing");
        std::fs::create_dir(&half).unwrap();
        std::fs::write(half.join("up.sql"), "-- morm:step tx\n").unwrap();
        let whole = dir.join(".0002_y.writing");
        copy(&dir.join("0001_first"), &whole);
        assert_eq!(read_chain(&dir).unwrap().len(), 1);
        assert_eq!(stale_staging(&dir), [half.clone(), whole.clone()]);
        put(&dir, "0002_second", "bb", Some("aa"));
        assert!(!half.exists() && !whole.exists());
        assert_eq!(read_chain(&dir).unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for f in ["up.sql", "down.sql", "meta.json"] {
            std::fs::copy(from.join(f), to.join(f)).unwrap();
        }
    }

    fn tree(dir: &Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                for (n, t) in tree(&p) {
                    out.push((format!("{}/{n}", folder_of(&p)), t));
                }
                out.push((format!("{}/", folder_of(&p)), String::new()));
            } else {
                out.push((
                    folder_of(&p).to_owned(),
                    std::fs::read_to_string(&p).unwrap(),
                ));
            }
        }
        out.sort();
        out
    }

    /// A diverged chain whose moved folders keep their default names, so an
    /// old folder's name is also a new one's, with a second copy to remove.
    fn forked(name: &str) -> (PathBuf, Vec<Moving>) {
        let dir = temp(name);
        put(&dir, "0001_a", "aa", None);
        put(&dir, "0002_b", "bb", Some("aa"));
        put(&dir, "0002_migration", "cc", Some("aa"));
        put(&dir, "0003_migration", "dd", Some("cc"));
        copy(&dir.join("0002_b"), &dir.join("0002_twin"));
        let moved = |from: &str, to: &str, parent: &str| {
            let mut m = read_one(&dir.join(from)).unwrap();
            m.meta.parent = Some(parent.to_owned());
            m.meta.checksum = checksum(&m.up, &m.down, &m.meta);
            Moving {
                from: dir.join(from),
                to: dir.join(to),
                up: m.up,
                down: m.down,
                meta: m.meta,
                remove: false,
            }
        };
        let mut twin = moved("0002_twin", "0002_twin", "aa");
        twin.remove = true;
        let moves = vec![
            twin,
            moved("0002_migration", "0003_migration", "bb"),
            moved("0003_migration", "0004_migration", "cc"),
        ];
        (dir, moves)
    }

    /// Runs `work`, stopped before its change number `at` to the disk, as a
    /// kill there would leave it; whether it got to its end.
    fn stopped<T>(at: usize, work: impl FnOnce() -> Result<T>) -> bool {
        disk::LEFT.set(Some(at));
        let done = work().is_ok();
        disk::LEFT.set(None);
        done
    }

    // S32-6 and S32-23: a rebase stopped before any one of its changes to
    // the disk, every file's removal among them, leaves the chain as it was
    // or is finished by the next run, itself stopped anywhere.
    // covers: R-0596
    #[test]
    fn a_rebase_stopped_at_any_point_is_finished_by_the_next_run() {
        let (dir, moves) = forked("rebase-all");
        let before = tree(&dir);
        rebase(&dir, &moves).unwrap();
        let after = tree(&dir);
        let ids: Vec<String> = read_chain(&dir)
            .unwrap()
            .into_iter()
            .map(|m| m.meta.id)
            .collect();
        assert_eq!(ids, ["aa", "bb", "cc", "dd"]);
        assert!(!dir.join("0002_twin").exists() && !dir.join(REBASE).exists());
        std::fs::remove_dir_all(&dir).unwrap();

        let (mut untouched, mut finished, mut at) = (0, 0, 0);
        loop {
            let (dir, moves) = forked("rebase-stop");
            if stopped(at, || rebase(&dir, &moves)) {
                assert_eq!(tree(&dir), after);
                std::fs::remove_dir_all(&dir).unwrap();
                break;
            }
            let ready = dir.join(REBASE).join(READY).exists();
            if ready {
                // Every reader names it, and how to finish it.
                let e = read_chain(&dir).unwrap_err().to_string();
                assert!(e.contains("rebase-chain stopped part way"), "{at}: {e}");
            }
            // The next run, stopped at each point in turn, then let through.
            let left = temp("rebase-left");
            copy_tree(&dir, &left);
            let mut again = 0;
            while !stopped(again, || finish_rebase(&dir)) {
                finish_rebase(&dir).unwrap();
                let now = tree(&dir);
                assert!(now == after || (!ready && now == before), "{at}, {again}");
                std::fs::remove_dir_all(&dir).unwrap();
                copy_tree(&left, &dir);
                again += 1;
            }
            std::fs::remove_dir_all(&left).unwrap();
            let now = tree(&dir);
            if now == before {
                assert!(!ready, "{at}");
                untouched += 1;
            } else {
                assert_eq!(now, after, "{at}");
                finished += 1;
            }
            std::fs::remove_dir_all(&dir).unwrap();
            at += 1;
        }
        assert!(untouched > 10 && finished > 10, "{untouched}, {finished}");
    }

    fn copy_tree(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let p = e.unwrap().path();
            let t = to.join(folder_of(&p));
            if p.is_dir() {
                copy_tree(&p, &t);
            } else {
                std::fs::copy(&p, &t).unwrap();
            }
        }
    }

    // S32-23: a folder made meanwhile under a name the rebase moves to is
    // named, never overwritten, and the rebase is finished once it's gone.
    // covers: R-0596
    #[test]
    fn a_folder_in_a_stopped_rebases_way_is_named() {
        let (dir, moves) = forked("rebase-way");
        let mut at = 0;
        while !dir.join(REBASE).join(READY).exists() {
            assert!(!stopped(at, || rebase(&dir, &moves)));
            at += 1;
        }
        let way = dir.join("0004_migration");
        std::fs::create_dir(&way).unwrap();
        let e = finish_rebase(&dir).unwrap_err().to_string();
        assert!(
            e.contains("0004_migration is in the way") && e.contains("rebase-chain"),
            "{e}"
        );
        std::fs::remove_dir(&way).unwrap();
        assert!(finish_rebase(&dir).unwrap());
        assert!(!finish_rebase(&dir).unwrap(), "nothing left to finish");
        assert_eq!(read_chain(&dir).unwrap().len(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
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
