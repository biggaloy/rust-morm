//! Decisions (R-0587): every rename, lossy change and missing backfill,
//! and whatever an op declares of its own ([`Declared`], through
//! [`Op::with_decision`](crate::Op::with_decision)), is a question with an
//! ID, evidence and options, answered interactively, by `--decide ID=OPT`
//! or by a file, before a migration is written.
//!
//! A decision about a database object gets an ID that holds across a rerun
//! (R-1095): `<migration id>/<kind>/<signature>/<hash>`, the hash the first
//! 16 hex digits of the SHA-256 of the object's source. Every catalog read
//! here runs with `search_path` set to `pg_catalog`, so the text is the same
//! whatever the session sets: a function reads `app.sf(app.ty,integer)` in
//! every session. `makemigrations` and the preflight of `migrate`,
//! `rollback` and `rehearse` build it with [`resolve`], so an object
//! accepted on scratch matches on the live database.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use tokio_postgres::Client;

use crate::error::{Error, Result};
use crate::schema::QualifiedName;

/// Which way of a migration a decision is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    /// The up.
    Up,
    /// The down.
    Down,
    /// Both: it's asked in each, and recorded for each.
    Both,
}

impl Direction {
    /// `up`, `down` or `both`.
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Up => "up",
            Direction::Down => "down",
            Direction::Both => "both",
        }
    }
}

/// A database object a decision is about, found in the catalog by its
/// names (R-1095).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Object {
    /// A function or procedure: its schema, name and argument types, as
    /// `regprocedure` reads them, such as `app.ty, integer`. Its signature
    /// is its `regprocedure` text, and its source `prosrc`, or
    /// `pg_get_function_sqlbody` for a `BEGIN ATOMIC` or `RETURN` body.
    Function {
        /// The schema.
        schema: String,
        /// The name.
        name: String,
        /// The argument types, comma-separated.
        arguments: String,
    },
    /// A view or a materialized view: `regclass`, `pg_get_viewdef`.
    View(QualifiedName),
    /// A column's default: its table's `regclass` and the column's name,
    /// `pg_get_expr`.
    Default {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
    },
    /// A table's CHECK constraint: its table's `regclass` and its name,
    /// `pg_get_constraintdef`.
    Check {
        /// The table.
        table: QualifiedName,
        /// The constraint.
        name: String,
    },
    /// A domain's CHECK constraint: the domain's `regtype` and its name,
    /// `pg_get_constraintdef`.
    DomainCheck {
        /// The domain.
        domain: QualifiedName,
        /// The constraint.
        name: String,
    },
    /// A table: `pg_identify_object`'s identity; its partition key or
    /// bound, `pg_get_partkeydef` or `pg_get_expr`, where it has one, or
    /// else its signature alone.
    Table(QualifiedName),
    /// A column: `pg_identify_object`'s identity, its signature alone.
    Column {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
    },
    /// A column the migration adds, so not yet in the catalog: its table's
    /// identity and its quoted name, its signature alone.
    NewColumn {
        /// The table.
        table: QualifiedName,
        /// The column.
        column: String,
    },
    /// An index: identity, `pg_get_indexdef`.
    Index(QualifiedName),
    /// A trigger: identity, `pg_get_triggerdef`.
    Trigger {
        /// The table.
        table: QualifiedName,
        /// The trigger.
        name: String,
    },
    /// Any other constraint on a table: identity, `pg_get_constraintdef`.
    Constraint {
        /// The table.
        table: QualifiedName,
        /// The constraint.
        name: String,
    },
    /// A rule on a table or view: identity, `pg_get_ruledef`.
    Rule {
        /// The table or view.
        table: QualifiedName,
        /// The rule.
        name: String,
    },
    /// An extended statistics object, by its schema and name: identity,
    /// `pg_get_statisticsobjdef`.
    Statistics(QualifiedName),
    /// Several objects: the signature `list`, and a hash over the sorted
    /// lines `<signature> <hash>`, one per object.
    List(Vec<Object>),
}

/// A decision an op declares of its own (R-0587), which
/// `makemigrations` reads on scratch and asks like its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    /// Its kind, as the ID names it, such as `enum-value`: no `/`.
    pub kind: Cow<'static, str>,
    /// What it's about.
    pub object: Object,
    /// Which way it's asked.
    pub direction: Direction,
    /// The question, for a person.
    pub question: Cow<'static, str>,
    /// The evidence, as name and value.
    pub evidence: Vec<(Cow<'static, str>, String)>,
    /// The options, each one word with no `=`.
    pub options: Vec<Cow<'static, str>>,
    /// Those of [`Declared::options`] that refuse: answered with one, the
    /// run stops with exit code `2`, since the guard holds.
    pub refusing: Vec<Cow<'static, str>>,
}

/// A decision with its ID, as `makemigrations` asks it and `meta.json`
/// records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// `<migration id>/<kind>/<signature>/<hash>`.
    pub id: String,
    /// Its kind.
    pub kind: String,
    /// The way it's about: [`Direction::Up`] or [`Direction::Down`].
    pub direction: Direction,
    /// The question.
    pub question: String,
    /// The evidence, as name and value.
    pub evidence: Vec<(String, String)>,
    /// The options.
    pub options: Vec<String>,
    /// The options that refuse.
    pub refusing: Vec<String>,
    /// For a list, its sorted lines `<signature> <hash>`, which
    /// `meta.json` keeps with an accepted list, so a later preflight can
    /// leave out what's already accepted; empty otherwise.
    pub lines: Vec<String>,
}

impl Decision {
    /// A decision of `kind` about what `resolved` read, in `migration`.
    pub fn new(migration: &str, kind: &str, resolved: Resolved, direction: Direction) -> Self {
        Decision {
            id: format!(
                "{migration}/{kind}/{}/{}",
                resolved.signature, resolved.hash
            ),
            kind: kind.to_owned(),
            direction,
            question: String::new(),
            evidence: Vec::new(),
            options: Vec::new(),
            refusing: Vec::new(),
            lines: resolved.lines,
        }
    }

    /// The decision `declared` describes, about what `resolved` read.
    pub fn declared(
        migration: &str,
        declared: &Declared,
        resolved: Resolved,
        dir: Direction,
    ) -> Self {
        let mut d = Decision::new(migration, &declared.kind, resolved, dir);
        d.question = declared.question.to_string();
        d.evidence = declared
            .evidence
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        d.options = declared.options.iter().map(|o| o.to_string()).collect();
        d.refusing = declared.refusing.iter().map(|o| o.to_string()).collect();
        d
    }

    /// Its ID quoted for a POSIX shell, as morm prints it, since a name can
    /// hold a space, an `=` or a quote: pasted before `=OPT` after
    /// `--decide`, it's one argument.
    pub fn quoted_id(&self) -> String {
        shell_quote(&self.id)
    }

    /// The text that asks it: the ID, quoted, the question, the evidence
    /// and the options.
    pub fn describe(&self) -> String {
        let mut out = format!(
            "decision {} ({}, {}): {}\n",
            self.quoted_id(),
            self.kind,
            self.direction.as_str(),
            self.question
        );
        for (k, v) in &self.evidence {
            let _ = writeln!(out, "  {k}: {v}");
        }
        let _ = writeln!(out, "  options: {}", self.options.join(", "));
        let _ = write!(out, "  answer with --decide {}=<option>", self.quoted_id());
        out
    }
}

/// `text` in single quotes for a POSIX shell, each `'` written `'\''`.
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// What [`resolve`] read for an object: its signature, its hash and, for
/// a list, its lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The object's signature, or `list`.
    pub signature: String,
    /// The first 16 hex digits of the SHA-256 of its source, or of its
    /// signature when it has none; for a list, of its lines.
    pub hash: String,
    /// For a list, the sorted lines `<signature> <hash>`.
    pub lines: Vec<String>,
}

/// The first 16 hex digits of the SHA-256 of `text`.
pub fn hash16(text: &str) -> String {
    let digest = morm_core::names::sha256(text.as_bytes());
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Reads `object`'s signature and source on `client`, with `search_path`
/// set to `pg_catalog` for the read alone, in a transaction of its own, and
/// gives its signature and hash (R-1095). An object that isn't there is
/// [`Error::Decision`].
///
/// It runs `BEGIN READ ONLY` and `COMMIT` on `client`, so it must not be
/// called inside a transaction the caller holds open there, which the
/// `COMMIT` would end: inside one, as `migrate`'s preflight may be, use
/// [`resolve_in_transaction`] (S32-14).
pub async fn resolve(client: &Client, object: &Object) -> Result<Resolved> {
    client
        .batch_execute("BEGIN READ ONLY; SET LOCAL search_path = pg_catalog")
        .await?;
    let read = resolve_in(client, object).await;
    let end = client.batch_execute("COMMIT").await;
    let resolved = read?;
    end?;
    Ok(resolved)
}

/// [`resolve`] inside a transaction the caller holds open on `client`: it
/// sets `search_path` to `pg_catalog` for the read through a savepoint,
/// released after, so the caller's own `search_path` is back when it
/// returns and its transaction stays open.
pub async fn resolve_in_transaction(client: &Client, object: &Object) -> Result<Resolved> {
    let before: String = client
        .query_one("SELECT pg_catalog.current_setting('search_path')", &[])
        .await?
        .get(0);
    client
        .batch_execute("SAVEPOINT morm_resolve; SET LOCAL search_path = pg_catalog")
        .await?;
    let read = resolve_in(client, object).await;
    let undo = match &read {
        Ok(_) => client
            .execute(
                "SELECT pg_catalog.set_config('search_path', $1, true)",
                &[&before],
            )
            .await
            .map(|_| ()),
        Err(_) => {
            client
                .batch_execute("ROLLBACK TO SAVEPOINT morm_resolve")
                .await
        }
    };
    let end = client.batch_execute("RELEASE SAVEPOINT morm_resolve").await;
    let resolved = read?;
    undo?;
    end?;
    Ok(resolved)
}

async fn resolve_in(client: &Client, object: &Object) -> Result<Resolved> {
    if let Object::List(objects) = object {
        let mut lines = Vec::with_capacity(objects.len());
        for o in objects {
            let r = Box::pin(resolve_in(client, o)).await?;
            lines.push(format!("{} {}", r.signature, r.hash));
        }
        lines.sort();
        lines.dedup();
        return Ok(Resolved {
            signature: "list".to_owned(),
            hash: hash16(&lines.join("\n")),
            lines,
        });
    }
    const REL: &str = "pg_catalog.to_regclass(pg_catalog.format('%I.%I', $1::text, $2::text))";
    let (sql, params): (String, Vec<&str>) = match object {
        Object::Function {
            schema,
            name,
            arguments,
        } => (
            "SELECT p.oid::pg_catalog.regprocedure::text, CASE WHEN p.prosqlbody IS NOT NULL \
             THEN pg_catalog.pg_get_function_sqlbody(p.oid) ELSE p.prosrc END \
             FROM pg_catalog.pg_proc p WHERE p.oid = pg_catalog.to_regprocedure(\
             pg_catalog.format('%I.%I(%s)', $1::text, $2::text, $3::text))"
                .to_owned(),
            vec![schema, name, arguments],
        ),
        Object::View(v) => (
            format!(
                "SELECT c.oid::pg_catalog.regclass::text, pg_catalog.pg_get_viewdef(c.oid) \
                 FROM pg_catalog.pg_class c WHERE c.oid = {REL} AND c.relkind IN ('v', 'm')"
            ),
            vec![&v.schema, &v.name],
        ),
        Object::Default { table, column } => (
            format!(
                "SELECT c.oid::pg_catalog.regclass::text || '.' || \
                 pg_catalog.quote_ident(a.attname), pg_catalog.pg_get_expr(d.adbin, d.adrelid) \
                 FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_attribute a ON a.attrelid = c.oid \
                 JOIN pg_catalog.pg_attrdef d ON d.adrelid = c.oid AND d.adnum = a.attnum \
                 WHERE c.oid = {REL} AND a.attname = $3::text AND NOT a.attisdropped"
            ),
            vec![&table.schema, &table.name, column],
        ),
        Object::Check { table, name } => (
            format!(
                "SELECT c.conrelid::pg_catalog.regclass::text || '.' || \
                 pg_catalog.quote_ident(c.conname), pg_catalog.pg_get_constraintdef(c.oid) \
                 FROM pg_catalog.pg_constraint c \
                 WHERE c.conrelid = {REL} AND c.conname = $3::text AND c.contype = 'c'"
            ),
            vec![&table.schema, &table.name, name],
        ),
        Object::DomainCheck { domain, name } => (
            "SELECT c.contypid::pg_catalog.regtype::text || '.' || \
             pg_catalog.quote_ident(c.conname), pg_catalog.pg_get_constraintdef(c.oid) \
             FROM pg_catalog.pg_constraint c WHERE c.contypid = \
             pg_catalog.to_regtype(pg_catalog.format('%I.%I', $1::text, $2::text)) \
             AND c.conname = $3::text"
                .to_owned(),
            vec![&domain.schema, &domain.name, name],
        ),
        Object::Table(t) => (
            format!(
                "SELECT (pg_catalog.pg_identify_object('pg_catalog.pg_class'::pg_catalog.regclass, \
                 c.oid, 0)).identity, COALESCE(pg_catalog.pg_get_partkeydef(c.oid), \
                 pg_catalog.pg_get_expr(c.relpartbound, c.oid)) \
                 FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
            ),
            vec![&t.schema, &t.name],
        ),
        Object::Column { table, column } => (
            format!(
                "SELECT (pg_catalog.pg_identify_object('pg_catalog.pg_class'::pg_catalog.regclass, \
                 a.attrelid, a.attnum)).identity, NULL::text \
                 FROM pg_catalog.pg_attribute a \
                 WHERE a.attrelid = {REL} AND a.attname = $3::text AND NOT a.attisdropped"
            ),
            vec![&table.schema, &table.name, column],
        ),
        Object::NewColumn { table, column } => (
            format!(
                "SELECT (pg_catalog.pg_identify_object('pg_catalog.pg_class'::pg_catalog.regclass, \
                 c.oid, 0)).identity || '.' || pg_catalog.quote_ident($3::text), NULL::text \
                 FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
            ),
            vec![&table.schema, &table.name, column],
        ),
        Object::Index(i) => (
            format!(
                "SELECT (pg_catalog.pg_identify_object('pg_catalog.pg_class'::pg_catalog.regclass, \
                 c.oid, 0)).identity, pg_catalog.pg_get_indexdef(c.oid) \
                 FROM pg_catalog.pg_class c WHERE c.oid = {REL} AND c.relkind IN ('i', 'I')"
            ),
            vec![&i.schema, &i.name],
        ),
        Object::Trigger { table, name } => (
            format!(
                "SELECT (pg_catalog.pg_identify_object(\
                 'pg_catalog.pg_trigger'::pg_catalog.regclass, t.oid, 0)).identity, \
                 pg_catalog.pg_get_triggerdef(t.oid) FROM pg_catalog.pg_trigger t \
                 WHERE t.tgrelid = {REL} AND t.tgname = $3::text"
            ),
            vec![&table.schema, &table.name, name],
        ),
        Object::Constraint { table, name } => (
            format!(
                "SELECT (pg_catalog.pg_identify_object(\
                 'pg_catalog.pg_constraint'::pg_catalog.regclass, c.oid, 0)).identity, \
                 pg_catalog.pg_get_constraintdef(c.oid) FROM pg_catalog.pg_constraint c \
                 WHERE c.conrelid = {REL} AND c.conname = $3::text"
            ),
            vec![&table.schema, &table.name, name],
        ),
        Object::Rule { table, name } => (
            format!(
                "SELECT (pg_catalog.pg_identify_object(\
                 'pg_catalog.pg_rewrite'::pg_catalog.regclass, r.oid, 0)).identity, \
                 pg_catalog.pg_get_ruledef(r.oid) FROM pg_catalog.pg_rewrite r \
                 WHERE r.ev_class = {REL} AND r.rulename = $3::text"
            ),
            vec![&table.schema, &table.name, name],
        ),
        Object::Statistics(s) => (
            "SELECT (pg_catalog.pg_identify_object(\
             'pg_catalog.pg_statistic_ext'::pg_catalog.regclass, x.oid, 0)).identity, \
             pg_catalog.pg_get_statisticsobjdef(x.oid) FROM pg_catalog.pg_statistic_ext x \
             JOIN pg_catalog.pg_namespace n ON n.oid = x.stxnamespace \
             WHERE n.nspname = $1::text AND x.stxname = $2::text"
                .to_owned(),
            vec![&s.schema, &s.name],
        ),
        Object::List(_) => unreachable!("handled above"),
    };
    let params: Vec<&(dyn tokio_postgres::types::ToSql + Sync)> = params
        .iter()
        .map(|p| p as &(dyn tokio_postgres::types::ToSql + Sync))
        .collect();
    let Some(row) = client.query_opt(sql.as_str(), &params).await? else {
        return Err(Error::Decision {
            message: format!("the object {object:?} a decision is about isn't in the catalog")
                .into(),
        });
    };
    let signature: String = row.get(0);
    let source: Option<String> = row.get(1);
    Ok(Resolved {
        hash: hash16(source.as_deref().unwrap_or(&signature)),
        signature,
        lines: Vec::new(),
    })
}

/// The answers given to a run: `--decide ID=OPT`, each once, and a
/// decisions file's lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    given: BTreeMap<String, String>,
}

impl Answers {
    /// No answers.
    pub fn new() -> Self {
        Answers::default()
    }

    /// Adds `ID=OPT`, split at the last `=`, since a name can hold one and
    /// an option can't. The same ID answered two ways is refused.
    pub fn add(&mut self, text: &str) -> Result<(), String> {
        let (id, option) = split_answer(text)?;
        match self.given.get(id) {
            Some(o) if o != option => Err(format!(
                "the decision {} is answered both {o} and {option}",
                shell_quote(id)
            )),
            _ => {
                self.given.insert(id.to_owned(), option.to_owned());
                Ok(())
            }
        }
    }

    /// Adds a decisions file's answers: one `ID=OPT` per line, the ID as
    /// morm prints it unquoted; blank lines and lines starting with `#`
    /// are skipped.
    pub fn add_file(&mut self, text: &str) -> Result<(), String> {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            self.add(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        }
        Ok(())
    }

    /// Records `option` for `id`, as a prompt's answer.
    pub fn insert(&mut self, id: &str, option: &str) {
        self.given.insert(id.to_owned(), option.to_owned());
    }

    /// The answer for `id`.
    pub fn get(&self, id: &str) -> Option<&str> {
        self.given.get(id).map(String::as_str)
    }

    /// Every ID answered.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.given.keys().map(String::as_str)
    }
}

/// `ID=OPT` split at its last `=`.
pub fn split_answer(text: &str) -> Result<(&str, &str), String> {
    match text.rsplit_once('=') {
        Some((id, option)) if !id.is_empty() && !option.is_empty() => Ok((id, option)),
        _ => Err(format!(
            "{text:?} isn't an answer: give ID=OPTION, the ID as morm printed it"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-1095
    #[test]
    fn an_answer_splits_at_the_last_equals_and_ids_are_quoted_for_the_shell() {
        assert_eq!(
            split_answer("m/test/public.\"a =b\"(integer)/0123=accept"),
            Ok(("m/test/public.\"a =b\"(integer)/0123", "accept"))
        );
        assert!(split_answer("noequals").is_err());
        assert!(split_answer("id=").is_err());
        assert_eq!(shell_quote("a b'c"), "'a b'\\''c'");
        let mut a = Answers::new();
        a.add("x=1").unwrap();
        a.add("x=1").unwrap();
        assert!(a.add("x=2").unwrap_err().contains("both 1 and 2"));
        a.add_file("# note\n\ny = z=keep\r\n").unwrap();
        assert_eq!(a.get("y = z"), Some("keep"));
        assert!(a.add_file("bad\n").unwrap_err().starts_with("line 1"));
    }

    // covers: R-1095
    #[test]
    fn the_hash_is_the_first_16_hex_digits_of_the_sha256() {
        // SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223...
        assert_eq!(hash16("abc"), "ba7816bf8f01cfea");
    }
}
