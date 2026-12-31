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
    /// The hand-written migration it proved first and wrote the
    /// `meta.json` of again (not with `--plan`), if any (S32-4).
    pub sealed: Option<PathBuf>,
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
            sealed: None,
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

/// How a [`Feature`] shows in a model's SQL text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// A call of this function: the name followed by `(`.
    Call(&'static str),
    /// A call of this function with at least one argument, for a function
    /// whose form with none is older, such as `random()`.
    CallWithArgs(&'static str),
    /// These keywords one after another.
    Words(&'static [&'static str]),
    /// This keyword, not followed by `(`.
    Bare(&'static str),
    /// A number written with `_` between digits, or in hex, octal or
    /// binary (`0x`, `0o`, `0b`).
    NumberSyntax,
    /// `PERIOD` before a column inside a `FOREIGN KEY`'s column lists.
    ForeignKeyPeriod,
}

/// A function or syntax a model can use in a default, a generated column,
/// an index or a constraint, that needs Postgres `needs` or later (R-0602),
/// from each release's notes, with a statement that runs on that version
/// and is refused on the one before, which a test runs on each server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    /// What it is, as a refusal names it.
    pub name: &'static str,
    /// The oldest major version that runs it.
    pub needs: u32,
    /// How it's found.
    pub matcher: Matcher,
    /// A statement that uses it.
    pub probe: &'static str,
}

const fn f(name: &'static str, needs: u32, matcher: Matcher, probe: &'static str) -> Feature {
    Feature {
        name,
        needs,
        matcher,
        probe,
    }
}

/// The functions and syntax Postgres 16, 17 and 18 added that a model can
/// use (R-0602), each found outside strings, quoted names and comments. A
/// model with `min_postgres` below an entry's version that uses it is
/// refused. Left out, since they can't be told from older forms by their
/// text: `json_object()` (its array form is older), `json()` (a cast to
/// `json` is older), `interval 'infinity'` (17), and `bytea` to integer
/// casts (18); a scratch server of `min_postgres`'s version proves them
/// (README).
pub const FEATURES: &[Feature] = &[
    // Postgres 16.
    f(
        "any_value()",
        16,
        Matcher::Call("any_value"),
        "SELECT any_value(x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "IS JSON",
        16,
        Matcher::Words(&["is", "json"]),
        "SELECT '{}' IS JSON",
    ),
    f(
        "IS NOT JSON",
        16,
        Matcher::Words(&["is", "not", "json"]),
        "SELECT 'x' IS NOT JSON",
    ),
    f(
        "json_array()",
        16,
        Matcher::Call("json_array"),
        "SELECT json_array(1, 2)",
    ),
    f(
        "json_arrayagg()",
        16,
        Matcher::Call("json_arrayagg"),
        "SELECT json_arrayagg(x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "json_objectagg()",
        16,
        Matcher::Call("json_objectagg"),
        "SELECT json_objectagg('k' VALUE x) FROM (VALUES (1)) v(x)",
    ),
    f(
        "random_normal()",
        16,
        Matcher::Call("random_normal"),
        "SELECT random_normal()",
    ),
    f(
        "array_sample()",
        16,
        Matcher::Call("array_sample"),
        "SELECT array_sample(ARRAY[1, 2, 3], 2)",
    ),
    f(
        "array_shuffle()",
        16,
        Matcher::Call("array_shuffle"),
        "SELECT array_shuffle(ARRAY[1, 2])",
    ),
    f(
        "date_add()",
        16,
        Matcher::Call("date_add"),
        "SELECT date_add('2024-01-01 00:00+00'::timestamptz, '1 day'::interval)",
    ),
    f(
        "date_subtract()",
        16,
        Matcher::Call("date_subtract"),
        "SELECT date_subtract('2024-01-01 00:00+00'::timestamptz, '1 day'::interval)",
    ),
    f(
        "pg_input_is_valid()",
        16,
        Matcher::Call("pg_input_is_valid"),
        "SELECT pg_input_is_valid('1', 'integer')",
    ),
    f(
        "pg_input_error_info()",
        16,
        Matcher::Call("pg_input_error_info"),
        "SELECT * FROM pg_input_error_info('x', 'integer')",
    ),
    f("erf()", 16, Matcher::Call("erf"), "SELECT erf(0.5)"),
    f("erfc()", 16, Matcher::Call("erfc"), "SELECT erfc(0.5)"),
    f(
        "SYSTEM_USER",
        16,
        Matcher::Bare("system_user"),
        "SELECT system_user",
    ),
    f(
        "numbers with _ or in hex, octal or binary",
        16,
        Matcher::NumberSyntax,
        "SELECT 1_000 + 0x1F",
    ),
    // Postgres 17.
    f(
        "json_value()",
        17,
        Matcher::Call("json_value"),
        "SELECT json_value('{\"a\": 1}', '$.a')",
    ),
    f(
        "json_query()",
        17,
        Matcher::Call("json_query"),
        "SELECT json_query('{\"a\": [1]}', '$.a')",
    ),
    f(
        "json_exists()",
        17,
        Matcher::Call("json_exists"),
        "SELECT json_exists('{\"a\": 1}', '$.a')",
    ),
    f(
        "json_table()",
        17,
        Matcher::Call("json_table"),
        "SELECT * FROM json_table('[1]', '$[*]' COLUMNS (x int PATH '$'))",
    ),
    f(
        "json_scalar()",
        17,
        Matcher::Call("json_scalar"),
        "SELECT json_scalar(1)",
    ),
    f(
        "json_serialize()",
        17,
        Matcher::Call("json_serialize"),
        "SELECT json_serialize('{\"a\": 1}')",
    ),
    f(
        "uuid_extract_timestamp()",
        17,
        Matcher::Call("uuid_extract_timestamp"),
        "SELECT uuid_extract_timestamp('017f22e2-79b0-7cc3-98c4-dc0c0c07398f')",
    ),
    f(
        "uuid_extract_version()",
        17,
        Matcher::Call("uuid_extract_version"),
        "SELECT uuid_extract_version('017f22e2-79b0-7cc3-98c4-dc0c0c07398f')",
    ),
    f("to_bin()", 17, Matcher::Call("to_bin"), "SELECT to_bin(5)"),
    f("to_oct()", 17, Matcher::Call("to_oct"), "SELECT to_oct(8)"),
    f(
        "random(min, max)",
        17,
        Matcher::CallWithArgs("random"),
        "SELECT random(1, 10)",
    ),
    f(
        "unicode_assigned()",
        17,
        Matcher::Call("unicode_assigned"),
        "SELECT unicode_assigned('a')",
    ),
    f(
        "to_regtypemod()",
        17,
        Matcher::Call("to_regtypemod"),
        "SELECT to_regtypemod('varchar(3)')",
    ),
    f(
        "pg_basetype()",
        17,
        Matcher::Call("pg_basetype"),
        "SELECT pg_basetype('int4'::regtype)",
    ),
    f(
        "AT LOCAL",
        17,
        Matcher::Words(&["at", "local"]),
        "SELECT now() AT LOCAL",
    ),
    // Postgres 18.
    f("uuidv7()", 18, Matcher::Call("uuidv7"), "SELECT uuidv7()"),
    f("uuidv4()", 18, Matcher::Call("uuidv4"), "SELECT uuidv4()"),
    f(
        "casefold()",
        18,
        Matcher::Call("casefold"),
        "SELECT casefold('A')",
    ),
    f(
        "array_sort()",
        18,
        Matcher::Call("array_sort"),
        "SELECT array_sort(ARRAY[2, 1])",
    ),
    f(
        "array_reverse()",
        18,
        Matcher::Call("array_reverse"),
        "SELECT array_reverse(ARRAY[1, 2])",
    ),
    f(
        "crc32()",
        18,
        Matcher::Call("crc32"),
        "SELECT crc32('a'::bytea)",
    ),
    f(
        "crc32c()",
        18,
        Matcher::Call("crc32c"),
        "SELECT crc32c('a'::bytea)",
    ),
    f("gamma()", 18, Matcher::Call("gamma"), "SELECT gamma(0.5)"),
    f(
        "lgamma()",
        18,
        Matcher::Call("lgamma"),
        "SELECT lgamma(0.5)",
    ),
    f(
        "NOT ENFORCED",
        18,
        Matcher::Words(&["not", "enforced"]),
        "CREATE TEMP TABLE morm_f18_ne (a int, CHECK (a > 0) NOT ENFORCED)",
    ),
    f(
        "WITHOUT OVERLAPS",
        18,
        Matcher::Words(&["without", "overlaps"]),
        "CREATE TEMP TABLE morm_f18_wo (k int4range, r int4range, UNIQUE (k, r WITHOUT OVERLAPS))",
    ),
    f(
        "PERIOD in a foreign key",
        18,
        Matcher::ForeignKeyPeriod,
        "CREATE TEMP TABLE morm_f18_p (k int4range, r int4range, PRIMARY KEY (k, r WITHOUT OVERLAPS)); \
         CREATE TEMP TABLE morm_f18_c (k int4range, r int4range, \
         FOREIGN KEY (k, PERIOD r) REFERENCES morm_f18_p (k, PERIOD r))",
    ),
];

/// A token of SQL text, as [`tokens`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// A name or keyword, lower-cased; a quoted name is [`Token::Other`].
    Word(String),
    /// A number, as written.
    Number(String),
    /// `(`.
    Open,
    /// `;`.
    Semi,
    /// Anything else, a string, a quoted name or a sign.
    Other,
}

/// `sql`'s tokens, with strings (`E''` ones too), dollar quotes, quoted
/// names and comments each one [`Token::Other`] or nothing.
pub fn tokens(sql: &str) -> Vec<Token> {
    let b = sql.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
    while i < b.len() {
        match b[i] {
            b'\'' | b'"' => {
                let q = b[i];
                // An `E'...'` string takes backslash escapes.
                let escapes = q == b'\''
                    && matches!(out.last(), Some(Token::Word(w)) if w == "e")
                    && i > 0
                    && (b[i - 1] == b'e' || b[i - 1] == b'E');
                if escapes {
                    out.pop();
                }
                i += 1;
                while i < b.len() {
                    if escapes && b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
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
                out.push(Token::Other);
            }
            b'$' => {
                // `$tag$ ... $tag$`, or `$n`.
                let mut j = i + 1;
                while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                    j += 1;
                }
                if b.get(j) == Some(&b'$') && !b[i + 1..j].first().is_some_and(u8::is_ascii_digit) {
                    let tag = &sql[i..=j];
                    match sql[j + 1..].find(tag) {
                        Some(end) => i = j + 1 + end + tag.len(),
                        None => i = b.len(),
                    }
                } else {
                    i = j;
                }
                out.push(Token::Other);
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
            c if c.is_ascii_digit()
                || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) =>
            {
                let start = i;
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric()
                        || b[i] == b'_'
                        || b[i] == b'.'
                        || ((b[i] == b'+' || b[i] == b'-')
                            && matches!(b[i - 1], b'e' | b'E')
                            && !sql[start..i].starts_with("0x")))
                {
                    i += 1;
                }
                out.push(Token::Number(sql[start..i].to_owned()));
            }
            c if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 => {
                let start = i;
                while i < b.len() && word(b[i]) {
                    i += 1;
                }
                out.push(Token::Word(sql[start..i].to_ascii_lowercase()));
            }
            b'(' => {
                out.push(Token::Open);
                i += 1;
            }
            b';' => {
                out.push(Token::Semi);
                i += 1;
            }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                out.push(Token::Other);
                i += 1;
            }
        }
    }
    out
}

/// The function names `sql` calls, lower-cased: each name followed by `(`,
/// outside strings, quoted names and comments.
pub fn calls(sql: &str) -> Vec<String> {
    let t = tokens(sql);
    t.iter()
        .enumerate()
        .filter_map(|(i, x)| match (x, t.get(i + 1)) {
            (Token::Word(w), Some(Token::Open)) => Some(w.clone()),
            _ => None,
        })
        .collect()
}

/// The entries of [`FEATURES`] `sql` uses.
pub fn features(sql: &str) -> Vec<&'static Feature> {
    let t = tokens(sql);
    let word = |i: usize| match t.get(i) {
        Some(Token::Word(w)) => Some(w.as_str()),
        _ => None,
    };
    let foreign = {
        let words: Vec<&str> = t
            .iter()
            .filter_map(|x| match x {
                Token::Word(w) => Some(w.as_str()),
                _ => None,
            })
            .collect();
        words.windows(2).any(|w| w == ["foreign", "key"]) || words.contains(&"references")
    };
    FEATURES
        .iter()
        .filter(|f| {
            (0..t.len()).any(|i| match f.matcher {
                Matcher::Call(name) => word(i) == Some(name) && t.get(i + 1) == Some(&Token::Open),
                Matcher::CallWithArgs(name) => {
                    word(i) == Some(name)
                        && t.get(i + 1) == Some(&Token::Open)
                        && t.get(i + 2).is_some_and(|x| *x != Token::Other)
                }
                Matcher::Words(ws) => ws.iter().enumerate().all(|(k, w)| word(i + k) == Some(w)),
                Matcher::Bare(name) => word(i) == Some(name) && t.get(i + 1) != Some(&Token::Open),
                Matcher::NumberSyntax => matches!(&t[i], Token::Number(n)
                    if n.contains('_')
                        || ["0x", "0o", "0b", "0X", "0O", "0B"].iter().any(|p| n.starts_with(p))),
                Matcher::ForeignKeyPeriod => {
                    foreign
                        && word(i) == Some("period")
                        && word(i + 1).is_some()
                        && matches!(t.get(i.wrapping_sub(1)), Some(Token::Open | Token::Other))
                }
            })
        })
        .collect()
}

/// R-0602's refusals for `manifest` under `min_postgres`, each naming the
/// model, the field or object, the function or syntax and the version it
/// needs.
pub fn feature_refusals(manifest: &Manifest, min_postgres: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |model: &str, what: String, sql: &str| {
        for f in features(sql) {
            if min_postgres < f.needs {
                out.push(format!(
                    "{model}.{what} uses {}, which needs Postgres {}, and [migrations] \
                     min_postgres is {min_postgres}: raise min_postgres, or don't use it",
                    f.name, f.needs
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
/// same definition. Either way the new name must be one the model declares
/// for the table, and when only a column was renamed, the object must be on
/// that one column (S32-1).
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
            // Carried only to a name the model declares for the table, and,
            // when only a column was renamed, only for an object on that one
            // column, so a check whose own name merely matches a renamed
            // column keeps its name (S32-1).
            let to = object_name(new, kind, &[after(p).as_str()]);
            let on_renamed = on.len() == 1 && moved.was(on[0]) != on[0];
            let declared = targets.iter().any(|(n, _)| *n == to);
            return (declared && (old != new || on_renamed)).then_some(to);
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
            ..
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

/// What "the up reaches the models exactly" compares (R-0590): every
/// object the models build in database B, their schemas, extensions,
/// tables, the sequences their `serial` columns own and the enum types
/// their columns use, among them, and every schema, extension and table
/// `after` holds, which the diff manages. Grants are left out, since a
/// model declares none: B's are only Postgres's defaults. An object the
/// chain made by hand that no model declares, such as a view or a function,
/// is left as it is by the up; the down is compared with the whole schema
/// before it.
fn reach_scope(after: &Schema, models: &Schema) -> Vec<String> {
    let mut scope: BTreeSet<String> = models
        .objects()
        .into_iter()
        .filter(|o| !o.starts_with("grant "))
        .collect();
    scope.extend(after.objects().into_iter().filter(|o| {
        o.starts_with("schema ") || o.starts_with("extension ") || o.starts_with("table ")
    }));
    scope.into_iter().collect()
}

/// R-0590's refusal for each object the up leaves different from the
/// models, naming it, with what to do where no op of this morm makes the
/// change.
fn unreached(after: &Schema, models: &Schema) -> Vec<String> {
    let scope = reach_scope(after, models);
    crate::fingerprint::differences(&after.restrict(&scope), &models.restrict(&scope))
        .into_iter()
        .map(|d| {
            let how = if d.starts_with("enum ") {
                "adding, removing or reordering an enum type's labels is the managed enums' work \
                 (steps 51 and 57), which this morm doesn't do yet: keep the labels the chain has \
                 in the model, or change the type in a migration of your own, written with \
                 makemigrations --empty, and run makemigrations again"
            } else {
                "no op of this morm makes that change: change it in a migration of your own, \
                 written with makemigrations --empty, and run makemigrations again"
            };
            format!("the up doesn't reach the models exactly: {d}; {how}")
        })
        .collect()
}

/// R-0591's refusal for each object the down leaves different from the
/// schema before, naming it, with how to go on.
fn unreturned(back: &Schema, before: &Schema) -> Vec<String> {
    crate::fingerprint::differences(back, before)
        .into_iter()
        .map(|d| {
            format!(
                "the down doesn't return to the previous schema exactly: {d}; the down can't put \
                 it back, so drop or change it in an earlier migration of your own, written with \
                 makemigrations --empty (its DROP in up.sql, what makes it again in down.sql), \
                 and run makemigrations again"
            )
        })
        .collect()
}

/// Runs `makemigrations` for `manifest`'s models against the chain in
/// `dir`, on `scratch`, after [`Scratch::sweep`]. The caller awaits
/// [`Scratch::finish`] after it on every path, as [`guarded`] does.
///
/// When the chain's last migration is one `--empty` wrote and its SQL was
/// edited since, it's proven first, as [`prove_hand_written`] says, and
/// its `meta.json` written again (not with `--plan`), before the models
/// are compared with the chain (S32-4).
pub async fn makemigrations(
    scratch: &Scratch,
    config: &Config,
    manifest: &Manifest,
    dir: &Path,
    mut options: Options,
) -> Result<Outcome> {
    let swept = scratch.sweep().await?;
    let mut chain = files::read_chain_to_prove(dir)?;
    let mut sealed = None;
    if chain.last().is_some_and(|m| m.edited) {
        let replay: Vec<ChainMigration> = chain
            .iter()
            .map(Migration::chain_migration)
            .collect::<Result<_>>()?;
        match prove_hand_written(scratch, &replay, chain.last().expect("checked")).await? {
            Err(refusals) => {
                let mut out = Outcome::new(Status::Refused);
                out.refusals = refusals;
                out.swept = swept;
                return Ok(out);
            }
            Ok(meta) => {
                let last = chain.last_mut().expect("checked");
                if !options.plan_only {
                    files::rewrite_meta(&last.dir, &meta)?;
                }
                last.meta = meta;
                last.edited = false;
                sealed = Some(last.dir.clone());
            }
        }
    }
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
    outcome.sealed = sealed;
    Ok(outcome)
}

/// Whether a statement of hand-written SQL can change rows: anything but
/// DDL, grants, comments, settings and maintenance, so an `UPDATE`, a `DO`
/// block, a `CALL` or a `SELECT` of a function is taken to.
fn writes_rows(sql: &str) -> bool {
    const SCHEMA_ONLY: [&str; 15] = [
        "create", "alter", "drop", "comment", "grant", "revoke", "set", "reset", "lock", "analyze",
        "vacuum", "reindex", "cluster", "refresh", "security",
    ];
    statement_starts(sql)
        .iter()
        .any(|w| !SCHEMA_ONLY.contains(&w.as_str()))
}

/// The first word of each statement of `sql`, lower-cased, outside strings,
/// quoted names, dollar quotes and comments.
fn statement_starts(sql: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut want = true;
    for t in tokens(sql) {
        match t {
            Token::Semi => want = true,
            Token::Word(w) if want => {
                out.push(w);
                want = false;
            }
            _ => want = false,
        }
    }
    out
}

/// Each column's rows' checksum ([`proof::checksums`] of that column
/// alone), by table and column.
async fn column_sums(
    client: &tokio_postgres::Client,
    keep: &BTreeMap<QualifiedName, Vec<String>>,
) -> Result<BTreeMap<(QualifiedName, String), (i64, String)>> {
    let mut out = BTreeMap::new();
    for (t, cols) in keep {
        for c in cols {
            let one = BTreeMap::from([(t.clone(), vec![c.clone()])]);
            if let Some(s) = proof::checksums(client, &one).await?.remove(t) {
                out.insert((t.clone(), c.clone()), s);
            }
        }
    }
    Ok(out)
}

/// Proves the chain's last migration, one `makemigrations --empty` wrote
/// whose `up.sql` or `down.sql` a person edited (S32-4), on a fresh
/// database where the chain before it is replayed, with synthetic rows in
/// it: its up runs, its down returns to the schema before exactly, and its
/// up again gives the same fingerprint. Its data effects are worked out,
/// since hand-written SQL's can't be read from ops: each direction's is the
/// worst of the diff's ops between its two schemas, and `lossy` where its
/// SQL holds a statement that can change rows ([`writes_rows`]) or, for
/// the up, where it changed the rows of a column it kept. Lint doesn't read
/// hand-written SQL. Its new `meta.json`, with its fingerprints, `objects`,
/// `pg_major`, data effects and checksum, or the refusals.
async fn prove_hand_written(
    scratch: &Scratch,
    replay: &[ChainMigration],
    m: &Migration,
) -> Result<std::result::Result<Meta, Vec<String>>> {
    let name = m.dir.display().to_string();
    let up = files::split(&m.up).map_err(|e| Error::Chain {
        message: format!("{name}/up.sql: {e}").into(),
    })?;
    let down = files::split(&m.down).map_err(|e| Error::Chain {
        message: format!("{name}/down.sql: {e}").into(),
    })?;
    let mut db = scratch.create().await?;
    let proven = async {
        let (prior, _) = replay.split_at(replay.len() - 1);
        db.replay(prior).await?;
        let before = db.read().await?;
        let version: String = db
            .session()
            .client()
            .query_one("SHOW server_version_num", &[])
            .await?
            .get(0);
        let fill = Fill {
            enums: Fill::enums_of(&before),
            labels: BTreeMap::new(),
            rules: Vec::new(),
            changes: BTreeMap::new(),
        };
        proof::fill(db.session().client(), &before, &fill, &[]).await?;
        let keep: BTreeMap<QualifiedName, Vec<String>> = before
            .tables
            .iter()
            .map(|(t, tb)| (t.clone(), tb.columns.keys().cloned().collect()))
            .collect();
        let sums = column_sums(db.session().client(), &keep).await?;
        let mut refusals = Vec::new();
        let run = |which: &str, steps: Vec<crate::scratch::ChainStep>| ChainMigration {
            id: format!("{}-{which}", m.meta.id),
            steps,
        };
        if let Err(e) = db.replay(&[run("up", up.clone())]).await {
            refusals.push(format!("{name}'s hand-written up fails on scratch: {e}"));
            return Ok::<_, Error>(Err(refusals));
        }
        let after = db.read().await?;
        // Rows of the columns the up kept, read before anything else
        // writes.
        let kept: BTreeMap<QualifiedName, Vec<String>> = keep
            .iter()
            .filter_map(|(t, cols)| {
                let now = after.tables.get(t)?;
                let cols: Vec<String> = cols
                    .iter()
                    .filter(|c| now.columns.contains_key(*c))
                    .cloned()
                    .collect();
                Some((t.clone(), cols))
            })
            .collect();
        let sums_up = column_sums(db.session().client(), &kept).await?;
        let changed = sums_up.iter().any(|(k, s)| sums.get(k) != Some(s));
        let fill_after = Fill {
            enums: Fill::enums_of(&after),
            labels: BTreeMap::new(),
            rules: Vec::new(),
            changes: BTreeMap::new(),
        };
        if let Err(e) = proof::write_after(db.session().client(), &after, &fill_after).await {
            refusals.push(format!("{name}: {e}"));
        }
        if let Err(e) = db.replay(&[run("down", down.clone())]).await {
            refusals.push(format!("{name}'s hand-written down fails on scratch: {e}"));
            return Ok(Err(refusals));
        }
        let back = db.read().await?;
        refusals.extend(
            unreturned(&back, &before)
                .into_iter()
                .map(|r| format!("{name}: {r}")),
        );
        if let Err(e) = db.replay(&[run("again", up.clone())]).await {
            refusals.push(format!(
                "{name}'s hand-written up fails on scratch the second time, after its down: {e}"
            ));
            return Ok(Err(refusals));
        }
        if db.read().await?.fingerprint() != after.fingerprint() {
            refusals.push(format!(
                "{name}'s hand-written up run a second time, after its down, gives another \
                 fingerprint"
            ));
        }
        if !refusals.is_empty() {
            return Ok(Err(refusals));
        }
        let effect = |from: &Schema, to: &Schema, sql: &str, extra: bool| {
            let mut e = crate::diff(from, to)
                .iter()
                .map(Op::data_effect)
                .max()
                .unwrap_or(DataEffect::None);
            if extra || writes_rows(sql) {
                e = e.max(DataEffect::Lossy);
            }
            e.as_str().to_owned()
        };
        let mut meta = m.meta.clone();
        meta.pg_major = version.parse::<u32>().unwrap_or(0) / 10000;
        meta.schema_before = before.fingerprint();
        meta.schema_after = after.fingerprint();
        meta.objects = after.objects();
        meta.data_effect = effect(&before, &after, &m.up, changed);
        meta.down_data_effect = effect(&after, &before, &m.down, false);
        meta.checksum = files::checksum(&m.up, &m.down, &meta);
        Ok(Ok(meta))
    }
    .await;
    let dropped = db.drop().await;
    let proven = proven?;
    dropped?;
    Ok(proven)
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
            objects: before.objects(),
            checksum: String::new(),
            decisions: Vec::new(),
            data_effect: DataEffect::None.as_str().to_owned(),
            down_data_effect: DataEffect::None.as_str().to_owned(),
            hand_written: true,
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
    let decided = decided?;
    dropped?;
    let up_plan = decided.plan;
    let backfill = decided.backfill;
    let mut out = Outcome::new(Status::Planned);
    out.folder = folder.clone();
    if up_plan.steps.is_empty() {
        // Nothing to run, but what the diff has no op for still differs
        // (R-0590, S32-2), such as an enum's added label.
        let left = unreached(&before, &models);
        out.status = if left.is_empty() {
            Status::NoChanges
        } else {
            Status::Refused
        };
        out.refusals = left;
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
    let (mut refusals, after) = proven?;
    dropped?;
    // What the down can't put back of a dropped table or column (S32-3).
    refusals.extend(decided.refused);

    // R-0594: lint passes, or each finding is accepted.
    refusals.extend(lint_refusals(
        config,
        manifest,
        &models,
        &up_plan,
        &decided.lossy,
    ));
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
            let answer = a.clone()?;
            // A list's lines are kept with an accepted list alone, so a
            // later preflight leaves out only what was accepted (R-1095).
            let lines = if d.refusing.contains(&answer) {
                Vec::new()
            } else {
                d.lines.clone()
            };
            Some(Recorded {
                id: d.id.clone(),
                kind: d.kind.clone(),
                direction: d.direction.as_str().to_owned(),
                answer,
                lines,
            })
        })
        .collect();
    decisions.sort();
    decisions.dedup();
    let (schema_after, objects) = match &after {
        Some(s) => (s.fingerprint(), s.objects()),
        None => (String::new(), Vec::new()),
    };
    let mut meta = Meta {
        format: files::FORMAT,
        id,
        parent,
        phase: None,
        pg_major: major,
        schema_before: before_fp,
        schema_after,
        objects,
        checksum: String::new(),
        decisions,
        data_effect: data_effect(&up_plan).as_str().to_owned(),
        down_data_effect: data_effect(&down_plan).as_str().to_owned(),
        hand_written: false,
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

/// What [`decide`] gives.
struct Decided {
    /// The plan the answers give.
    plan: Plan,
    /// The tables whose rows a backfill decision keeps out of the proof.
    backfill: Vec<QualifiedName>,
    /// What the down can't put back of a dropped table or column (S32-3).
    refused: Vec<String>,
    /// The object of each lossy decision, by the op's name.
    lossy: Vec<(&'static str, Object)>,
}

/// The decisions R-0587 makes of the diff from `before` to `models`, on
/// database A at the chain's state, and the plan their answers give, with
/// the tables whose rows a backfill decision keeps out of the proof. A
/// dropped table's or column's triggers, policies, rules, statistics,
/// grants and the rest are read there, for the down to put back (S32-3).
#[allow(clippy::too_many_arguments, reason = "one run's inputs, passed once")]
async fn decide(
    a: &mut crate::scratch::ScratchDb,
    before: &Schema,
    models: &Schema,
    manifest: &Manifest,
    id: &str,
    options: &mut Options,
    book: &mut Book,
) -> Result<Decided> {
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
    let mut refused = Vec::new();
    let mut lossy = Vec::new();
    for op in &diffed {
        // What a dropped table or column holds beyond its definition, which
        // its drop takes with it: dropped first by an op whose inverse makes
        // it again after the down makes the table or column again (S32-3).
        let held = match op.kind() {
            OpKind::DropTable { name, .. } => Some((name.clone(), None)),
            OpKind::DropColumn { table, name, .. } => Some((table.clone(), Some(name.clone()))),
            _ => None,
        };
        if let Some((table, column)) = held {
            let found =
                crate::attached::read(a.session().client(), &table, column.as_deref()).await?;
            refused.extend(found.refused);
            if !found.items.is_empty() {
                ops.push(Op::new(OpKind::Attached {
                    table,
                    column,
                    items: found.items,
                    restores: false,
                }));
            }
        }
        if op.data_effect() == DataEffect::Lossy
            && let Some((object, loses)) = lossy_object(op)
        {
            lossy.push((op.name(), object.clone()));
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
    Ok(Decided {
        plan: plan(ops),
        backfill,
        refused,
        lossy,
    })
}

/// The pending migration's plan, as `makemigrations` would plan it, for
/// `mgr lint` (R-0594, R-0619): the chain replayed into a database of its
/// own on `scratch`, the renames a field's or model's `was` answers made,
/// with the names they carry, and the diff to the models. A rename no
/// `was` answers is left open, so it plans as the diff has it, a drop and
/// an add. The chain's schema, the models' and the plan. The caller awaits
/// [`Scratch::finish`] after it.
pub async fn pending(
    scratch: &Scratch,
    manifest: &Manifest,
    replay: &[ChainMigration],
) -> Result<(Schema, Schema, Plan)> {
    let mut a = scratch.create().await?;
    let planned = async {
        a.replay(replay).await?;
        let before = a.read().await?;
        let models = scratch.models_schema(manifest).await?;
        let mut options = Options::default();
        let mut book = Book::default();
        let decided = decide(
            &mut a,
            &before,
            &models,
            manifest,
            "pending",
            &mut options,
            &mut book,
        )
        .await?;
        Ok::<_, Error>((before, models, decided.plan))
    }
    .await;
    let dropped = a.drop().await;
    let planned = planned?;
    dropped?;
    Ok(planned)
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
/// `refuse`, it refuses ([`Book::refused`]); open, the run stops with exit
/// code `3`. An op is matched to its decision by its name and the object
/// the decision is about, `lossy`.
fn lint_refusals(
    config: &Config,
    manifest: &Manifest,
    models: &Schema,
    up: &Plan,
    lossy: &[(&'static str, Object)],
) -> Vec<String> {
    let mut findings = lint::models(&manifest.models);
    findings.extend(lint::schema(models));
    findings.extend(lint::statements(up.ops()));
    let (kept, _) = lint::accept(findings, &config.lint.accept);
    let accepted_loss: BTreeSet<String> = up
        .ops()
        .filter(|op| {
            lossy_object(op).is_some_and(|(object, _)| {
                lossy
                    .iter()
                    .any(|(name, o)| *name == op.name() && *o == object)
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

/// What each `drop_attached` op of `up` is about, read on `db` now: what
/// the down must put back.
async fn held(
    db: &crate::scratch::ScratchDb,
    up: &Plan,
) -> Result<Vec<(QualifiedName, Option<String>, Vec<crate::ops::AttachedItem>)>> {
    let mut out = Vec::new();
    for op in up.ops() {
        if let OpKind::Attached {
            table,
            column,
            restores: false,
            ..
        } = op.kind()
        {
            let found =
                crate::attached::read(db.session().client(), table, column.as_deref()).await?;
            out.push((table.clone(), column.clone(), found.items));
        }
    }
    Ok(out)
}

/// The five-part proof on `db`, a fresh database: the refusals it found,
/// and the schema after the up, when it got that far.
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
) -> Result<(Vec<String>, Option<Schema>)> {
    db.replay(replay).await?;
    let mut refusals = Vec::new();
    // What a dropped table or column holds beyond the IR, which the down
    // must put back (S32-3).
    let attached_before = held(db, up).await?;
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
        return Ok((refusals, None));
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
            return Ok((refusals, None));
        }
    }
    let after = db.read().await?;
    refusals.extend(unreached(&after, models));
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
        return Ok((refusals, Some(after)));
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
            return Ok((refusals, Some(after)));
        }
    }
    let back = db.read().await?;
    refusals.extend(unreturned(&back, before));
    // What the IR doesn't hold of a dropped table or column, put back as it
    // was (S32-3).
    for ((table, column, was), (_, _, now)) in attached_before.iter().zip(held(db, up).await?) {
        if *was != now {
            let on = column
                .as_ref()
                .map_or(table.to_string(), |c| format!("{table}.{c}"));
            let kinds: BTreeSet<&str> = was
                .iter()
                .filter(|i| !now.contains(i))
                .chain(now.iter().filter(|i| !was.contains(i)))
                .map(|i| i.kind.as_str())
                .collect();
            refusals.push(format!(
                "the down doesn't put back what {on} held exactly: its {} differ after up and \
                 down; drop them in an earlier migration of your own, written with \
                 makemigrations --empty, and run makemigrations again",
                kinds.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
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
            return Ok((refusals, Some(after)));
        }
    }
    let again = db.read().await?.fingerprint();
    if again != after_fp {
        refusals
            .push("the up run a second time, after the down, gives another fingerprint".to_owned());
    }
    Ok((refusals, Some(after)))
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
    /// A `rebase-chain` that stopped part way is finished, and the chain
    /// doesn't fork.
    Finished,
    /// The chain no longer forks.
    Moved {
        /// The later branch now follows the other: each moved migration's
        /// folder before and after.
        moved: Vec<(PathBuf, PathBuf)>,
        /// Each folder removed as a second copy of one migration, the same
        /// change made on two branches, with the folder kept (S32-5).
        removed: Vec<(PathBuf, PathBuf)>,
    },
    /// The chain can't be fixed this way, and nothing changed: why, and how
    /// to go on.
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
/// decisions stay.
///
/// The same change made on two branches is one migration in two folders,
/// with one id (S32-5): when their files match, the folder that sorts last
/// is removed, and when they don't, it's refused, saying to keep one.
///
/// Every target is worked out and checked first, and the new folders are
/// written through [`files::rebase`], all or none, so a refusal or an
/// error changes nothing, and a stop part way is finished by the next run,
/// which [`files::finish_rebase`] does first (S32-6). When a moved
/// migration's up or down fails after the other branch, nothing is
/// changed, and it's refused: then delete that branch's migrations and run
/// `makemigrations` again.
pub async fn rebase_chain(scratch: &Scratch, dir: &Path) -> Result<Rebased> {
    let finished = files::finish_rebase(dir)?;
    let all = files::read_all(dir)?;
    if let Some(m) = all.iter().find(|m| m.edited) {
        return Ok(Rebased::Refused(format!(
            "{} was written by makemigrations --empty and edited since, so it isn't proven, and \
             rebasing would write its checksum again; nothing was changed: put its files back \
             as they were, rebase, then edit it again and run makemigrations",
            m.dir.display()
        )));
    }
    let twins = files::twins(&all);
    if let Some(t) = twins.iter().find(|t| !t.same) {
        return Ok(Rebased::Refused(format!(
            "{}; nothing was changed",
            t.message()
        )));
    }
    let removed: Vec<(PathBuf, PathBuf)> = twins
        .iter()
        .map(|t| (t.other.clone(), t.kept.clone()))
        .collect();
    let found: Vec<Migration> = all
        .into_iter()
        .filter(|m| !removed.iter().any(|(r, _)| *r == m.dir))
        .collect();
    let remove_moves = |removed: &[(PathBuf, PathBuf)]| -> Vec<files::Moving> {
        removed
            .iter()
            .map(|(r, _)| files::Moving {
                from: r.clone(),
                to: r.clone(),
                up: String::new(),
                down: String::new(),
                meta: found[0].meta.clone(),
                remove: true,
            })
            .collect()
    };
    let Some(fork) = files::fork(&found)? else {
        if removed.is_empty() {
            // Read it whole, so a broken chain is still named.
            files::read_chain(dir)?;
            return Ok(if finished {
                Rebased::Finished
            } else {
                Rebased::NotDiverged
            });
        }
        files::rebase(dir, &remove_moves(&removed))?;
        files::read_chain(dir)?;
        return Ok(Rebased::Moved {
            moved: Vec::new(),
            removed,
        });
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
    // Where each moved migration goes: checked before anything is written,
    // against every folder that stays where it is.
    let moving: Vec<&Path> = order[first_moved..]
        .iter()
        .map(|m| m.dir.as_path())
        .collect();
    let mut targets = Vec::new();
    for (n, m) in order[first_moved..].iter().enumerate() {
        let name = m
            .dir
            .file_name()
            .and_then(|f| f.to_str())
            .and_then(|f| f.split_once('_'))
            .map_or("migration", |(_, rest)| rest)
            .to_owned();
        let target = dir.join(files::folder_name(first_moved + n + 1, &name));
        if target.exists() && !moving.contains(&target.as_path()) {
            return Ok(Rebased::Refused(format!(
                "{} would move to {}, which another migration's folder already is; nothing was \
                 changed: rename that folder (the number is cosmetic) and run rebase-chain again",
                m.dir.display(),
                target.display()
            )));
        }
        targets.push(target);
    }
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
                let after = db.read().await?;
                let fp = after.fingerprint();
                prints.push((
                    std::mem::replace(&mut before, fp.clone()),
                    fp,
                    after.objects(),
                ));
            }
        }
        // Each moved down, last first, returns to its schema_before.
        for (m, (before, _, _)) in order[first_moved..].iter().zip(&prints).rev() {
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
    let mut moves = remove_moves(&removed);
    let mut out = Vec::new();
    for ((m, (before, after, objects)), target) in
        order[first_moved..].iter_mut().zip(prints).zip(targets)
    {
        m.meta.schema_before = before;
        m.meta.schema_after = after;
        m.meta.objects = objects;
        m.meta.checksum = files::checksum(&m.up, &m.down, &m.meta);
        moves.push(files::Moving {
            from: m.dir.clone(),
            to: target.clone(),
            up: m.up.clone(),
            down: m.down.clone(),
            meta: m.meta.clone(),
            remove: false,
        });
        out.push((m.dir.clone(), target));
    }
    files::rebase(dir, &moves)?;
    Ok(Rebased::Moved {
        moved: out,
        removed,
    })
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

        // The model's names for the table: a name is carried only to one of
        // them (S32-1).
        let decl = |names: &[&str]| -> Vec<(String, String)> {
            names
                .iter()
                .map(|n| ((*n).to_owned(), String::new()))
                .collect()
        };
        let none: &[(String, String)] = &[];
        let new_names = decl(&["__UNQ_new_p__", "__IDX_new_c_btree__", "__UNQ_new_b__"]);
        assert_eq!(
            morm_named(
                "__UNQ_old_p__",
                &table,
                &["p"],
                None,
                "UNIQUE (p)",
                &new_names
            )
            .as_deref(),
            Some("__UNQ_new_p__")
        );
        // Not one the model declares: left alone.
        assert_eq!(
            morm_named("__UNQ_old_p__", &table, &["p"], None, "UNIQUE (p)", none),
            None
        );
        assert_eq!(
            morm_named(
                "__IDX_old_c_btree__",
                &table,
                &["c"],
                Some("btree"),
                "",
                &new_names
            )
            .as_deref(),
            Some("__IDX_new_c_btree__")
        );
        assert_eq!(
            morm_named(
                "old_h_by_hand",
                &table,
                &["h"],
                None,
                "CHECK (h > 0)",
                &new_names
            ),
            None
        );
        assert_eq!(
            morm_named("__FK_other_o__", &table, &["o"], None, "", &new_names),
            None
        );
        // A column's rename, with the object on its new name in database A.
        let t_names = decl(&[
            "__UNQ_t_b__",
            "__IDX_t_b_btree__",
            "__FK_t_b__",
            "__CHK_t_b__",
        ]);
        for (name, method, want) in [
            ("__UNQ_t_a__", None, "__UNQ_t_b__"),
            ("__IDX_t_a_btree__", Some("btree"), "__IDX_t_b_btree__"),
            ("__FK_t_a__", None, "__FK_t_b__"),
            ("__CHK_t_a__", None, "__CHK_t_b__"),
        ] {
            assert_eq!(
                morm_named(name, &column, &["b"], method, "", &t_names).as_deref(),
                Some(want)
            );
        }
        assert_eq!(
            morm_named("__UNQ_old_a__", &both, &["b"], None, "", &new_names).as_deref(),
            Some("__UNQ_new_b__")
        );
        // A check named after a renamed column, but on another column: its
        // name is the check's own, so it stays (S32-1), even where the
        // model declares that name.
        assert_eq!(
            morm_named("__CHK_t_a__", &column, &["amount"], None, "", &t_names),
            None
        );
        // Several columns: the column's rename leaves the name as it is.
        let two = moves("t", "t", &[("a", "b")], &["a", "c"]);
        assert_eq!(
            morm_named(
                "__UNQ_t_a_c__",
                &two,
                &["b", "c"],
                None,
                "",
                &decl(&["__UNQ_t_b_c__"])
            ),
            None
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
        assert!(found[0].contains("Thing.id uses uuidv7()"), "{found:?}");
        assert!(found[0].contains("needs Postgres 18"), "{found:?}");
        assert!(feature_refusals(&manifest, 18).is_empty());
    }

    // S32-10: each entry of the table is found in its own probe, and not in
    // a string, a quoted name, a comment or an older form.
    // covers: R-0602
    #[test]
    fn every_feature_is_found_in_its_probe_and_nowhere_else() {
        for f in FEATURES {
            assert!(
                features(f.probe).contains(&f),
                "{} isn't found in {:?}",
                f.name,
                f.probe
            );
        }
        for sql in [
            "'casefold(x)' || \"uuidv7\"",
            "-- casefold(x)\n/* IS JSON */ 1",
            "$q$ casefold(x) $q$",
            "E'it\\'s casefold(x)'",
            "random()",
            "1.5e-3 + 10",
            "period > 0",
            "json_object('{a,1}')",
        ] {
            assert!(features(sql).is_empty(), "{sql}: {:?}", features(sql));
        }
        assert_eq!(
            features("CHECK (a IS JSON) NOT ENFORCED")
                .iter()
                .map(|f| f.needs)
                .collect::<Vec<_>>(),
            [16, 18]
        );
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
