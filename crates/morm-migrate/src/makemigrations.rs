//! `makemigrations` (R-0589, R-0949): a migration is written only after
//! it's proven on scratch, with every rename, lossy change and missing
//! backfill a decision with an ID, evidence and options (R-0587).
//!
//! It reads `morm-migrations/`, replays the chain into database A and
//! builds the models in database B (R-0595, step 29's replay), refuses a
//! model whose `extensions` scratch doesn't have (R-0549) or that uses a
//! feature `[migrations] min_postgres` can't run (R-0602), and plans the
//! ops from A to B. Then, in a fresh database A, with synthetic rows in
//! it, it proves:
//!
//! 1. `up` reaches the models exactly (R-0590);
//! 2. `down` returns to the previous schema exactly (R-0591);
//! 3. `up` again gives the same fingerprint (R-0592);
//! 4. with data: the columns the up keeps hold the same rows after up and
//!    down, rows inserted and updated after the up go in, and each op's
//!    preflight checks (R-0989) and proof checks pass (R-0593);
//! 5. `lint` passes, or each finding is accepted (R-0594).
//!
//! Only then are `up.sql`, `down.sql` and `meta.json` written. Exit codes
//! (R-0588): `0` ok, `1` error, `2` refused by a guard, `3` open
//! decisions; a refusal beside an open decision is `2`.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use morm_core::config::Config;
use morm_core::json::Value;
use morm_core::manifest::Manifest;

use crate::decision::{Answers, Decision, Declared, Direction, Object, Resolved, hash16, resolve};
use crate::error::{Error, Result};
use crate::files::{self, Meta, Migration, Recorded};
use crate::lint::{self, Finding};
use crate::ops::{DataEffect, Op, OpKind, pg_object_name};
use crate::plan::{Plan, plan};
use crate::proof::{self, Fill};
use crate::schema::{QualifiedName, Schema};
use crate::scratch::{ChainMigration, Scratch};

/// Asks a person one decision, off the async threads: the option chosen,
/// or `None` to leave it open.
pub type Prompt = Arc<dyn Fn(Decision) -> Option<String> + Send + Sync>;

/// Adds ops to the plan, from the schema the chain builds: for tests only,
/// as an op of a later step would.
#[doc(hidden)]
pub type ExtraOps = Arc<dyn Fn(&Schema) -> Vec<Op> + Send + Sync>;

/// What `makemigrations` is asked to do.
#[derive(Clone, Default)]
pub struct Options {
    /// `-n name`: the migration's folder name after its number.
    pub name: Option<String>,
    /// `--decide ID=OPT` and `--decisions F`.
    pub answers: Answers,
    /// `--plan`: show what would be written, and write nothing.
    pub plan_only: bool,
    /// `--empty`: an empty migration, for hand-written steps.
    pub empty: bool,
    /// `--fast`: the simple forms where a safe form for live tables
    /// exists. Every op so far has only its simple form, so it changes
    /// nothing yet; step 39's safe forms read it.
    pub fast: bool,
    /// Asks each open decision, when a person is at a terminal.
    pub prompt: Option<Prompt>,
    #[doc(hidden)]
    pub extra_ops: Option<ExtraOps>,
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field("name", &self.name)
            .field("answers", &self.answers)
            .field("plan_only", &self.plan_only)
            .field("empty", &self.empty)
            .field("fast", &self.fast)
            .finish_non_exhaustive()
    }
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// The models match the chain: nothing to write.
    NoChanges,
    /// `--plan`: proven, and nothing written.
    Planned,
    /// Written, in this folder.
    Written(PathBuf),
    /// Some decision is open: nothing written.
    Open,
    /// A guard or a proof part refused: nothing written.
    Refused,
}

/// What a run found and did.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// How it ended.
    pub status: Status,
    /// Every decision, with its answer, or `None` while it's open.
    pub decisions: Vec<(Decision, Option<String>)>,
    /// Why it refused, each naming what and how to go on.
    pub refusals: Vec<String>,
    /// Answers given for IDs no decision of this run has.
    pub unknown: Vec<String>,
    /// The temporary databases [`Scratch::sweep`] dropped at start.
    pub swept: Vec<String>,
    /// The `up.sql` it writes, or would.
    pub up: String,
    /// The `down.sql`.
    pub down: String,
    /// The `meta.json`, when it got that far.
    pub meta: Option<Meta>,
    /// The folder's name.
    pub folder: String,
}

impl Outcome {
    fn new(status: Status) -> Outcome {
        Outcome {
            status,
            decisions: Vec::new(),
            refusals: Vec::new(),
            unknown: Vec::new(),
            swept: Vec::new(),
            up: String::new(),
            down: String::new(),
            meta: None,
            folder: String::new(),
        }
    }

    /// The exit code (R-0588): `2` for a refusal, open decisions or not,
    /// `3` for open decisions, else `0`.
    pub fn exit_code(&self) -> u8 {
        match self.status {
            Status::Refused => 2,
            Status::Open => 3,
            _ => 0,
        }
    }

    /// The open decisions.
    pub fn open(&self) -> impl Iterator<Item = &Decision> {
        self.decisions
            .iter()
            .filter(|(_, a)| a.is_none())
            .map(|(d, _)| d)
    }
}

/// Functions `min_postgres` must be at least the given major to run:
/// a model that calls one in a default, a generated column, an index or a
/// constraint, with `min_postgres` below it, is refused (R-0602).
pub const FEATURES: &[(&str, u32)] = &[("uuidv7", 18), ("uuidv4", 18)];

/// The function names `sql` calls, lower-cased: each identifier followed
/// by `(`, outside strings, quoted names and comments.
pub fn calls(sql: &str) -> Vec<String> {
    let b = sql.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\'' | b'"' => {
                let q = b[i];
                i += 1;
                while i < b.len() {
                    if b[i] == q {
                        if b.get(i + 1) == Some(&q) {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                i += 1;
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let mut depth = 0;
                while i < b.len() {
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                        depth += 1;
                        i += 2;
                    } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$')
                {
                    i += 1;
                }
                let word = sql[start..i].to_ascii_lowercase();
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if b.get(j) == Some(&b'(') {
                    out.push(word);
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// R-0602's refusals for `manifest` under `min_postgres`, each naming the
/// model, the field or object, the function and the version it needs.
pub fn feature_refusals(manifest: &Manifest, min_postgres: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |model: &str, what: String, sql: &str| {
        for call in calls(sql) {
            if let Some((_, need)) = FEATURES.iter().find(|(f, _)| *f == call)
                && min_postgres < *need
            {
                out.push(format!(
                    "{model}.{what} calls {call}(), which needs Postgres {need}, and \
                     [migrations] min_postgres is {min_postgres}: raise min_postgres, or don't \
                     use it"
                ));
            }
        }
    };
    for m in &manifest.models {
        for c in &m.columns {
            if let Some(d) = &c.default {
                check(&m.rust_name, c.field.clone(), d);
            }
            if let Some(g) = &c.generated {
                check(&m.rust_name, c.field.clone(), g);
            }
        }
        for i in &m.indexes {
            check(&m.rust_name, format!("index {}", i.name), &i.key);
            if let Some(p) = &i.predicate {
                check(&m.rust_name, format!("index {}", i.name), p);
            }
        }
        for c in &m.constraints {
            check(
                &m.rust_name,
                format!("constraint {}", c.name),
                &c.definition,
            );
        }
    }
    out
}

/// Each model's `extensions` entry, and the manifest's own, that the
/// scratch server doesn't have (R-0549), as refusals.
async fn extension_refusals(
    client: &tokio_postgres::Client,
    manifest: &Manifest,
) -> Result<Vec<String>> {
    let mut wanted: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in &manifest.models {
        for e in &m.extensions {
            wanted.entry(e).or_default().push(&m.rust_name);
        }
    }
    for e in &manifest.extensions {
        wanted.entry(e).or_default();
    }
    let names: Vec<&str> = wanted.keys().copied().collect();
    let rows = client
        .query(
            "SELECT name::text FROM pg_catalog.pg_available_extensions WHERE name = ANY($1)",
            &[&names],
        )
        .await?;
    let have: BTreeSet<String> = rows.iter().map(|r| r.get(0)).collect();
    Ok(wanted
        .into_iter()
        .filter(|(e, _)| !have.contains(*e))
        .map(|(e, models)| {
            let by = if models.is_empty() {
                "the models".to_owned()
            } else {
                models.join(", ")
            };
            format!(
                "{by} need the extension {e}, which the scratch server doesn't have: \
                 makemigrations proves nothing on a scratch that differs from production, so \
                 install {e} there (its package for that Postgres) and run it again"
            )
        })
        .collect())
}

/// How alike two names are, from 0 to 100: 100 less the share of the
/// longer one an edit distance changes.
pub fn similarity(a: &str, b: &str) -> u32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    let longest = a.len().max(b.len()).max(1);
    (100 - row[b.len()] * 100 / longest) as u32
}

fn ev(k: &str, v: impl Into<String>) -> (String, String) {
    (k.to_owned(), v.into())
}

/// The names on a table that depend on `column`, from the schema before.
fn dependents(schema: &Schema, table: &QualifiedName, column: Option<&str>) -> String {
    let Some(t) = schema.tables.get(table) else {
        return "none".to_owned();
    };
    let reads = |text: &str| column.is_none_or(|c| crate::diff::mentions(text, c));
    let mut names: Vec<String> = Vec::new();
    for (n, c) in &t.constraints {
        if reads(&c.definition) {
            names.push(format!("constraint {n}"));
        }
    }
    for (n, i) in &t.indexes {
        if reads(&i.definition) {
            names.push(format!("index {n}"));
        }
    }
    if let Some(k) = &t.primary_key
        && column.is_none_or(|c| k.columns.iter().any(|k| k == c))
    {
        names.push(format!("primary key {}", k.name));
    }
    for (o, tbl) in &schema.tables {
        for (n, c) in &tbl.constraints {
            if o != table && crate::ops::references(c).as_ref() == Some(table) {
                names.push(format!("foreign key {n} on {o}"));
            }
        }
    }
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}

const NO_ROWS: &str = "not known on scratch, which holds no rows; migrate's preflight reads the \
                       live table";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Rename {
    Table {
        from: QualifiedName,
        to: String,
    },
    Column {
        table: QualifiedName,
        from: String,
        to: String,
    },
}

fn qualified(m: &morm_core::manifest::Model) -> QualifiedName {
    QualifiedName::new(m.schema.as_deref().unwrap_or("public"), &m.table)
}

/// The rename candidates between `before` and `models` (R-0587), each with
/// whether a `was` hint answers it: a table the models drop and one they
/// make in the same schema, with the same columns, or that the model's
/// `was` names; a column a table drops and one it adds, of the same type,
/// or that the field's `was` names. A `was` whose old name is gone is
/// ignored.
fn candidates(before: &Schema, models: &Schema, manifest: &Manifest) -> Vec<(Rename, bool)> {
    let mut out = Vec::new();
    let model_of = |t: &QualifiedName| manifest.models.iter().find(|m| qualified(m) == *t);
    let dropped: Vec<&QualifiedName> = before
        .tables
        .keys()
        .filter(|t| !models.tables.contains_key(*t))
        .collect();
    let mut renamed_tables: BTreeMap<QualifiedName, QualifiedName> = BTreeMap::new();
    for (new, table) in &models.tables {
        if before.tables.contains_key(new) {
            continue;
        }
        let was = model_of(new).map(|m| m.was.clone()).unwrap_or_default();
        for old in &dropped {
            if old.schema != new.schema {
                continue;
            }
            let hinted = was.contains(&old.name);
            let same = before.tables[*old]
                .columns
                .iter()
                .map(|(n, c)| (n, &c.type_name))
                .eq(table.columns.iter().map(|(n, c)| (n, &c.type_name)));
            if hinted || same {
                if hinted {
                    renamed_tables.insert(new.clone(), (*old).clone());
                }
                out.push((
                    Rename::Table {
                        from: (*old).clone(),
                        to: new.name.clone(),
                    },
                    hinted,
                ));
            }
        }
    }
    for (name, table) in &models.tables {
        // A table a `was` renames is compared with its old self.
        let old_name = renamed_tables.get(name).unwrap_or(name);
        let Some(old) = before.tables.get(old_name) else {
            continue;
        };
        let model = model_of(name);
        let gone: Vec<(&String, &crate::schema::Column)> = old
            .columns
            .iter()
            .filter(|(c, _)| !table.columns.contains_key(*c))
            .collect();
        for (new, col) in &table.columns {
            if old.columns.contains_key(new) {
                continue;
            }
            let was = model
                .and_then(|m| m.columns.iter().find(|c| c.name == *new))
                .map(|c| c.was.clone())
                .unwrap_or_default();
            for (from, was_col) in &gone {
                let hinted = was.iter().any(|w| w == *from);
                if hinted || was_col.type_name == col.type_name {
                    out.push((
                        Rename::Column {
                            table: name.clone(),
                            from: (*from).clone(),
                            to: new.clone(),
                        },
                        hinted,
                    ));
                }
            }
        }
    }
    out
}

/// The SQL that renames, a table's before its columns'.
fn rename_ops(renames: &[Rename]) -> Vec<Op> {
    let mut tables: BTreeMap<QualifiedName, String> = BTreeMap::new();
    let mut out = Vec::new();
    for r in renames {
        if let Rename::Table { from, to } = r {
            tables.insert(from.clone(), to.clone());
            out.push(Op::new(OpKind::RenameTable {
                from: from.clone(),
                to: to.clone(),
                restores: false,
            }));
        }
    }
    for r in renames {
        if let Rename::Column { table, from, to } = r {
            out.push(Op::new(OpKind::RenameColumn {
                table: table.clone(),
                from: from.clone(),
                to: to.clone(),
                restores: false,
            }));
        }
    }
    out
}

/// A table a rename touches: renamed itself, or holding a renamed column,
/// or both.
struct Moved {
    /// Its name before the migration, in the same schema.
    old: String,
    /// Its name after.
    new: String,
    /// Each renamed column, by its name before, with its name after.
    columns: BTreeMap<String, String>,
    /// Its columns before the migration.
    before: Vec<String>,
}

impl Moved {
    /// A column's name before, from its name now.
    fn was<'a>(&'a self, now: &'a str) -> &'a str {
        self.columns
            .iter()
            .find(|(_, n)| n.as_str() == now)
            .map_or(now, |(o, _)| o.as_str())
    }

    /// A column's name after, from its name before.
    fn is<'a>(&'a self, old: &'a str) -> &'a str {
        self.columns.get(old).map_or(old, String::as_str)
    }
}

/// The tables `renames` touch, by their names after the migration.
fn moved(renames: &[Rename], before: &Schema) -> BTreeMap<QualifiedName, Moved> {
    let mut out: BTreeMap<QualifiedName, Moved> = BTreeMap::new();
    for r in renames {
        if let Rename::Table { from, to } = r {
            out.insert(
                QualifiedName::new(from.schema.clone(), to.clone()),
                Moved {
                    old: from.name.clone(),
                    new: to.clone(),
                    columns: BTreeMap::new(),
                    before: Vec::new(),
                },
            );
        }
    }
    for r in renames {
        if let Rename::Column { table, from, to } = r {
            out.entry(table.clone())
                .or_insert_with(|| Moved {
                    old: table.name.clone(),
                    new: table.name.clone(),
                    columns: BTreeMap::new(),
                    before: Vec::new(),
                })
                .columns
                .insert(from.clone(), to.clone());
        }
    }
    for (table, m) in &mut out {
        let old = QualifiedName::new(table.schema.clone(), m.old.clone());
        if let Some(t) = before.tables.get(&old) {
            m.before = t.columns.keys().cloned().collect();
        }
    }
    out
}

/// The key, constraint, index and sequence names of a table a rename
/// touches that follow morm's naming from its old name or a renamed
/// column's old name, each as an op renaming it to the same name from the
/// new ones, read on database A after the renames (R-0587, step 32's
/// questions 4 and 5). Morm's naming is `morm_core::names::object_name`'s
/// `__UNQ_`, `__IDX_`, `__FK_` and `__CHK_` names, and the names Postgres
/// gives that morm relies on: the key's `{table}_pkey`, an identity or
/// `serial` column's sequence `{table}_{column}_seq` and, on Postgres 18, a
/// `NOT NULL` column's `{table}_{column}_not_null`. A column's rename
/// carries the names of one column: its sequence, its `NOT NULL` and the
/// morm names whose part after the table is that column alone. A name a
/// user wrote by hand doesn't follow it and is left alone, and so is a
/// name whose new form is already taken.
async fn carried_names(
    client: &tokio_postgres::Client,
    table: &QualifiedName,
    moved: &Moved,
    models: &Schema,
) -> Result<Vec<Op>> {
    use crate::ops::Renamed;
    // One row per name: what it is, the name, `contype` or the index's
    // method, its definition, and its columns in order.
    const SQL: &str = "WITH t AS (SELECT pg_catalog.to_regclass(pg_catalog.format('%I.%I', \
         $1::text, $2::text)) AS oid) \
         SELECT 'c', c.conname::text, c.contype::text, \
         CASE WHEN c.contype = 'n' THEN '' ELSE pg_catalog.pg_get_constraintdef(c.oid) END, \
         COALESCE((SELECT pg_catalog.array_agg(a.attname::text ORDER BY k.i) \
         FROM pg_catalog.unnest(c.conkey) WITH ORDINALITY k(n, i) \
         JOIN pg_catalog.pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = k.n), '{}') \
         FROM pg_catalog.pg_constraint c, t WHERE c.conrelid = t.oid \
         UNION ALL \
         SELECT 'i', i.relname::text, m.amname::text, pg_catalog.pg_get_indexdef(x.indexrelid), \
         COALESCE((SELECT pg_catalog.array_agg(a.attname::text ORDER BY k.i) \
         FROM pg_catalog.unnest(x.indkey::pg_catalog.int2[]) WITH ORDINALITY k(n, i) \
         JOIN pg_catalog.pg_attribute a ON a.attrelid = x.indrelid AND a.attnum = k.n), '{}') \
         FROM pg_catalog.pg_index x JOIN pg_catalog.pg_class i ON i.oid = x.indexrelid \
         JOIN pg_catalog.pg_am m ON m.oid = i.relam, t WHERE x.indrelid = t.oid \
         AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint k WHERE k.conrelid = x.indrelid \
         AND k.conindid = x.indexrelid AND k.contype IN ('p', 'u', 'x')) \
         UNION ALL \
         SELECT 's', s.relname::text, '', '', ARRAY[a.attname::text] \
         FROM pg_catalog.pg_depend d \
         JOIN pg_catalog.pg_class s ON s.oid = d.objid AND s.relkind = 'S' \
         JOIN pg_catalog.pg_attribute a ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid, t \
         WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass \
         AND d.refclassid = 'pg_catalog.pg_class'::pg_catalog.regclass \
         AND d.refobjid = t.oid AND d.deptype IN ('a', 'i') \
         AND s.relnamespace = (SELECT relnamespace FROM pg_catalog.pg_class WHERE oid = t.oid) \
         ORDER BY 1, 2";
    // The names a new one mustn't take: the schema's relations and the
    // table's constraints.
    const TAKEN: &str = "SELECT c.relname::text FROM pg_catalog.pg_class c \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = $1::text \
         UNION SELECT k.conname::text FROM pg_catalog.pg_constraint k \
         WHERE k.conrelid = pg_catalog.to_regclass(pg_catalog.format('%I.%I', $1::text, $2::text))";
    let rows = client.query(SQL, &[&table.schema, &table.name]).await?;
    let mut taken: BTreeSet<String> = client
        .query(TAKEN, &[&table.schema, &table.name])
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    // The model's names for the table, with their definitions, for a name
    // whose middle can't be read from it.
    let mut targets: Vec<(String, String)> = Vec::new();
    if let Some(t) = models.tables.get(table) {
        if let Some(k) = &t.primary_key {
            targets.push((k.name.clone(), k.definition.clone()));
        }
        for (n, c) in &t.constraints {
            targets.push((n.clone(), c.definition.clone()));
        }
        for (n, i) in &t.indexes {
            targets.push((n.clone(), index_tail(&i.definition).to_owned()));
        }
    }
    let mut out = Vec::new();
    for row in rows {
        let what: &str = row.get(0);
        let name: String = row.get(1);
        let kind: String = row.get(2);
        let definition: String = row.get(3);
        let on: Vec<String> = row.get(4);
        let what = match what {
            "c" => Renamed::Constraint,
            "i" => Renamed::Index,
            _ => Renamed::Sequence,
        };
        let definition = if what == Renamed::Index {
            index_tail(&definition).to_owned()
        } else {
            definition
        };
        let on: Vec<&str> = on.iter().map(String::as_str).collect();
        let carried = match (what, kind.as_str()) {
            (Renamed::Constraint, "p") => (name == pg_object_name(&moved.old, None, "pkey"))
                .then(|| pg_object_name(&moved.new, None, "pkey")),
            (Renamed::Sequence, _) => pg_named(&name, moved, on.first().copied(), "seq"),
            (Renamed::Constraint, "n") => pg_named(&name, moved, on.first().copied(), "not_null"),
            (_, method) => {
                let method = (what == Renamed::Index).then_some(method);
                morm_named(&name, moved, &on, method, &definition, &targets)
            }
        };
        let Some(new) = carried else { continue };
        if new == name || taken.contains(&new) {
            continue;
        }
        taken.insert(new.clone());
        out.push(Op::new(OpKind::RenameObject {
            table: table.clone(),
            what,
            from: name,
            to: new,
            restores: false,
        }));
    }
    Ok(out)
}

/// An index's definition from its `ON`, which leaves its name out.
fn index_tail(definition: &str) -> &str {
    definition
        .find(" ON ")
        .map_or(definition, |i| &definition[i..])
}

/// A `{table}_{column}_{label}` name on the table's old name, as the same
/// name on its new one, with the column's new name where the column was
/// renamed. The column is the one the object is on now, by its name before,
/// or one of the table's columns before the migration.
fn pg_named(name: &str, moved: &Moved, now: Option<&str>, label: &str) -> Option<String> {
    now.map(|c| moved.was(c))
        .into_iter()
        .chain(moved.before.iter().map(String::as_str))
        .find(|c| pg_object_name(&moved.old, Some(c), label) == name)
        .map(|c| pg_object_name(&moved.new, Some(moved.is(c)), label))
}

/// A `__UNQ_`, `__IDX_`, `__FK_` or `__CHK_` name on the table's old name,
/// as the same name on its new one. Its part after the table is read from
/// the name itself, from one of the model's names for the table, or from
/// the object's columns `on` (and an index's `method`), each by the
/// columns' names before, and the name follows morm's naming when
/// `object_name` gives it from that part. A part that is one renamed
/// column, after an index's method is taken off, takes the column's new
/// name. A name cut to 63 bytes keeps no part to read, so where the table
/// was renamed or the object is on a renamed column, it carries to the one
/// model name cut the same way from the new table, on an object with the
/// same definition.
fn morm_named(
    name: &str,
    moved: &Moved,
    on: &[&str],
    method: Option<&str>,
    definition: &str,
    targets: &[(String, String)],
) -> Option<String> {
    use morm_core::names::{HASH_HEX, MAX_NAME_BYTES, NameKind, object_name};
    let (old, new) = (moved.old.as_str(), moved.new.as_str());
    // A part by the columns' names before, and the same part after.
    let with_method = |cols: String| match method {
        Some(m) => format!("{cols}_{m}"),
        None => cols,
    };
    let after = |part: &str| -> String {
        let column = match method {
            Some(m) => part.strip_suffix(&format!("_{m}")),
            None => Some(part),
        };
        match column {
            Some(c) if moved.columns.contains_key(c) => with_method(moved.is(c).to_owned()),
            _ => part.to_owned(),
        }
    };
    let before = |part: &str| -> String {
        let column = match method {
            Some(m) => part.strip_suffix(&format!("_{m}")),
            None => Some(part),
        };
        match column {
            Some(c) if moved.was(c) != c => with_method(moved.was(c).to_owned()),
            _ => part.to_owned(),
        }
    };
    for kind in [
        NameKind::Unique,
        NameKind::Index,
        NameKind::ForeignKey,
        NameKind::Check,
    ] {
        let middle = |n: &str, table: &str| -> Option<String> {
            n.strip_prefix(kind.prefix())
                .and_then(|r| r.strip_prefix(table))
                .and_then(|r| r.strip_prefix('_'))
                .and_then(|r| r.strip_suffix("__"))
                .map(str::to_owned)
        };
        let mut parts: Vec<String> = vec![with_method(
            on.iter()
                .map(|c| moved.was(c))
                .collect::<Vec<_>>()
                .join("_"),
        )];
        parts.extend(middle(name, old));
        parts.extend(
            targets
                .iter()
                .filter_map(|(n, _)| middle(n, new))
                .map(|p| before(&p)),
        );
        if let Some(p) = parts
            .iter()
            .find(|p| object_name(old, kind, &[p.as_str()]) == name)
        {
            return Some(object_name(new, kind, &[after(p).as_str()]));
        }
        // Cut: `{start}_{8 hex}__`, where the start is the name's first
        // bytes, which begin with the kind's prefix and the table.
        let cut = |n: &str, table: &str| -> bool {
            let full = format!("{}{table}_", kind.prefix());
            let tail = HASH_HEX + 3;
            n.len() == MAX_NAME_BYTES
                && n.is_char_boundary(n.len() - tail)
                && n[n.len() - tail..].starts_with('_')
                && n.ends_with("__")
                && n[n.len() - tail + 1..n.len() - 2]
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit())
                && {
                    let start = &n.as_bytes()[..n.len() - tail];
                    let k = start.len().min(full.len());
                    start[..k] == full.as_bytes()[..k]
                }
        };
        let touched = old != new || (on.len() == 1 && moved.was(on[0]) != on[0]);
        if touched && cut(name, old) {
            let mut found = targets
                .iter()
                .filter(|(n, d)| d == definition && cut(n, new));
            if let (Some((n, _)), None) = (found.next(), found.next()) {
                return Some(n.clone());
            }
        }
    }
    None
}

/// The object a lossy op is about, with what it loses.
fn lossy_object(op: &Op) -> Option<(Object, &'static str)> {
    match op.kind() {
        OpKind::DropTable { name, .. } => Some((Object::Table(name.clone()), "every row")),
        OpKind::DropColumn { table, name, .. } => Some((
            Object::Column {
                table: table.clone(),
                column: name.clone(),
            },
            "the column's values",
        )),
        OpKind::SetType { table, column, .. } => Some((
            Object::Column {
                table: table.clone(),
                column: column.clone(),
            },
            "values the new type can't hold as they are",
        )),
        OpKind::SetExpression { table, name, .. } => Some((
            Object::Column {
                table: table.clone(),
                column: name.clone(),
            },
            "the column's values, replaced by computed ones",
        )),
        _ => None,
    }
}

/// The columns a table gets with no backfill: an added `NOT NULL` column
/// with no default, identity or expression, or a column made `NOT NULL`.
fn backfill_object(op: &Op, before: &Schema) -> Option<(QualifiedName, Object)> {
    match op.kind() {
        OpKind::AddColumn {
            table,
            name,
            column,
        } if before.tables.contains_key(table)
            && column.not_null
            && column.default.is_none()
            && column.identity.is_none()
            && column.generated.is_none() =>
        {
            Some((
                table.clone(),
                Object::NewColumn {
                    table: table.clone(),
                    column: name.clone(),
                },
            ))
        }
        OpKind::SetNotNull {
            table,
            column,
            to: true,
            ..
        } => Some((
            table.clone(),
            Object::Column {
                table: table.clone(),
                column: column.clone(),
            },
        )),
        _ => None,
    }
}

/// Asks `decision` through `prompt` when one is set and it's open, until
/// it gets an option the decision offers or none.
async fn ask(prompt: &Option<Prompt>, decision: &Decision) -> Option<String> {
    let prompt = prompt.clone()?;
    let d = decision.clone();
    let answer = tokio::task::spawn_blocking(move || prompt(d))
        .await
        .ok()??;
    decision.options.contains(&answer).then_some(answer)
}

/// The answer `answers` holds for `decision`, refusing an option it
/// doesn't offer.
fn answer_of(answers: &Answers, decision: &Decision) -> Result<Option<String>> {
    match answers.get(&decision.id) {
        None => Ok(None),
        Some(a) if decision.options.iter().any(|o| o == a) => Ok(Some(a.to_owned())),
        Some(a) => Err(Error::Decision {
            message: format!(
                "the decision {} has no option {a}: its options are {}",
                decision.quoted_id(),
                decision.options.join(", ")
            )
            .into(),
        }),
    }
}

/// The decisions a run has, with their answers.
#[derive(Default)]
struct Book {
    all: Vec<(Decision, Option<String>)>,
}

impl Book {
    async fn add(&mut self, mut d: Decision, options: &mut Options) -> Result<Option<String>> {
        if let Some((_, a)) = self
            .all
            .iter()
            .find(|(x, _)| x.id == d.id && x.direction == d.direction)
        {
            return Ok(a.clone());
        }
        let mut answer = answer_of(&options.answers, &d)?;
        if answer.is_none() {
            answer = ask(&options.prompt, &d).await;
            if let Some(a) = &answer {
                options.answers.insert(&d.id, a);
            }
        }
        d.options.dedup();
        self.all.push((d, answer.clone()));
        Ok(answer)
    }

    fn refused(&self) -> Vec<String> {
        self.all
            .iter()
            .filter_map(|(d, a)| {
                let a = a.as_ref()?;
                d.refusing.contains(a).then(|| {
                    format!(
                        "the decision {} is answered {a}, which refuses: {}",
                        d.quoted_id(),
                        d.question
                    )
                })
            })
            .collect()
    }
}

fn data_effect(plan: &Plan) -> DataEffect {
    plan.ops()
        .map(Op::data_effect)
        .max()
        .unwrap_or(DataEffect::None)
}

/// What each op of `plan` stores in `op_data` (R-0989): by step and op,
/// its preflight checks as [`Preflight::to_op_data`](crate::ops::Preflight::to_op_data)
/// writes them, the setting it leaves its value in, the one it reads, and
/// those it ends.
fn op_data(plan: &Plan) -> Result<Value> {
    let mut out = Vec::new();
    for (s, step) in plan.steps.iter().enumerate() {
        for (o, op) in step.ops.iter().enumerate() {
            let checks = op.preflight();
            let stored = op.stored_value();
            let given = op.given_value();
            let ended = op.ended_values();
            if checks.is_empty() && stored.is_none() && given.is_none() && ended.is_empty() {
                continue;
            }
            let mut fields = vec![
                ("step".to_owned(), Value::Number((s + 1).to_string())),
                ("op".to_owned(), Value::Number((o + 1).to_string())),
                ("name".to_owned(), Value::String(op.name().to_owned())),
            ];
            let mut parsed = Vec::with_capacity(checks.len());
            for c in &checks {
                parsed.push(morm_core::json::parse(&c.to_op_data()).map_err(|e| {
                    Error::OpData {
                        message: e.to_string().into(),
                    }
                })?);
            }
            fields.push(("preflight".to_owned(), Value::Array(parsed)));
            let setting = |v: Option<crate::ops::StoredValue>| {
                v.map_or(Value::Null, |v| Value::String(v.setting().to_owned()))
            };
            fields.push(("stored_value".to_owned(), setting(stored)));
            fields.push(("given_value".to_owned(), setting(given)));
            fields.push((
                "ended_values".to_owned(),
                Value::Array(
                    ended
                        .iter()
                        .map(|v| Value::String(v.setting().to_owned()))
                        .collect(),
                ),
            ));
            out.push(Value::Object(fields));
        }
    }
    Ok(Value::Array(out))
}

/// What the models declare and the diff manages of `schema`: its schemas,
/// extensions and tables. The up is compared with the models on these
/// alone, since an object the chain made by hand that no model declares,
/// such as a view or a function, is left as it is by the up; the down is
/// compared with the whole schema before it.
fn managed(schema: &Schema) -> Schema {
    Schema {
        schemas: schema.schemas.clone(),
        extensions: schema.extensions.clone(),
        tables: schema.tables.clone(),
        ..Schema::default()
    }
}

/// Why `got` isn't `want`: the ops that would still move one to the
/// other.
fn differs(got: &Schema, want: &Schema) -> String {
    let ops = crate::diff(got, want);
    if ops.is_empty() {
        return "objects the diff doesn't compare differ".to_owned();
    }
    let mut names: Vec<String> = ops
        .iter()
        .map(|o| {
            o.table()
                .map_or(o.name().to_owned(), |t| format!("{} on {t}", o.name()))
        })
        .collect();
    names.sort();
    names.dedup();
    names.join(", ")
}

/// Runs `makemigrations` for `manifest`'s models against the chain in
/// `dir`, on `scratch`, after [`Scratch::sweep`]. The caller awaits
/// [`Scratch::finish`] after it on every path, as [`guarded`] does.
pub async fn makemigrations(
    scratch: &Scratch,
    config: &Config,
    manifest: &Manifest,
    dir: &Path,
    mut options: Options,
) -> Result<Outcome> {
    let swept = scratch.sweep().await?;
    let chain = files::read_chain(dir)?;
    let replay: Vec<ChainMigration> = chain
        .iter()
        .map(Migration::chain_migration)
        .collect::<Result<_>>()?;
    let parent = chain.last().map(|m| m.meta.id.clone());
    let mut outcome = run(
        scratch,
        config,
        manifest,
        dir,
        &chain,
        &replay,
        parent,
        &mut options,
    )
    .await?;
    outcome.swept = swept;
    Ok(outcome)
}

#[allow(clippy::too_many_arguments, reason = "one run's inputs, passed once")]
async fn run(
    scratch: &Scratch,
    config: &Config,
    manifest: &Manifest,
    dir: &Path,
    chain: &[Migration],
    replay: &[ChainMigration],
    parent: Option<String>,
    options: &mut Options,
) -> Result<Outcome> {
    let mut a = scratch.create().await?;
    let first = async {
        a.replay(replay).await?;
        let before = a.read().await?;
        let version: String = a
            .session()
            .client()
            .query_one("SHOW server_version_num", &[])
            .await?
            .get(0);
        let major = version.parse::<u32>().unwrap_or(0) / 10000;
        let mut refusals = Vec::new();
        if !options.empty {
            refusals = feature_refusals(manifest, config.migrations.min_postgres);
            refusals.extend(extension_refusals(a.session().client(), manifest).await?);
        }
        Ok::<_, Error>((before, major, refusals))
    }
    .await;
    let (before, major, refusals) = match first {
        Ok(x) => x,
        Err(e) => {
            let _ = a.drop().await;
            return Err(e);
        }
    };
    let folder = files::folder_name(
        chain.len() + 1,
        options.name.as_deref().unwrap_or("migration"),
    );
    if !refusals.is_empty() {
        a.drop().await?;
        let mut out = Outcome::new(Status::Refused);
        out.refusals = refusals;
        out.folder = folder;
        return Ok(out);
    }
    let before_fp = before.fingerprint();
    if options.empty {
        a.drop().await?;
        let id = hash16(&format!(
            "{}\n{before_fp}\nempty\n{folder}",
            parent.as_deref().unwrap_or("")
        ));
        let empty = Plan { steps: Vec::new() };
        let up = files::render(&empty);
        let mut meta = Meta {
            format: files::FORMAT,
            id,
            parent,
            phase: None,
            pg_major: major,
            schema_before: before_fp.clone(),
            schema_after: before_fp,
            checksum: String::new(),
            decisions: Vec::new(),
            data_effect: DataEffect::None.as_str().to_owned(),
            down_data_effect: DataEffect::None.as_str().to_owned(),
            op_data: Value::Object(vec![
                ("up".to_owned(), Value::Array(Vec::new())),
                ("down".to_owned(), Value::Array(Vec::new())),
            ]),
        };
        meta.checksum = files::checksum(&up, &up, &meta);
        let mut out = Outcome::new(Status::Planned);
        out.up = up.clone();
        out.down = up;
        out.folder = folder.clone();
        if !options.plan_only {
            out.status = Status::Written(files::write(dir, &folder, &out.up, &out.down, &meta)?);
        }
        out.meta = Some(meta);
        return Ok(out);
    }
    let models = match scratch.models_schema(manifest).await {
        Ok(m) => m,
        Err(e) => {
            let _ = a.drop().await;
            return Err(e);
        }
    };
    let id = hash16(&format!(
        "{}\n{before_fp}\n{}",
        parent.as_deref().unwrap_or(""),
        models.fingerprint()
    ));
    let mut book = Book::default();
    let decided = async {
        let planned = decide(&mut a, &before, &models, manifest, &id, options, &mut book).await?;
        Ok::<_, Error>(planned)
    }
    .await;
    let dropped = a.drop().await;
    let (up_plan, backfill) = decided?;
    dropped?;
    let mut out = Outcome::new(Status::Planned);
    out.folder = folder.clone();
    if up_plan.steps.is_empty() {
        out.status = Status::NoChanges;
        out.decisions = book.all;
        return Ok(out);
    }
    let down_plan = up_plan.inverse();
    out.up = files::render(&up_plan);
    out.down = files::render(&down_plan);

    // The proof, in a fresh database A.
    let mut db = scratch.create().await?;
    let proven = prove(
        &mut db, replay, &before, &models, manifest, &up_plan, &down_plan, &backfill, &id, options,
        &mut book,
    )
    .await;
    let dropped = db.drop().await;
    let (mut refusals, after_fp) = proven?;
    dropped?;

    // R-0594: lint passes, or each finding is accepted.
    refusals.extend(lint_refusals(config, manifest, &models, &up_plan, &book));
    refusals.extend(book.refused());
    out.refusals = refusals;
    let known: BTreeSet<&str> = book.all.iter().map(|(d, _)| d.id.as_str()).collect();
    out.unknown = options
        .answers
        .ids()
        .filter(|i| !known.contains(i))
        .map(str::to_owned)
        .collect();
    let open = book.all.iter().any(|(_, a)| a.is_none());
    let mut decisions: Vec<Recorded> = book
        .all
        .iter()
        .filter_map(|(d, a)| {
            Some(Recorded {
                id: d.id.clone(),
                kind: d.kind.clone(),
                direction: d.direction.as_str().to_owned(),
                answer: a.clone()?,
                lines: d.lines.clone(),
            })
        })
        .collect();
    decisions.sort();
    decisions.dedup();
    let mut meta = Meta {
        format: files::FORMAT,
        id,
        parent,
        phase: None,
        pg_major: major,
        schema_before: before_fp,
        schema_after: after_fp,
        checksum: String::new(),
        decisions,
        data_effect: data_effect(&up_plan).as_str().to_owned(),
        down_data_effect: data_effect(&down_plan).as_str().to_owned(),
        op_data: Value::Object(vec![
            ("up".to_owned(), op_data(&up_plan)?),
            ("down".to_owned(), op_data(&down_plan)?),
        ]),
    };
    meta.checksum = files::checksum(&out.up, &out.down, &meta);
    out.meta = Some(meta);
    out.decisions = book.all;
    out.status = if !out.refusals.is_empty() {
        Status::Refused
    } else if open {
        Status::Open
    } else if options.plan_only {
        Status::Planned
    } else {
        let meta = out.meta.as_ref().expect("set above");
        Status::Written(files::write(dir, &folder, &out.up, &out.down, meta)?)
    };
    Ok(out)
}

/// The decisions R-0587 makes of the diff from `before` to `models`, on
/// database A at the chain's state, and the plan their answers give, with
/// the tables whose rows a backfill decision keeps out of the proof.
#[allow(clippy::too_many_arguments, reason = "one run's inputs, passed once")]
async fn decide(
    a: &mut crate::scratch::ScratchDb,
    before: &Schema,
    models: &Schema,
    manifest: &Manifest,
    id: &str,
    options: &mut Options,
    book: &mut Book,
) -> Result<(Plan, Vec<QualifiedName>)> {
    let mut renames: Vec<Rename> = Vec::new();
    for (rename, hinted) in candidates(before, models, manifest) {
        let (object, target, evidence) = match &rename {
            Rename::Table { from, to } => (
                Object::Table(from.clone()),
                to.clone(),
                vec![
                    ev("rename", format!("table {from} to {}.{to}", from.schema)),
                    ev("type match", "the same columns, of the same types"),
                    ev(
                        "name similarity",
                        format!("{}%", similarity(&from.name, to)),
                    ),
                    ev("row presence", NO_ROWS),
                    ev("dependents", dependents(before, from, None)),
                    ev("size", NO_ROWS),
                ],
            ),
            Rename::Column { table, from, to } => {
                // On database A the column's table still has its old name,
                // where a `was` renames it too.
                let was = renames
                    .iter()
                    .find_map(|r| match r {
                        Rename::Table { from, to }
                            if from.schema == table.schema && *to == table.name =>
                        {
                            Some(from.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| table.clone());
                let old = &before.tables.get(&was).map(|t| &t.columns[from]);
                let new = &models.tables[table].columns[to];
                let types = old.map_or(String::new(), |o| o.type_name.clone());
                (
                    Object::Column {
                        table: was.clone(),
                        column: from.clone(),
                    },
                    to.clone(),
                    vec![
                        ev("rename", format!("column {table}.{from} to {to}")),
                        ev(
                            "type match",
                            if types == new.type_name {
                                format!("yes, {types}")
                            } else {
                                format!("no, {types} and {}", new.type_name)
                            },
                        ),
                        ev("name similarity", format!("{}%", similarity(from, to))),
                        ev("row presence", NO_ROWS),
                        ev("dependents", dependents(before, &was, Some(from))),
                        ev("size", NO_ROWS),
                    ],
                )
            }
        };
        let resolved = resolve(a.session().client(), &object).await?;
        // The ID's source is the old object's and the new name, so
        // another target is another decision.
        let resolved = Resolved {
            hash: hash16(&format!("{}\nrename to {target}", resolved.hash)),
            ..resolved
        };
        let mut d = Decision::new(id, "rename", resolved, Direction::Up);
        d.question = "is this a rename, rather than a drop and an add?".to_owned();
        d.evidence = evidence;
        d.options = vec!["rename".to_owned(), "drop".to_owned()];
        if hinted {
            // `was` answers it.
            book.all.push((d, Some("rename".to_owned())));
            renames.push(rename);
            continue;
        }
        if book.add(d, options).await?.as_deref() == Some("rename") {
            renames.push(rename);
        }
    }
    // Two renames of one name, or to one name, can't both be.
    let mut seen = BTreeSet::new();
    for r in &renames {
        let keys = match r {
            Rename::Table { from, to } => [format!("t<{from}"), format!("t>{}.{to}", from.schema)],
            Rename::Column { table, from, to } => {
                [format!("c<{table}.{from}"), format!("c>{table}.{to}")]
            }
        };
        for k in keys {
            if !seen.insert(k.clone()) {
                return Err(Error::Decision {
                    message: format!(
                        "two renames are answered for {}: answer one of them rename and the \
                         other drop",
                        &k[2..]
                    )
                    .into(),
                });
            }
        }
    }
    let mut ops = rename_ops(&renames);
    let renamed = if renames.is_empty() {
        before.clone()
    } else {
        for op in &ops {
            for sql in op.sql() {
                a.session().client().batch_execute(&sql).await?;
            }
        }
        // A renamed table's or column's names that follow morm's naming
        // from its old name follow it to the new one (step 32's questions 4
        // and 5).
        let mut carried = Vec::new();
        for (table, m) in &moved(&renames, before) {
            carried.extend(carried_names(a.session().client(), table, m, models).await?);
        }
        for op in &carried {
            for sql in op.sql() {
                a.session().client().batch_execute(&sql).await?;
            }
        }
        ops.extend(carried);
        a.read().await?
    };
    let diffed = crate::diff(&renamed, models);
    let mut backfill = Vec::new();
    for op in &diffed {
        if op.data_effect() == DataEffect::Lossy
            && let Some((object, loses)) = lossy_object(op)
        {
            let resolved = resolve(a.session().client(), &object).await?;
            let mut d = Decision::new(id, "lossy", resolved, Direction::Up);
            d.question = format!("{} loses {loses}: go ahead?", op.name());
            d.evidence = vec![
                ev("op", op.name()),
                ev("loses", loses),
                ev("row presence", NO_ROWS),
                ev(
                    "dependents",
                    op.table()
                        .map_or("none".to_owned(), |t| dependents(&renamed, t, None)),
                ),
                ev("size", NO_ROWS),
            ];
            d.options = vec!["accept".to_owned(), "refuse".to_owned()];
            d.refusing = vec!["refuse".to_owned()];
            book.add(d, options).await?;
        }
        if let Some((table, object)) = backfill_object(op, &renamed) {
            let resolved = resolve(a.session().client(), &object).await?;
            let mut d = Decision::new(id, "backfill", resolved, Direction::Up);
            d.question = format!(
                "{} makes a NOT NULL column on {table} with no default to fill its rows: is \
                 the table empty on every database it runs on?",
                op.name()
            );
            d.evidence = vec![
                ev("op", op.name()),
                ev("row presence", NO_ROWS),
                ev("size", NO_ROWS),
            ];
            d.options = vec!["empty-table".to_owned(), "refuse".to_owned()];
            d.refusing = vec!["refuse".to_owned()];
            book.add(d, options).await?;
            backfill.push(table);
        }
    }
    ops.extend(diffed.into_iter().map(|op| identity_rows(op, &renamed)));
    if let Some(extra) = &options.extra_ops {
        ops.extend(extra(before));
    }
    Ok((plan(ops), backfill))
}

/// An op that gives a column identity starts it past the column's highest
/// value, so the synthetic rows leave out the type's largest, which would
/// leave the identity no value to give (R-0593's rows an op says must not
/// appear).
fn identity_rows(op: Op, before: &Schema) -> Op {
    let (table, column) = match op.kind() {
        OpKind::AddIdentity { table, column, .. } => (table.clone(), column.clone()),
        OpKind::ReplaceDefaultWithIdentity(s) => (s.table.clone(), s.column.clone()),
        _ => return op,
    };
    let Some(c) = before
        .tables
        .get(&table)
        .and_then(|t| t.columns.get(&column))
    else {
        return op;
    };
    let max = match crate::proof::base_type(&c.type_name).as_str() {
        "smallint" => "32767",
        "integer" => "2147483647",
        "bigint" => "9223372036854775807",
        _ => return op,
    };
    op.with_rows(crate::proof::RowRule {
        table,
        column,
        must: Vec::new(),
        must_not: vec![max.to_owned()],
    })
}

/// R-0594's refusals: each `lint` finding not in `[lint] accept`, and not
/// a data-loss finding of an op with a lossy decision, which asks about
/// that loss explicitly: answered `accept`, it's accepted; answered
/// `refuse`, it refuses; open, the run stops with exit code `3`.
fn lint_refusals(
    config: &Config,
    manifest: &Manifest,
    models: &Schema,
    up: &Plan,
    book: &Book,
) -> Vec<String> {
    let mut findings = lint::models(&manifest.models);
    findings.extend(lint::schema(models));
    findings.extend(lint::statements(up.ops()));
    let (kept, _) = lint::accept(findings, &config.lint.accept);
    let accepted_loss: BTreeSet<String> = up
        .ops()
        .filter(|op| {
            lossy_object(op).is_some()
                && book.all.iter().any(|(d, a)| {
                    let _ = a;
                    d.kind == "lossy"
                        && d.evidence.first().is_some_and(|(_, v)| v == op.name())
                        && op.table().is_some_and(|t| d.id.contains(&t.name))
                })
        })
        .flat_map(|op| lint::statements([op]))
        .filter(|f: &Finding| f.rule.code() == "data-loss")
        .map(|f| f.key())
        .collect();
    kept.into_iter()
        .filter(|f| !accepted_loss.contains(&f.key()))
        .map(|f| {
            format!(
                "lint: {f}; accept it by adding \"{}\" to [lint] accept in morm.toml, or fix it",
                f.key()
            )
        })
        .collect()
}

/// The five-part proof on `db`, a fresh database: the refusals it found,
/// and the fingerprint after the up.
#[allow(clippy::too_many_arguments, reason = "one run's inputs, passed once")]
async fn prove(
    db: &mut crate::scratch::ScratchDb,
    replay: &[ChainMigration],
    before: &Schema,
    models: &Schema,
    manifest: &Manifest,
    up: &Plan,
    down: &Plan,
    backfill: &[QualifiedName],
    id: &str,
    options: &mut Options,
    book: &mut Book,
) -> Result<(Vec<String>, String)> {
    db.replay(replay).await?;
    let mut refusals = Vec::new();
    // The rows (R-0593).
    let mut labels = BTreeMap::new();
    for m in &manifest.models {
        for c in &m.columns {
            if !c.labels.is_empty() {
                labels.insert((qualified(m), c.name.clone()), c.labels.clone());
            }
        }
    }
    let mut changes = BTreeMap::new();
    let mut dropped: BTreeSet<(QualifiedName, Option<String>)> = BTreeSet::new();
    for op in up.ops() {
        match op.kind() {
            OpKind::SetType {
                table, column, to, ..
            } => {
                changes.insert((table.clone(), column.clone()), to.type_name.clone());
            }
            OpKind::DropTable { name, .. } => {
                dropped.insert((name.clone(), None));
            }
            OpKind::DropColumn { table, name, .. } => {
                dropped.insert((table.clone(), Some(name.clone())));
            }
            OpKind::SetExpression {
                table, name, from, ..
            } if from.generated.is_none() => {
                dropped.insert((table.clone(), Some(name.clone())));
            }
            _ => {}
        }
    }
    let rules: Vec<&proof::RowRule> = up.ops().flat_map(Op::rows).collect();
    let mut enums = Fill::enums_of(before);
    enums.extend(Fill::enums_of(models));
    let fill = Fill {
        enums,
        labels,
        rules,
        changes,
    };
    proof::fill(db.session().client(), before, &fill, backfill).await?;
    // The columns up and down keep. A renamed table or column is renamed
    // back by the down, and its rows are read under its old name.
    let keep: BTreeMap<QualifiedName, Vec<String>> = before
        .tables
        .iter()
        .filter(|(t, _)| !dropped.contains(&((*t).clone(), None)))
        .map(|(t, table)| {
            let cols = table
                .columns
                .keys()
                .filter(|c| !dropped.contains(&(t.clone(), Some((*c).clone()))))
                .cloned()
                .collect();
            (t.clone(), cols)
        })
        .collect();
    let sums = proof::checksums(db.session().client(), &keep).await?;

    // Each op's preflight checks, for the up (R-0989).
    for op in up.ops() {
        for check in op.preflight() {
            if let Err(e) = check.check(db.session().client()).await {
                refusals.push(e.to_string());
            }
        }
    }
    if !refusals.is_empty() {
        return Ok((refusals, String::new()));
    }
    // 1. Up reaches the models exactly.
    let mut stored = BTreeMap::new();
    for (i, step) in up.steps.iter().enumerate() {
        for op in &step.ops {
            for declared in op.decisions() {
                if declared.direction != Direction::Down {
                    declare(db, declared, Direction::Up, id, options, book).await?;
                }
            }
        }
        if let Err(e) = proof::run_step(db.session().client(), step, &mut stored).await {
            refusals.push(format!(
                "the up failed on scratch at step {}: {}",
                i + 1,
                crate::error::db_text(&e)
            ));
            return Ok((refusals, String::new()));
        }
    }
    let after = db.read().await?;
    if !managed(&after).matches(&managed(models)) {
        refusals.push(format!(
            "the up doesn't reach the models exactly: what it leaves still differs from them by \
             {}",
            differs(&after, models)
        ));
    }
    let after_fp = after.fingerprint();
    // 4. With data: each op's checks, then rows written after the up.
    for op in up.ops() {
        for check in op.checks() {
            let rows = db.session().client().query(check.sql.as_str(), &[]).await?;
            if rows.is_empty() {
                continue;
            }
            let found: Vec<String> = rows
                .iter()
                .map(|r| r.try_get::<_, String>(0).unwrap_or_default())
                .collect();
            match &check.opens {
                Some(declared) => {
                    declare(db, declared, Direction::Up, id, options, book).await?;
                }
                None => refusals.push(format!("{}: {}", check.subject, found.join(", "))),
            }
        }
    }
    if let Err(e) = proof::write_after(db.session().client(), &after, &fill).await {
        refusals.push(e);
    }
    for op in down.ops() {
        for check in op.preflight() {
            if let Err(e) = check.check(db.session().client()).await {
                refusals.push(format!("the down: {e}"));
            }
        }
    }
    if !refusals.is_empty() {
        return Ok((refusals, after_fp));
    }
    // 2. Down returns to the previous schema exactly.
    for (i, step) in down.steps.iter().enumerate() {
        for op in &step.ops {
            for declared in op.decisions() {
                if declared.direction != Direction::Up {
                    declare(db, declared, Direction::Down, id, options, book).await?;
                }
            }
        }
        if let Err(e) = proof::run_step(db.session().client(), step, &mut stored).await {
            refusals.push(format!(
                "the down failed on scratch at step {}: {}",
                i + 1,
                crate::error::db_text(&e)
            ));
            return Ok((refusals, after_fp));
        }
    }
    let back = db.read().await?;
    if back != *before {
        refusals.push(format!(
            "the down doesn't return to the previous schema exactly: it still differs by {}",
            differs(&back, before)
        ));
    }
    let sums_back = proof::checksums(db.session().client(), &keep).await?;
    for (table, sum) in &sums {
        if sums_back.get(table) != Some(sum) {
            refusals.push(format!(
                "the rows of {table} aren't the same after up and down: the columns {} lost or \
                 changed values",
                keep[table].join(", ")
            ));
        }
    }
    // 3. Up again gives the same fingerprint.
    for (i, step) in up.steps.iter().enumerate() {
        if let Err(e) = proof::run_step(db.session().client(), step, &mut stored).await {
            refusals.push(format!(
                "the up failed on scratch the second time, at step {}: {}",
                i + 1,
                crate::error::db_text(&e)
            ));
            return Ok((refusals, after_fp));
        }
    }
    let again = db.read().await?.fingerprint();
    if again != after_fp {
        refusals
            .push("the up run a second time, after the down, gives another fingerprint".to_owned());
    }
    Ok((refusals, after_fp))
}

/// Reads a declared decision's object on `db` now, builds its ID and adds
/// it to `book` for `direction`.
async fn declare(
    db: &crate::scratch::ScratchDb,
    declared: &Declared,
    direction: Direction,
    id: &str,
    options: &mut Options,
    book: &mut Book,
) -> Result<()> {
    let resolved = resolve(db.session().client(), &declared.object).await?;
    let d = Decision::declared(id, declared, resolved, direction);
    book.add(d, options).await?;
    Ok(())
}

/// What [`rebase_chain`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rebased {
    /// The chain doesn't fork: nothing to do.
    NotDiverged,
    /// The later branch now follows the other: each moved migration's
    /// folder before and after.
    Moved(Vec<(PathBuf, PathBuf)>),
    /// The later branch can't follow the other, and nothing changed: why.
    Refused(String),
}

/// One branch of a fork: its migrations, in order, from the one that
/// names the fork's parent.
fn branch(found: &[Migration], first: &Path) -> Result<Vec<usize>> {
    let mut out = vec![
        found
            .iter()
            .position(|m| m.dir == first)
            .expect("a branch's first migration is found"),
    ];
    loop {
        let at = &found[*out.last().expect("one")].meta.id;
        let next: Vec<usize> = (0..found.len())
            .filter(|i| found[*i].meta.parent.as_deref() == Some(at))
            .collect();
        match next.as_slice() {
            [] => return Ok(out),
            [n] => out.push(*n),
            _ => {
                return Err(Error::Chain {
                    message: format!(
                        "the migration chain forks again after {}: rebase-chain puts one \
                         branch after another, so merge the branches one at a time",
                        found[*out.last().expect("one")].dir.display()
                    )
                    .into(),
                });
            }
        }
    }
}

/// `rebase-chain` (R-0596, R-0949): when two branches each added
/// migrations on the same parent and were merged, the chain is `diverged`.
/// This puts the branch whose first folder sorts last after the other:
/// its first migration's `parent` becomes the other branch's last id, its
/// folders are numbered after it, and on `scratch` the new chain is
/// replayed, each moved migration's up and then, in reverse, its down, so
/// `schema_before` and `schema_after` are the fingerprints its up now
/// moves between, and its checksum is written again. Its `id` and its
/// decisions stay. When a moved migration's up or down fails after the
/// other branch, nothing is changed, and it's refused: then delete that
/// branch's migrations and run `makemigrations` again.
pub async fn rebase_chain(scratch: &Scratch, dir: &Path) -> Result<Rebased> {
    let found = files::read_all(dir)?;
    let Some(fork) = files::fork(&found)? else {
        // Read it whole, so a broken chain is still named.
        files::read_chain(dir)?;
        return Ok(Rebased::NotDiverged);
    };
    if fork.branches.len() > 2 {
        return Err(Error::Chain {
            message: format!(
                "{} branches follow the same migration; rebase-chain puts one branch after \
                 another, so merge them one at a time",
                fork.branches.len()
            )
            .into(),
        });
    }
    let keep = branch(&found, &fork.branches[0])?;
    let moved = branch(&found, &fork.branches[1])?;
    // The chain up to the fork, then both branches.
    let mut base = Vec::new();
    let mut at = fork.parent.clone();
    while let Some(id) = at {
        let i = found
            .iter()
            .position(|m| m.meta.id == id)
            .expect("checked by fork");
        base.push(i);
        at = found[i].meta.parent.clone();
    }
    base.reverse();
    let mut order: Vec<Migration> = base
        .iter()
        .chain(&keep)
        .chain(&moved)
        .map(|i| found[*i].clone())
        .collect();
    let first_moved = base.len() + keep.len();
    order[first_moved].meta.parent = Some(order[first_moved - 1].meta.id.clone());
    // Replay it: the fingerprints each moved migration moves between.
    let mut db = scratch.create().await?;
    let replayed = async {
        let mut prints = Vec::new();
        let mut before = String::new();
        for (i, m) in order.iter().enumerate() {
            if i == first_moved {
                before = db.read().await?.fingerprint();
            }
            if let Err(e) = db.replay(&[m.chain_migration()?]).await {
                return Ok(Err(format!(
                    "{} can't follow {}: {e}",
                    m.dir.display(),
                    order[first_moved - 1].dir.display()
                )));
            }
            if i >= first_moved {
                let after = db.read().await?.fingerprint();
                prints.push((std::mem::replace(&mut before, after.clone()), after));
            }
        }
        // Each moved down, last first, returns to its schema_before.
        for (m, (before, _)) in order[first_moved..].iter().zip(&prints).rev() {
            let down = ChainMigration {
                id: m.meta.id.clone(),
                steps: files::split(&m.down).map_err(|e| Error::Chain {
                    message: format!("{}: {e}", m.dir.join("down.sql").display()).into(),
                })?,
            };
            if let Err(e) = db.replay(&[down]).await {
                return Ok(Err(format!(
                    "{}'s down fails after the rebase: {e}",
                    m.dir.display()
                )));
            }
            if db.read().await?.fingerprint() != *before {
                return Ok(Err(format!(
                    "{}'s down doesn't return to the schema before it after the rebase",
                    m.dir.display()
                )));
            }
        }
        Ok::<_, Error>(Ok(prints))
    }
    .await;
    let dropped = db.drop().await;
    let prints = match replayed? {
        Ok(p) => p,
        Err(why) => {
            dropped?;
            return Ok(Rebased::Refused(format!(
                "{why}; nothing was changed: delete that branch's migrations and run \
                 makemigrations again"
            )));
        }
    };
    dropped?;
    let mut out = Vec::new();
    for (n, (m, (before, after))) in order[first_moved..].iter_mut().zip(prints).enumerate() {
        m.meta.schema_before = before;
        m.meta.schema_after = after;
        m.meta.checksum = files::checksum(&m.up, &m.down, &m.meta);
        let name = m
            .dir
            .file_name()
            .and_then(|f| f.to_str())
            .and_then(|f| f.split_once('_'))
            .map_or("migration", |(_, rest)| rest)
            .to_owned();
        let target = dir.join(files::folder_name(first_moved + n + 1, &name));
        if target != m.dir && target.exists() {
            return Err(Error::Chain {
                message: format!("{} already exists", target.display()).into(),
            });
        }
        let io = |e: std::io::Error| Error::Chain {
            message: format!("{}: {e}", m.dir.display()).into(),
        };
        let staged = m.dir.join(".meta.json.writing");
        std::fs::write(&staged, m.meta.to_json()).map_err(io)?;
        std::fs::rename(&staged, m.dir.join("meta.json")).map_err(io)?;
        if target != m.dir {
            std::fs::rename(&m.dir, &target).map_err(io)?;
        }
        out.push((m.dir.clone(), target));
    }
    Ok(Rebased::Moved(out))
}

/// How a [`guarded`] run stopped short.
#[derive(Debug)]
pub enum Stopped {
    /// It returned an error.
    Error(Error),
    /// It panicked.
    Panicked(String),
    /// It ran past its timeout.
    TimedOut,
    /// `stop` fired: Ctrl-C.
    Interrupted,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stopped::Error(e) => write!(f, "{e}"),
            Stopped::Panicked(m) => write!(f, "it panicked: {m}"),
            Stopped::TimedOut => f.write_str("it timed out"),
            Stopped::Interrupted => f.write_str("it was interrupted"),
        }
    }
}

/// Runs `work` in a spawned task and awaits its handle, which catches a
/// panic, then awaits [`Scratch::finish`] on every path (R-0595): a
/// result, an error, a panic, `timeout` passing, and `stop` firing (the
/// caller's Ctrl-C handler). On a timeout or a stop it first aborts the
/// task and awaits its handle, since a dropped handle doesn't stop it, so
/// the task's temporary databases are handed to the cleanup before
/// `finish` waits for them. A database `finish` couldn't drop is the
/// second result's error.
pub async fn guarded<T: Send + 'static>(
    scratch: &Scratch,
    work: impl Future<Output = Result<T>> + Send + 'static,
    stop: impl Future<Output = ()>,
    timeout: Option<Duration>,
) -> (std::result::Result<T, Stopped>, Result<()>) {
    let mut handle = tokio::spawn(work);
    let deadline = async {
        match timeout {
            Some(t) => tokio::time::sleep(t).await,
            None => std::future::pending().await,
        }
    };
    let joined = tokio::select! {
        joined = &mut handle => Some(joined),
        () = deadline => None,
        () = stop => {
            handle.abort();
            let _ = (&mut handle).await;
            let finished = scratch.finish().await;
            return (Err(Stopped::Interrupted), finished);
        }
    };
    let result = match joined {
        Some(Ok(Ok(t))) => Ok(t),
        Some(Ok(Err(e))) => Err(Stopped::Error(e)),
        Some(Err(e)) => Err(Stopped::Panicked(panic_text(e))),
        None => {
            handle.abort();
            let _ = (&mut handle).await;
            Err(Stopped::TimedOut)
        }
    };
    let finished = scratch.finish().await;
    (result, finished)
}

fn panic_text(e: tokio::task::JoinError) -> String {
    match e.try_into_panic() {
        Ok(p) => p
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic".to_owned()),
        Err(e) => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use morm_core::meta::{ColumnMeta, IndexMeta, ModelMeta};
    use morm_core::names::{NameKind, object_name};

    fn moves(old: &str, new: &str, columns: &[(&str, &str)], before: &[&str]) -> Moved {
        Moved {
            old: old.to_owned(),
            new: new.to_owned(),
            columns: columns
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect(),
            before: before.iter().map(|c| (*c).to_owned()).collect(),
        }
    }

    // Step 32's questions 4 and 5: the names a table's or a column's rename
    // carries, as Postgres 18.6 and 17.11 named them on a 60-byte table
    // (Postgres's own, cut at 63 bytes, never inside a character), and
    // morm's, cut with a hash; names written by hand aren't carried, and a
    // column's rename carries only the names of that one column.
    // covers: R-0587
    #[test]
    fn a_renamed_tables_names_follow_morms_naming() {
        let long = "a".repeat(60);
        assert_eq!(
            pg_object_name(&long, None, "pkey"),
            format!("{}_pkey", "a".repeat(58))
        );
        assert_eq!(
            pg_object_name(&long, Some("identity_column_with_a_long_name"), "seq"),
            format!("{}_identity_column_with_a_long_n_seq", "a".repeat(29))
        );
        assert_eq!(
            pg_object_name(&long, Some(&"ñ".repeat(19)), "not_null"),
            format!("{}_{}_not_null", "a".repeat(27), "ñ".repeat(13))
        );
        let table = moves("old", "new", &[], &["id"]);
        assert_eq!(
            pg_named("old_id_seq", &table, Some("id"), "seq").as_deref(),
            Some("new_id_seq")
        );
        // A column's rename: on its own, and with the table's.
        let column = moves("t", "t", &[("a", "b")], &["a"]);
        assert_eq!(
            pg_named("t_a_seq", &column, Some("b"), "seq").as_deref(),
            Some("t_b_seq")
        );
        assert_eq!(
            pg_named("t_a_not_null", &column, Some("b"), "not_null").as_deref(),
            Some("t_b_not_null")
        );
        let both = moves("old", "new", &[("a", "b")], &["a"]);
        assert_eq!(
            pg_named("old_a_seq", &both, Some("b"), "seq").as_deref(),
            Some("new_b_seq")
        );
        let cut = pg_object_name(&long, Some("id"), "seq");
        assert_eq!(
            pg_named(&cut, &moves(&long, "b", &[], &["id"]), Some("id"), "seq").as_deref(),
            Some("b_id_seq")
        );
        // Hand-written: no column `custom`.
        assert_eq!(pg_named("old_custom_seq", &table, Some("id"), "seq"), None);

        let none: &[(String, String)] = &[];
        assert_eq!(
            morm_named("__UNQ_old_p__", &table, &["p"], None, "UNIQUE (p)", none).as_deref(),
            Some("__UNQ_new_p__")
        );
        assert_eq!(
            morm_named(
                "__IDX_old_c_btree__",
                &table,
                &["c"],
                Some("btree"),
                "",
                none
            )
            .as_deref(),
            Some("__IDX_new_c_btree__")
        );
        assert_eq!(
            morm_named("old_h_by_hand", &table, &["h"], None, "CHECK (h > 0)", none),
            None
        );
        assert_eq!(
            morm_named("__FK_other_o__", &table, &["o"], None, "", none),
            None
        );
        // A column's rename, with the object on its new name in database A.
        for (name, method, want) in [
            ("__UNQ_t_a__", None, "__UNQ_t_b__"),
            ("__IDX_t_a_btree__", Some("btree"), "__IDX_t_b_btree__"),
            ("__FK_t_a__", None, "__FK_t_b__"),
            ("__CHK_t_a__", None, "__CHK_t_b__"),
        ] {
            assert_eq!(
                morm_named(name, &column, &["b"], method, "", none).as_deref(),
                Some(want)
            );
        }
        assert_eq!(
            morm_named("__UNQ_old_a__", &both, &["b"], None, "", none).as_deref(),
            Some("__UNQ_new_b__")
        );
        // Several columns: the column's rename leaves the name as it is.
        let two = moves("t", "t", &[("a", "b")], &["a", "c"]);
        assert_eq!(
            morm_named("__UNQ_t_a_c__", &two, &["b", "c"], None, "", none).as_deref(),
            Some("__UNQ_t_a_c__")
        );
        // A check's own `name`, on a long old table: cut there, so its part
        // is read from the model's name on the short new one.
        let (old, new) = ("o".repeat(60), "n".repeat(60));
        let part = "ends_after_starts";
        let from = object_name(&old, NameKind::Check, &[part]);
        assert_eq!(from.len(), 63);
        let short = object_name("t", NameKind::Check, &[part]);
        let def = "CHECK (b > a)".to_owned();
        assert_eq!(
            morm_named(
                &from,
                &moves(&old, "t", &[], &[]),
                &[],
                None,
                &def,
                &[(short.clone(), def.clone())]
            ),
            Some(short)
        );
        // Cut on both: the one model name cut the same way, with the same
        // definition.
        let to = object_name(&new, NameKind::Check, &[part]);
        let targets = [(to.clone(), def.clone())];
        let long_moved = moves(&old, &new, &[], &[]);
        assert_eq!(
            morm_named(&from, &long_moved, &[], None, &def, &targets),
            Some(to.clone())
        );
        let other = [(to, "CHECK (b > 0)".to_owned())];
        assert_eq!(
            morm_named(&from, &long_moved, &[], None, &def, &other),
            None
        );
    }

    // Step 30's name check, fixed in step 32: a model's key is named as
    // Postgres names it, `{table}_pkey` with a long table name cut, not
    // hashed, so on a 60-byte table an index of that name clashes with it.
    // covers: R-0547
    #[test]
    fn a_long_tables_key_name_is_cut_as_postgres_cuts_it() {
        let table: &'static str = Box::leak("k".repeat(60).into_boxed_str());
        let key: &'static str = Box::leak(format!("{}_pkey", "k".repeat(58)).into_boxed_str());
        let columns: &'static [ColumnMeta] = Box::leak(Box::new([ColumnMeta {
            name: "id",
            field: "id",
            sql_type: "bigint",
            nullable: false,
            default: None,
            identity: false,
            generated: None,
            was: &[],
            comment: None,
            labels: &[],
            secret: false,
            decimal: false,
        }]));
        let with_key: &'static ModelMeta = Box::leak(Box::new(ModelMeta {
            rust_name: "Long",
            schema: None,
            table,
            columns,
            primary_key: &["id"],
            indexes: &[],
            constraints: &[],
            was: &[],
            comment: None,
            extensions: &[],
            storage: None,
        }));
        let indexes: &'static [IndexMeta] = Box::leak(Box::new([IndexMeta {
            name: key,
            key: "\"id\"",
            unique: false,
            method: "btree",
            predicate: None,
            include: None,
            nulls_not_distinct: false,
        }]));
        let with_index: &'static ModelMeta = Box::leak(Box::new(ModelMeta {
            rust_name: "Other",
            table: "other",
            primary_key: &[],
            indexes,
            ..*with_key
        }));
        let manifest = Manifest::new("/m", &[with_key, with_index], &[]);
        let message = crate::diff::check_names(&manifest).unwrap_err().to_string();
        assert!(message.contains(key), "{message}");
        assert!(message.contains("primary key"), "{message}");
    }

    // covers: R-0602
    #[test]
    fn a_feature_min_postgres_cant_run_is_refused() {
        assert_eq!(
            calls("pg_catalog.uuidv7() || 'uuidv4()' -- x()\n /* y() */ f (1)"),
            ["uuidv7", "f"]
        );
        const COLS: &[ColumnMeta] = &[ColumnMeta {
            name: "id",
            field: "id",
            sql_type: "uuid",
            nullable: false,
            default: Some("uuidv7()"),
            identity: false,
            generated: None,
            was: &[],
            comment: None,
            labels: &[],
            secret: false,
            decimal: false,
        }];
        const IDX: &[IndexMeta] = &[];
        let meta = ModelMeta {
            rust_name: "Thing",
            schema: None,
            table: "thing",
            columns: COLS,
            primary_key: &["id"],
            indexes: IDX,
            constraints: &[],
            was: &[],
            comment: None,
            extensions: &[],
            storage: None,
        };
        let manifest = Manifest::new("/m", &[&meta], &[]);
        let found = feature_refusals(&manifest, 15);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("Thing.id calls uuidv7()"), "{found:?}");
        assert!(found[0].contains("needs Postgres 18"), "{found:?}");
        assert!(feature_refusals(&manifest, 18).is_empty());
    }

    // covers: R-0587
    #[test]
    fn names_are_compared_for_the_evidence() {
        assert_eq!(similarity("email", "email"), 100);
        assert_eq!(similarity("email", "e_mail"), 84);
        assert!(similarity("a", "zzzz") < 30);
    }

    // covers: R-0588
    #[test]
    fn a_refusal_beside_an_open_decision_exits_2() {
        let mut o = Outcome::new(Status::Refused);
        o.decisions.push((
            Decision::new(
                "m",
                "lossy",
                Resolved {
                    signature: "s".into(),
                    hash: "h".into(),
                    lines: Vec::new(),
                },
                Direction::Up,
            ),
            None,
        ));
        assert_eq!(o.exit_code(), 2);
        assert_eq!(Outcome::new(Status::Open).exit_code(), 3);
        assert_eq!(Outcome::new(Status::NoChanges).exit_code(), 0);
        assert_eq!(Outcome::new(Status::Written(PathBuf::new())).exit_code(), 0);
    }
}
