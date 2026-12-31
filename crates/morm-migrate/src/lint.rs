//! `lint` (R-0619): risky statements, from each [`Op`]'s own properties
//! (the locks it takes, whether it rewrites or scans a table, what it does
//! to data, and the findings it declares of its own, R-0988), and weak
//! schemas: foreign keys with no index, redundant indexes (R-0318), a
//! `SECURITY DEFINER` function with no `SET search_path` of its own
//! (R-0110), and in the models themselves, a column named like a secret
//! that isn't `secret` (R-0263) and a `Decimal` on an unbounded `numeric`
//! (R-0427).
//!
//! A lock or rewrite finding names the table it's on, so [`by_size`] can
//! keep only those on tables big enough to matter, from the sizes
//! [`Sizes::read`] reads on a real database (`--url`). Data lost is lost
//! whatever the table's size, and a schema finding is about the schema's
//! design, so neither is ever filtered by size.
//!
//! Each finding has a [`Finding::key`], its rule's code and its subject,
//! which stays the same from run to run, so a finding the project has
//! accepted is left out by [`accept`], which runs before [`by_size`].

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use morm_core::manifest::Model;
use tokio_postgres::GenericClient;

use crate::error::Result;
use crate::ops::{DataEffect, LockLevel, Op, OpKind};
use crate::schema::{ConstraintKind, QualifiedName, RoutineName, Schema, Table};

/// What a finding is about: one of `lint`'s own rules, or a rule an op
/// declared (R-0988).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Rule {
    /// An op rewrites a table: copies every row to new storage under its
    /// lock.
    TableRewrite,
    /// An op reads every row of a table under a lock that stops writes.
    TableScan,
    /// An op drops data, or changes it so that no down brings it back.
    DataLoss,
    /// A foreign key whose columns no index leads with (R-0318).
    ForeignKeyWithoutIndex,
    /// An index another one already serves (R-0318).
    RedundantIndex,
    /// A `SECURITY DEFINER` function with no `SET search_path` of its own
    /// (R-0110).
    SecurityDefinerSearchPath,
    /// A column named like a secret that isn't `#[col(secret)]` (R-0263).
    SecretName,
    /// A `Decimal` field on an unbounded `numeric` (R-0427).
    UnboundedDecimal,
    /// A finding an op declared of its own, by its code (R-0988).
    Op(&'static str),
}

impl Rule {
    /// The rule's code, as a finding's key and the report name it, such as
    /// `table-rewrite`.
    pub fn code(self) -> &'static str {
        match self {
            Rule::TableRewrite => "table-rewrite",
            Rule::TableScan => "table-scan",
            Rule::DataLoss => "data-loss",
            Rule::ForeignKeyWithoutIndex => "fk-without-index",
            Rule::RedundantIndex => "redundant-index",
            Rule::SecurityDefinerSearchPath => "security-definer-search-path",
            Rule::SecretName => "secret-name",
            Rule::UnboundedDecimal => "unbounded-decimal",
            Rule::Op(code) => code,
        }
    }
}

/// One finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Its rule.
    pub rule: Rule,
    /// What it names, the same on every run, such as `set_type
    /// public.orders.total` or `public.orders(customer_id)`.
    pub subject: String,
    /// What's wrong and what to do.
    pub message: Cow<'static, str>,
    /// The table whose size decides whether it matters, for a lock,
    /// rewrite or op-declared finding on a table; `None` for one
    /// [`by_size`] always keeps, such as data lost.
    pub sized_by: Option<QualifiedName>,
}

impl Finding {
    /// Its rule's code and its subject, `<code>:<subject>`: what a project
    /// names to accept it.
    pub fn key(&self) -> String {
        format!("{}:{}", self.rule.code(), self.subject)
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}: {}",
            self.rule.code(),
            self.subject,
            self.message
        )
    }
}

/// A finding an op declares of its own (R-0988), with [`Op::with_finding`]:
/// `lint` reports it on the op's table, filtered by size like any other
/// statement finding, so a later op kind adds a rule with no change here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpFinding {
    /// The rule's code, such as `enum-value-removed`.
    pub code: &'static str,
    /// What's wrong and what to do.
    pub message: Cow<'static, str>,
}

/// The column, constraint or index an op names on its table, if any, for
/// its findings' subjects, so two ops of one kind on one table have two
/// keys.
fn object(op: &Op) -> Option<&str> {
    match op.kind() {
        OpKind::AddColumn { name, .. }
        | OpKind::DropColumn { name, .. }
        | OpKind::DropExpression { name, .. }
        | OpKind::SetExpression { name, .. }
        | OpKind::AddConstraint { name, .. }
        | OpKind::DropConstraint { name, .. }
        | OpKind::ValidateConstraint { name, .. }
        | OpKind::InvalidateConstraint { name, .. }
        | OpKind::CreateIndex { name, .. }
        | OpKind::DropIndex { name, .. } => Some(name),
        OpKind::RenameObject { from, .. } | OpKind::RenameColumn { from, .. } => Some(from),
        OpKind::SetType { column, .. }
        | OpKind::SetNotNull { column, .. }
        | OpKind::ValidateNotNull { column, .. }
        | OpKind::InvalidateNotNull { column, .. }
        | OpKind::SetDefault { column, .. }
        | OpKind::AddIdentity { column, .. }
        | OpKind::DropIdentity { column, .. }
        | OpKind::SetIdentity { column, .. } => Some(column),
        OpKind::ReplaceDefaultWithIdentity(swap) | OpKind::ReplaceIdentityWithDefault(swap) => {
            Some(&swap.column)
        }
        _ => None,
    }
}

/// The subject of `op`'s finding on `table`: `<op> <table>`, with the
/// column, constraint or index it names on its own table as `<op>
/// <table>.<name>`, and on another table it locks, such as one a foreign
/// key links, `<op> <own table>.<name> on <table>`.
fn statement_subject(op: &Op, table: Option<&QualifiedName>) -> String {
    match (table, op.table(), object(op)) {
        (None, _, _) => op.name().to_owned(),
        (Some(t), Some(own), Some(name)) if t == own => format!("{} {t}.{name}", op.name()),
        (Some(t), Some(own), Some(name)) => format!("{} {own}.{name} on {t}", op.name()),
        (Some(t), Some(own), None) if t != own => format!("{} {own} on {t}", op.name()),
        (Some(t), _, _) => format!("{} {t}", op.name()),
    }
}

/// The statement findings of `ops`, in order: for each op, a rewrite or a
/// scan under a lock that stops writes, on each table it locks; data it
/// drops, or changes for good; then each finding it declares (R-0619,
/// R-0988). The first and the last are sized by their table; data lost is
/// reported whatever the table's size.
pub fn statements<'o>(ops: impl IntoIterator<Item = &'o Op>) -> Vec<Finding> {
    let mut out = Vec::new();
    for op in ops {
        let locks = op.locks();
        let subject = |table: Option<&QualifiedName>| statement_subject(op, table);
        for (table, level) in &locks.tables {
            let (rule, what) = if locks.rewrite {
                (
                    Rule::TableRewrite,
                    "may rewrite the table, copying every row to new storage",
                )
            } else if locks.scan && *level >= LockLevel::Share {
                (Rule::TableScan, "reads every row of the table")
            } else {
                continue;
            };
            out.push(Finding {
                rule,
                subject: subject(Some(table)),
                message: format!(
                    "{} {what} under {} on {table}, so {} wait until it's done. Run it \
                     when the table is quiet, or use a form that doesn't hold the lock \
                     for the whole table.",
                    op.name(),
                    level.sql(),
                    if *level == LockLevel::AccessExclusive {
                        "its reads and writes"
                    } else {
                        "its writes"
                    }
                )
                .into(),
                sized_by: Some(table.clone()),
            });
        }
        let table = op.table();
        let lost = match op.data_effect() {
            DataEffect::Lossy => {
                Some("drops data: its down brings back the structure, not the values")
            }
            DataEffect::Irreversible => Some("changes data so that no down can bring it back"),
            _ => None,
        };
        if let Some(lost) = lost {
            out.push(Finding {
                rule: Rule::DataLoss,
                subject: subject(table),
                message: format!("{} {lost}. Back up what it touches first.", op.name()).into(),
                sized_by: None,
            });
        }
        for declared in op.findings() {
            out.push(Finding {
                rule: Rule::Op(declared.code),
                subject: subject(table),
                message: declared.message.clone(),
                sized_by: table.cloned(),
            });
        }
    }
    out
}

/// The schema findings of `schema`: each foreign key no index leads with,
/// each redundant index (R-0318), and each `SECURITY DEFINER` function
/// with no `SET search_path` of its own (R-0110).
pub fn schema(schema: &Schema) -> Vec<Finding> {
    let mut out = Vec::new();
    for (name, table) in &schema.tables {
        let candidates = candidates(table);
        foreign_keys(name, table, &candidates, &mut out);
        redundant(name, &candidates, &mut out);
    }
    for (name, routine) in &schema.routines {
        if security_definer_without_path(routine) {
            out.push(Finding {
                rule: Rule::SecurityDefinerSearchPath,
                subject: routine_subject(name),
                message: "runs as its owner and finds names through the caller's search_path, \
                          so a caller who can create objects in a schema on that path can \
                          make it run their code with the owner's rights. Add SET search_path \
                          to the function, such as SET search_path = pg_catalog, pg_temp, and \
                          qualify every name it uses."
                    .into(),
                sized_by: None,
            });
        }
    }
    out
}

/// The words, in lowercase, that make a column named like a secret when
/// one of its name's words ([`name_words`]) is one of them or its plural,
/// the word with an `s` after it (R-0263); a word `api` followed by `key`
/// or `keys` counts as `apikey` or `apikeys`.
pub const SECRET_NAMES: &[&str] = &["password", "token", "secret", "apikey"];

/// The type keys ([`morm_core::cast::type_key`]) of the column types that
/// can hold a secret's text, alone or as a list: a `secret-name` finding
/// needs one.
pub const SECRET_TYPES: &[&str] = &[
    "text", "varchar", "bpchar", "citext", "bytea", "json", "jsonb",
];

/// The words of a column's name, in lowercase: split at each character
/// that isn't a letter or a digit, such as `_` and `-`, before an upper
/// case letter that follows a lower case one or a digit, and before an
/// upper case letter that follows another and comes before a lower case
/// one, so `api_key`, `apiKey` and `APIKey` are each `api`, `key`.
pub fn name_words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        if c.is_uppercase() && !word.is_empty() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev.is_lowercase() || prev.is_numeric() || (prev.is_uppercase() && next_lower) {
                words.push(std::mem::take(&mut word));
            }
        }
        word.extend(c.to_lowercase());
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The word of [`SECRET_NAMES`] a column named `name` is named like, if
/// any: one of its words is that word or its plural, `api` followed by
/// `key` or `keys` read as one word.
fn secret_word(name: &str) -> Option<&'static str> {
    let words = name_words(name);
    words.iter().enumerate().find_map(|(i, w)| {
        let joined;
        let w = match words.get(i + 1) {
            Some(k) if w == "api" && (k == "key" || k == "keys") => {
                joined = format!("api{k}");
                joined.as_str()
            }
            _ => w.as_str(),
        };
        let singular = w.strip_suffix('s').unwrap_or(w);
        SECRET_NAMES
            .iter()
            .copied()
            .find(|s| *s == w || *s == singular)
    })
}

/// Whether a column of `sql_type` can hold a secret's text: one of
/// [`SECRET_TYPES`], or a list of one.
fn holds_text(sql_type: &str) -> bool {
    let key = morm_core::cast::type_key(&morm_core::cast::cast_name(sql_type)).into_owned();
    SECRET_TYPES.contains(&key.trim_end_matches("[]"))
}

/// The model findings of `models`, as the manifest gives them: each column
/// of a type that can hold text ([`SECRET_TYPES`]) one of whose name's
/// words is one of [`SECRET_NAMES`], that isn't `#[col(secret)]` (R-0263),
/// and each `Decimal` field on a `numeric` with no precision, or a list of
/// one (R-0427). A subject names the model's schema, `public` when the
/// model names none, as the diff resolves it.
pub fn models(models: &[Model]) -> Vec<Finding> {
    let mut out = Vec::new();
    for model in models {
        let schema = model.schema.as_deref().unwrap_or("public");
        for column in &model.columns {
            let subject = format!("{schema}.{}.{}", model.table, column.name);
            if !column.secret
                && holds_text(&column.sql_type)
                && let Some(word) = secret_word(&column.name)
            {
                out.push(Finding {
                    rule: Rule::SecretName,
                    subject: subject.clone(),
                    message: format!(
                        "the column {} of {} (field {}) is named like a {word} but isn't \
                         secret, so Debug prints its value and Serialize sends it. Mark it \
                         #[col(secret)].",
                        column.name, model.rust_name, column.field
                    )
                    .into(),
                    sized_by: None,
                });
            }
            if column.decimal && unbounded_numeric(&column.sql_type) {
                out.push(Finding {
                    rule: Rule::UnboundedDecimal,
                    subject,
                    message: format!(
                        "{}.{} is a Decimal on {}, which takes values of any precision, past \
                         the 28 significant digits Decimal holds, so reading such a value back \
                         fails. Give the column a precision of 28 or less, such as \
                         numeric(20,4), or use morm::Numeric, which holds every numeric value.",
                        model.rust_name, column.field, column.sql_type
                    )
                    .into(),
                    sized_by: None,
                });
            }
        }
    }
    out
}

/// Whether `sql_type` is `numeric` with no precision, or a list of one:
/// `numeric`, `decimal`, `pg_catalog.numeric`, `numeric[]`, in any case.
fn unbounded_numeric(sql_type: &str) -> bool {
    let key = morm_core::cast::type_key(&morm_core::cast::cast_name(sql_type)).into_owned();
    key.trim_end_matches("[]") == "numeric" && !sql_type.contains('(')
}

fn routine_subject(name: &RoutineName) -> String {
    format!("{}.{}({})", name.schema, name.name, name.arguments)
}

/// Whether `routine` is `SECURITY DEFINER` with no `SET search_path` of
/// its own, read from the catalog's `prosecdef` and `proconfig`, not from
/// the printed definition, where the attribute shares a line with others.
fn security_definer_without_path(routine: &crate::schema::Routine) -> bool {
    routine.security_definer && !routine.config.iter().any(|c| c.starts_with("search_path="))
}

/// One element of an index's key: a column, with whatever follows it
/// (`DESC`, a collation, an operator class), or an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Element {
    Column(String, String),
    Expression(String),
}

impl Element {
    fn column(&self) -> Option<&str> {
        match self {
            Element::Column(c, _) => Some(c),
            Element::Expression(_) => None,
        }
    }
}

/// An index, or the index a key or unique constraint is backed by, as
/// `lint` compares them.
#[derive(Debug)]
struct Candidate<'t> {
    name: &'t str,
    /// `index`, `primary key` or `unique constraint`.
    what: &'static str,
    method: String,
    unique: bool,
    elements: Vec<Element>,
    include: bool,
    predicate: Option<String>,
}

fn candidates(table: &Table) -> Vec<Candidate<'_>> {
    let mut out = Vec::new();
    if let Some(key) = &table.primary_key {
        out.push(Candidate {
            name: &key.name,
            what: "primary key",
            method: "btree".to_owned(),
            unique: true,
            elements: key
                .columns
                .iter()
                .map(|c| Element::Column(c.clone(), String::new()))
                .collect(),
            include: key.definition.contains(" INCLUDE ("),
            predicate: None,
        });
    }
    for (name, constraint) in &table.constraints {
        if constraint.kind != ConstraintKind::Unique {
            continue;
        }
        let def = constraint.definition.as_str();
        let Some(list) = def
            .strip_prefix("UNIQUE NULLS NOT DISTINCT ")
            .or_else(|| def.strip_prefix("UNIQUE "))
        else {
            continue;
        };
        let Some((elements, rest)) = element_list(list) else {
            continue;
        };
        out.push(Candidate {
            name,
            what: "unique constraint",
            method: "btree".to_owned(),
            unique: true,
            elements,
            include: rest.trim_start().starts_with("INCLUDE ("),
            predicate: None,
        });
    }
    for (name, index) in &table.indexes {
        if let Some(c) = parse_index(name, &index.definition) {
            out.push(c);
        }
    }
    out
}

/// An index, from its definition as `pg_get_indexdef` prints it: `CREATE
/// [UNIQUE] INDEX name ON s.t USING method (elements) [INCLUDE (..)]
/// [NULLS NOT DISTINCT] [WITH (..)] [TABLESPACE ..] [WHERE ..]`.
fn parse_index<'t>(name: &'t str, definition: &str) -> Option<Candidate<'t>> {
    let unique = definition.starts_with("CREATE UNIQUE INDEX ");
    let rest = definition.split_once(" USING ")?.1;
    let (method, rest) = rest.split_once(' ')?;
    let (elements, rest) = element_list(rest)?;
    let predicate = rest.split_once(" WHERE ").map(|(_, p)| p.to_owned());
    Some(Candidate {
        name,
        what: "index",
        method: method.to_owned(),
        unique,
        elements,
        include: rest.trim_start().starts_with("INCLUDE ("),
        predicate,
    })
}

/// The elements of a parenthesised list at the start of `text`, split at
/// its top-level commas, and what follows the list.
fn element_list(text: &str) -> Option<(Vec<Element>, &str)> {
    let inner = text.strip_prefix('(')?;
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in inner.char_indices() {
        match c {
            _ if quote == Some(c) => quote = None,
            _ if quote.is_some() => {}
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' if depth == 0 => {
                parts.push(&inner[start..i]);
                return Some((parts.into_iter().map(element).collect(), &inner[i + 1..]));
            }
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    None
}

fn element(text: &str) -> Element {
    let text = text.trim();
    if !text.starts_with('(')
        && let Some((name, rest)) = crate::ops::identifier(text)
        && !rest.starts_with('(')
        && !rest.starts_with('.')
    {
        return Element::Column(name, rest.trim().to_owned());
    }
    Element::Expression(text.to_owned())
}

/// R-0318's first rule: a foreign key whose columns no index or key leads
/// with, so each delete or key update on the table it references scans
/// this one. A hash index serves a one-column key.
fn foreign_keys(
    name: &QualifiedName,
    table: &Table,
    candidates: &[Candidate<'_>],
    out: &mut Vec<Finding>,
) {
    for constraint in table.constraints.values() {
        if constraint.kind != ConstraintKind::ForeignKey {
            continue;
        }
        let Some((columns, _)) = crate::diff::foreign_key_columns(&constraint.definition) else {
            continue;
        };
        let served = candidates.iter().any(|c| {
            if c.predicate.is_some() || c.elements.len() < columns.len() {
                return false;
            }
            let lead: Option<Vec<&str>> = c.elements[..columns.len()]
                .iter()
                .map(Element::column)
                .collect();
            let Some(mut lead) = lead else {
                return false;
            };
            lead.sort_unstable();
            let mut wanted: Vec<&str> = columns.iter().map(String::as_str).collect();
            wanted.sort_unstable();
            lead == wanted && (c.method == "btree" || (c.method == "hash" && columns.len() == 1))
        });
        if !served {
            let list = columns.join(", ");
            out.push(Finding {
                rule: Rule::ForeignKeyWithoutIndex,
                subject: format!("{name}({list})"),
                message: format!(
                    "the foreign key on {name}({list}) has no index that starts with its \
                     columns, so every delete or key change on the table it references scans \
                     {name}, and joins on it can't use an index. Add an index on ({list})."
                )
                .into(),
                sized_by: None,
            });
        }
    }
}

/// R-0318's second rule: a plain index whose work another index or key
/// already does: a btree whose key leads another btree's with the same
/// predicate, an exact copy, or a hash index on a column a btree leads with.
fn redundant(name: &QualifiedName, candidates: &[Candidate<'_>], out: &mut Vec<Finding>) {
    for (i, a) in candidates.iter().enumerate() {
        if a.what != "index" || a.include {
            continue;
        }
        let by = candidates.iter().enumerate().find(|&(j, b)| {
            if i == j {
                return false;
            }
            if a.method == "hash" {
                return a.elements.len() == 1
                    && a.predicate.is_none()
                    && b.method == "btree"
                    && b.predicate.is_none()
                    && a.elements[0].column().is_some()
                    && b.elements.first().and_then(Element::column) == a.elements[0].column();
            }
            if a.method != "btree" || b.method != "btree" || a.predicate != b.predicate {
                return false;
            }
            if a.elements.len() > b.elements.len()
                || b.elements[..a.elements.len()] != a.elements[..]
            {
                return false;
            }
            if a.elements.len() < b.elements.len() {
                // A unique index on fewer columns enforces what the longer one doesn't.
                return !a.unique;
            }
            // The same key: a unique copy does all a plain one does; of two
            // alike, the one sorting later is reported.
            match (a.unique, b.unique) {
                (true, false) => false,
                (false, true) => true,
                _ => b.what != "index" || b.name < a.name,
            }
        });
        if let Some((_, b)) = by {
            let message = if a.method == "hash" {
                format!(
                    "the hash index {} and the btree {} {} both start with the same column, \
                     and the btree serves every lookup the hash one does. Drop {}.",
                    a.name, b.what, b.name, a.name
                )
            } else {
                format!(
                    "{} {} already serves every lookup the index {} does. Drop {}.",
                    b.what, b.name, a.name, a.name
                )
            };
            out.push(Finding {
                rule: Rule::RedundantIndex,
                subject: format!("{name}.{}", a.name),
                message: message.into(),
                sized_by: None,
            });
        }
    }
}

/// How big a table must be for a statement finding on it to matter: one
/// at or past either bound does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threshold {
    /// Rows, as the planner's estimate holds them.
    pub rows: u64,
    /// Bytes, its indexes and TOAST included.
    pub bytes: u64,
}

impl From<&morm_core::config::Lint> for Threshold {
    /// `[lint]`'s `big_table_rows` and `big_table_size`, by default 10,000
    /// rows or 10 MiB.
    fn from(lint: &morm_core::config::Lint) -> Threshold {
        Threshold {
            rows: lint.big_table_rows,
            bytes: lint.big_table_size,
        }
    }
}

/// A table's size on a real database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSize {
    /// Its rows, as the planner estimates them: its pages now, times the
    /// rows per page its last vacuum or analyze counted, or, for a table
    /// never vacuumed or analyzed or that had no pages then, the rows a
    /// page holds by its columns' widths. A partitioned table's is the sum
    /// of its leaf partitions', analyzed or not.
    pub rows: u64,
    /// Its bytes, its indexes and TOAST included.
    pub bytes: u64,
}

/// The sizes of a database's tables, for [`by_size`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    tables: BTreeMap<QualifiedName, TableSize>,
}

impl Sizes {
    /// Reads every table's size on `client`: plain tables, materialized
    /// views, partitioned tables as the sum of their leaf partitions, and
    /// each partition by its own size, a sub-partitioned one as the sum of
    /// its leaves, since the catalog reader and the diff name partitions
    /// as tables of their own. Rows are estimated as Postgres's planner
    /// does (`estimate_rel_size`): the main fork's pages now times a
    /// density, `reltuples / relpages` when a vacuum or analyze counted
    /// both, and otherwise the whole rows that fit in a page less its
    /// 24-byte header, a row's width being its fixed-width columns'
    /// lengths, 32 for each other column, and 28 bytes of header and
    /// pointer. It differs from the planner in three ways: a column with a
    /// typmod, such as `varchar(255)`, counts 32 bytes rather than the
    /// width the planner takes from its typmod; a table under 10 pages
    /// isn't raised to 10; and the table's `fillfactor` is ignored, so a
    /// table with a fillfactor under 100 that was never analyzed is
    /// over-counted (by 2 at 50). The typmod one cuts both ways: a typmod
    /// wider than 32 bytes over-counts rows, and a narrower one, such as
    /// `varchar(4)` (20 bytes to the planner) or `char(2)` (12),
    /// under-counts them, so a never-analyzed table of narrow columns can
    /// be judged smaller than the planner would judge it. The 10-page
    /// floor only touches tables far under any bound. Until a table is
    /// analyzed, the estimate is only an estimate either way; the README
    /// says to run `ANALYZE` first.
    pub async fn read(client: &impl GenericClient) -> Result<Sizes> {
        let rows = client
            .query(
                "WITH est AS ( \
                   SELECT c.oid, \
                          pg_catalog.ceil(pg_catalog.pg_relation_size(c.oid) \
                            / pg_catalog.current_setting('block_size')::pg_catalog.float8) \
                          * CASE WHEN c.reltuples >= 0 AND c.relpages > 0 \
                            THEN c.reltuples::pg_catalog.float8 / c.relpages \
                            ELSE pg_catalog.floor( \
                              (pg_catalog.current_setting('block_size')::pg_catalog.float8 - 24) \
                              / (w.width + 28)) END AS rows \
                     FROM pg_catalog.pg_class c, \
                          LATERAL (SELECT COALESCE(pg_catalog.sum( \
                                     CASE WHEN a.attlen > 0 THEN a.attlen ELSE 32 END), 0) \
                                     ::pg_catalog.float8 AS width \
                                     FROM pg_catalog.pg_attribute a \
                                    WHERE a.attrelid = c.oid AND a.attnum > 0 \
                                      AND NOT a.attisdropped) w \
                    WHERE c.relkind IN ('r', 'm') \
                 ) \
                 SELECT n.nspname::text, c.relname::text, \
                        CASE WHEN c.relkind = 'p' THEN \
                          (SELECT pg_catalog.sum(e.rows) \
                             FROM pg_catalog.pg_partition_tree(c.oid) t \
                             JOIN est e ON e.oid = t.relid WHERE t.isleaf) \
                        ELSE (SELECT e.rows FROM est e WHERE e.oid = c.oid) \
                        END::pg_catalog.float8, \
                        CASE WHEN c.relkind = 'p' THEN \
                          (SELECT pg_catalog.sum(pg_catalog.pg_total_relation_size(t.relid)) \
                             FROM pg_catalog.pg_partition_tree(c.oid) t WHERE t.isleaf) \
                        ELSE pg_catalog.pg_total_relation_size(c.oid) END::pg_catalog.int8 \
                   FROM pg_catalog.pg_class c \
                   JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                  WHERE c.relkind IN ('r', 'p', 'm') \
                    AND n.nspname <> 'information_schema' AND n.nspname !~ '^pg_'",
                &[],
            )
            .await?;
        let mut sizes = Sizes::default();
        for row in rows {
            let rows: Option<f64> = row.get(2);
            let bytes: Option<i64> = row.get(3);
            sizes.insert(
                QualifiedName::new(row.get::<_, String>(0), row.get::<_, String>(1)),
                TableSize {
                    // An estimate: never negative, and whole.
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "an estimate, checked non-negative"
                    )]
                    rows: rows.filter(|r| *r >= 0.0).map_or(0, |r| r.round() as u64),
                    bytes: bytes.and_then(|b| u64::try_from(b).ok()).unwrap_or(0),
                },
            );
        }
        Ok(sizes)
    }

    /// Records `table`'s size.
    pub fn insert(&mut self, table: QualifiedName, size: TableSize) {
        self.tables.insert(table, size);
    }

    /// `table`'s size, or `None` when the database has no such table.
    pub fn get(&self, table: &QualifiedName) -> Option<TableSize> {
        self.tables.get(table).copied()
    }

    /// Whether `table` is big enough for a finding on it to matter, at or
    /// past either of `threshold`'s bounds; `None` when the database has
    /// no such table.
    pub fn matters(&self, table: &QualifiedName, threshold: Threshold) -> Option<bool> {
        self.get(table)
            .map(|s| s.bytes >= threshold.bytes || s.rows >= threshold.rows)
    }
}

/// What [`by_size`] kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BySize {
    /// The findings kept.
    pub findings: Vec<Finding>,
    /// The tables the migration chain has and the database doesn't, whose
    /// findings were kept, in the order first found: the database isn't
    /// at the chain's state, so their size there says nothing.
    pub missing: Vec<QualifiedName>,
}

/// `findings` with each lock or rewrite finding on a table too small to
/// matter left out (R-0619, R-0988): only those [`Finding::sized_by`]
/// names, and only when `sizes` says the table is under both bounds, or
/// the database doesn't have it and neither does `chain`, the schema the
/// migration chain builds, so it's a table the pending migration creates.
/// One `chain` has and the database doesn't is kept, as big, and named in
/// [`BySize::missing`]. A finding on a table the pending migration renames
/// names it as the rename leaves it, which neither the database nor
/// `chain` has yet, so `renamed`, [`Plan::renamed_tables`], gives the name
/// both are read by (S32-25).
///
/// [`Plan::renamed_tables`]: crate::Plan::renamed_tables
pub fn by_size(
    findings: Vec<Finding>,
    sizes: &Sizes,
    threshold: Threshold,
    chain: &Schema,
    renamed: &BTreeMap<QualifiedName, QualifiedName>,
) -> BySize {
    let mut missing = Vec::new();
    let findings = findings
        .into_iter()
        .filter(|f| {
            let Some(t) = &f.sized_by else {
                return true;
            };
            let now = t;
            let t = renamed.get(now).unwrap_or(now);
            // A database the migration already ran on has the new name.
            let sized = sizes
                .matters(t, threshold)
                .or_else(|| sizes.matters(now, threshold));
            match sized {
                Some(m) => m,
                None if chain.tables.contains_key(t) => {
                    if !missing.contains(t) {
                        missing.push(t.clone());
                    }
                    true
                }
                None => false,
            }
        })
        .collect();
    BySize { findings, missing }
}

/// `findings` without those whose [`Finding::key`] is among `accepted`,
/// and the accepted keys no finding had, which a project can drop.
pub fn accept(findings: Vec<Finding>, accepted: &[String]) -> (Vec<Finding>, Vec<&str>) {
    let mut used = vec![false; accepted.len()];
    let kept = findings
        .into_iter()
        .filter(|f| {
            let key = f.key();
            match accepted.iter().position(|a| *a == key) {
                Some(i) => {
                    used[i] = true;
                    false
                }
                None => true,
            }
        })
        .collect();
    let unused = accepted
        .iter()
        .zip(used)
        .filter(|(_, u)| !u)
        .map(|(a, _)| a.as_str())
        .collect();
    (kept, unused)
}

#[cfg(test)]
mod tests;
