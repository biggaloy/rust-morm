//! Which of the proof's made-up rows are left out because a constraint the
//! migration adds refuses them (R-0593, step 32's review 3, S32-36), and
//! which refusals are a trigger's doing, and fail the proof (its check 4,
//! S32-42).
//!
//! The rows are made up from a table of values per type, so a new `CHECK
//! (price >= 0)` meets a row priced `-1.5` that no one wrote. Such a row
//! says nothing about the migration, and would stop an ordinary change for
//! good. So when the up, or the update of the rows after it, fails on a
//! constraint ([`Ground::blame`]), the constraint is looked up in the
//! catalog before the up and after one run with no rows. One the chain had
//! already is the migration's own mistake, and its refusal stays. For one
//! the migration adds, `NOT VALID` or not, the rows it refuses are found by
//! running the up on copies of the chain's database, adding the table's
//! rows one at a time.
//!
//! **A row is left out only when the constraint refuses the row itself.**
//! Where the database has a trigger or a rule someone wrote, each row found
//! is tried again on a copy where those are off: one that passes there was
//! broken by what a trigger made of it, or wrote for it, and the refusal
//! stays. A row that needs a trigger to go in at all is put in with it, and
//! counts as refused itself when the trigger left the constraint's columns
//! as they were made up. The rows written after the up are told apart the
//! same way ([`triggers_break`]), so an `INSERT` trigger is found as an
//! `UPDATE` one is.
//!
//! A table that loses a column the constraint its down fails on reads, or
//! whose `NOT NULL` it fails on, gets no rows at all ([`Ground::undone`]),
//! until step 38's `down_fill`. What was left out, and what that leaves
//! unproven, is told ([`MadeUp::notes`]).

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::Client;
use tokio_postgres::error::DbError;

use crate::error::{Error, Result};
use crate::proof::{self, Row};
use crate::schema::{QualifiedName, Schema};
use crate::scratch::{ChainMigration, ChainStep, Scratch, ScratchDb, Template};

/// A constraint or a unique index.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    oid: u32,
    definition: String,
    /// The columns it reads, by number.
    columns: BTreeSet<i16>,
    /// The table a foreign key references, and the columns there.
    references: Option<(u32, BTreeSet<i16>)>,
}

/// The constraints a database's tables have, by OID, which says whether a
/// renamed table or constraint is the same one.
#[derive(Clone, Debug, Default)]
struct Constraints {
    tables: BTreeMap<QualifiedName, u32>,
    /// By table and name.
    rules: BTreeMap<(u32, String), Rule>,
    /// Each column's number, and whether it's `NOT NULL`, by table and name.
    columns: BTreeMap<(u32, String), (i16, bool)>,
    /// Each constraint of a domain some table's column has, by the domain
    /// and its own name, empty for `NOT NULL`.
    domains: BTreeSet<(QualifiedName, String)>,
}

impl Constraints {
    async fn read(client: &Client) -> Result<Constraints> {
        client
            .batch_execute("BEGIN READ ONLY; SET LOCAL search_path = pg_catalog")
            .await?;
        let read = Self::read_in(client).await;
        let end = client.batch_execute("COMMIT").await;
        let read = read?;
        end?;
        Ok(read)
    }

    async fn read_in(client: &Client) -> Result<Constraints> {
        let mut out = Constraints::default();
        for r in client
            .query(
                "SELECT n.nspname::text, c.relname::text, c.oid FROM pg_class c \
                 JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r', 'p', 'm') AND n.nspname !~ '^pg_' \
                 AND n.nspname <> 'information_schema'",
                &[],
            )
            .await?
        {
            let (schema, name): (String, String) = (r.get(0), r.get(1));
            out.tables
                .insert(QualifiedName::new(schema, name), r.get(2));
        }
        for r in client
            .query(
                // An index's columns, those its expressions and condition
                // read among them, are the ones it depends on.
                "SELECT x.indrelid, c.relname::text, c.oid, pg_get_indexdef(c.oid), \
                 ARRAY(SELECT d.refobjsubid::int2 FROM pg_depend d \
                 WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid \
                 AND d.refclassid = 'pg_class'::regclass AND d.refobjid = x.indrelid \
                 AND d.refobjsubid > 0), 0::oid, '{}'::int2[] \
                 FROM pg_index x JOIN pg_class c ON c.oid = x.indexrelid \
                 WHERE x.indisunique AND NOT EXISTS (SELECT 1 FROM pg_constraint k \
                 WHERE k.conindid = c.oid AND k.conrelid = x.indrelid) \
                 UNION ALL SELECT k.conrelid, k.conname::text, k.oid, \
                 pg_get_constraintdef(k.oid), COALESCE(k.conkey, '{}') || \
                 ARRAY(SELECT d.refobjsubid::int2 FROM pg_depend d \
                 WHERE k.contype = 'x' AND d.classid = 'pg_class'::regclass \
                 AND d.objid = k.conindid AND d.refclassid = 'pg_class'::regclass \
                 AND d.refobjid = k.conrelid AND d.refobjsubid > 0), \
                 k.confrelid, COALESCE(k.confkey, '{}') \
                 FROM pg_constraint k WHERE k.conrelid <> 0",
                &[],
            )
            .await?
        {
            let of = |i: usize| -> BTreeSet<i16> {
                let numbers: Vec<i16> = r.get(i);
                numbers.into_iter().filter(|n| *n > 0).collect()
            };
            let references: u32 = r.get(5);
            out.rules.insert(
                (r.get(0), r.get(1)),
                Rule {
                    oid: r.get(2),
                    definition: r.get(3),
                    columns: of(4),
                    references: (references != 0).then(|| (references, of(6))),
                },
            );
        }
        for r in client
            .query(
                "SELECT a.attrelid, a.attname::text, a.attnum, a.attnotnull \
                 FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
                 WHERE c.relkind IN ('r', 'p') AND a.attnum > 0 AND NOT a.attisdropped",
                &[],
            )
            .await?
        {
            out.columns
                .insert((r.get(0), r.get(1)), (r.get(2), r.get(3)));
        }
        for r in client
            .query(
                "SELECT n.nspname::text, t.typname::text, k.name FROM pg_type t \
                 JOIN pg_namespace n ON n.oid = t.typnamespace, LATERAL (\
                 SELECT conname::text AS name FROM pg_constraint WHERE contypid = t.oid \
                 UNION ALL SELECT '' WHERE t.typnotnull) k \
                 WHERE t.typtype = 'd' AND EXISTS (SELECT 1 FROM pg_attribute a \
                 JOIN pg_class c ON c.oid = a.attrelid WHERE a.atttypid = t.oid \
                 AND c.relkind IN ('r', 'p') AND NOT a.attisdropped)",
                &[],
            )
            .await?
        {
            let (schema, name): (String, String) = (r.get(0), r.get(1));
            out.domains
                .insert((QualifiedName::new(schema, name), r.get(2)));
        }
        Ok(out)
    }

    /// The name of the table `oid`.
    fn name(&self, oid: u32) -> Option<&QualifiedName> {
        self.tables.iter().find(|(_, o)| **o == oid).map(|(n, _)| n)
    }

    /// The columns of `table` that `self` has and `after` doesn't, by
    /// number.
    fn lost(&self, after: &Constraints, table: u32) -> BTreeMap<i16, String> {
        let kept: BTreeSet<i16> = after
            .columns
            .iter()
            .filter(|((t, _), _)| *t == table)
            .map(|(_, (n, _))| *n)
            .collect();
        self.columns
            .iter()
            .filter(|((t, _), (n, _))| *t == table && !kept.contains(n))
            .map(|((_, c), (n, _))| (*n, c.clone()))
            .collect()
    }
}

/// The triggers and rules someone wrote on a database's tables that fire on
/// a plain session's writes, less those of an extension's own tables.
#[derive(Clone, Debug, Default)]
struct Triggers {
    /// What turns each off, and each on again as it was.
    off: Vec<String>,
    on: Vec<String>,
    /// Their names, by the table a write to which fires them: a
    /// partition's by the tables it's a partition of too.
    tables: BTreeMap<QualifiedName, BTreeSet<String>>,
    /// Each with its definition and its function's body, to tell a changed
    /// one from the one that was there.
    bodies: BTreeSet<String>,
}

impl Triggers {
    async fn read(client: &Client) -> Result<Triggers> {
        let mut out = Triggers::default();
        for r in client
            .query(
                "WITH own AS (SELECT c.oid, pg_catalog.format('%I.%I', n.nspname, c.relname) \
                 AS name FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r', 'p') AND n.nspname !~ '^pg_' \
                 AND n.nspname <> 'information_schema' \
                 AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_depend d \
                 WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                 AND d.objid = c.oid AND d.deptype = 'e')), \
                 each AS (SELECT t.tgrelid AS rel, 'TRIGGER ' AS what, t.tgname::text AS name, \
                 t.tgenabled AS state, pg_catalog.pg_get_triggerdef(t.oid) || ' ' || \
                 pg_catalog.md5(pg_catalog.concat_ws(' ', p.prosrc, p.probin, \
                 p.prosqlbody::text, p.proconfig::text)) AS body \
                 FROM pg_catalog.pg_trigger t JOIN pg_catalog.pg_proc p ON p.oid = t.tgfoid \
                 WHERE NOT t.tgisinternal \
                 UNION ALL SELECT r.ev_class, 'RULE ', r.rulename::text, r.ev_enabled, \
                 pg_catalog.pg_get_ruledef(r.oid) FROM pg_catalog.pg_rewrite r \
                 WHERE r.rulename <> '_RETURN') \
                 SELECT own.name, e.what, pg_catalog.quote_ident(e.name), e.state = 'A', e.body, \
                 ARRAY(SELECT n.nspname::text FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.oid = own.oid OR c.oid IN (SELECT \
                 pg_catalog.pg_partition_ancestors(own.oid)) ORDER BY c.oid), \
                 ARRAY(SELECT c.relname::text FROM pg_catalog.pg_class c \
                 WHERE c.oid = own.oid OR c.oid IN (SELECT \
                 pg_catalog.pg_partition_ancestors(own.oid)) ORDER BY c.oid) \
                 FROM each e JOIN own ON own.oid = e.rel WHERE e.state IN ('O', 'A') \
                 ORDER BY 1, 2, 3",
                &[],
            )
            .await?
        {
            let (table, what, name): (String, String, String) = (r.get(0), r.get(1), r.get(2));
            let always = if r.get(3) { "ALWAYS " } else { "" };
            out.off
                .push(format!("ALTER TABLE ONLY {table} DISABLE {what}{name}"));
            out.on.push(format!(
                "ALTER TABLE ONLY {table} ENABLE {always}{what}{name}"
            ));
            out.bodies
                .insert(format!("{table} {name} {}", r.get::<_, String>(4)));
            let (schemas, names): (Vec<String>, Vec<String>) = (r.get(5), r.get(6));
            for (s, n) in schemas.into_iter().zip(names) {
                out.tables
                    .entry(QualifiedName::new(s, n))
                    .or_default()
                    .insert(name.clone());
            }
        }
        Ok(out)
    }

    /// Turns every one of `client`'s database off, for good.
    async fn silence(client: &Client) -> Result<Triggers> {
        let all = Triggers::read(client).await?;
        if !all.off.is_empty() {
            client.batch_execute(&all.off.join("; ")).await?;
        }
        Ok(all)
    }

    /// Those a write to `table` fires, as a message names them.
    fn on(&self, table: &QualifiedName) -> String {
        match self.tables.get(table) {
            Some(names) if names.len() == 1 => {
                let name = names.first().map_or("", String::as_str);
                format!("the trigger or rule {name} on {table}")
            }
            Some(names) => {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                format!("the triggers or rules on {table} ({})", names.join(", "))
            }
            None => "a trigger or a rule".to_owned(),
        }
    }
}

/// What a database's tables refuse and what fires on them: read before the
/// up and after it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Guards {
    constraints: Constraints,
    triggers: Triggers,
}

impl Guards {
    pub(crate) async fn read(client: &Client) -> Result<Guards> {
        Ok(Guards {
            constraints: Constraints::read(client).await?,
            triggers: Triggers::read(client).await?,
        })
    }
}

/// A constraint that refused something.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Refusal {
    /// The table it's on, when the server named one.
    table: Option<u32>,
    /// What it is, as a message names it.
    what: String,
    /// The columns of `table` it reads, by number; none when that isn't
    /// known.
    columns: BTreeSet<i16>,
    /// Whether the migration adds it: not one the chain's schema had
    /// already, under the same name or another.
    added: bool,
}

/// The constraint `e` is about, of `before`, the chain's, or `after`, what
/// the up leaves. An error that names no constraint either has isn't one,
/// such as a trigger's own.
fn refusal(e: &DbError, before: &Constraints, after: &Constraints) -> Option<Refusal> {
    if !proof::integrity(Some(e.code())) {
        return None;
    }
    let schema = e.schema().unwrap_or_default();
    let by = |added: bool| if added { "the migration adds to" } else { "of" };
    if let Some(table) = e.table() {
        let name = QualifiedName::new(schema, table);
        let oid = after.tables.get(&name).or_else(|| before.tables.get(&name));
        let oid = *oid?;
        if let Some(c) = e.constraint() {
            let key = (oid, c.to_owned());
            let (b, a) = (before.rules.get(&key), after.rules.get(&key));
            let added = match (b, a) {
                (None, None) => return None,
                (Some(_), None) => false,
                (b, Some(a)) => {
                    !before.rules.values().any(|r| r.oid == a.oid)
                        && b.is_none_or(|b| b.definition != a.definition)
                }
            };
            return Some(Refusal {
                table: Some(oid),
                what: format!("the constraint {c} {} {name}", by(added)),
                columns: a.or(b).map(|r| r.columns.clone()).unwrap_or_default(),
                added,
            });
        }
        if let Some(c) = e.column() {
            let key = (oid, c.to_owned());
            let (number, _) = after
                .columns
                .get(&key)
                .or_else(|| before.columns.get(&key))?;
            let columns = BTreeSet::from([*number]);
            if *e.code() != tokio_postgres::error::SqlState::NOT_NULL_VIOLATION {
                return Some(Refusal {
                    table: Some(oid),
                    what: format!(
                        "the check the migration adds to the domain of {name}'s column {c}"
                    ),
                    columns,
                    added: true,
                });
            }
            let added = !before
                .columns
                .iter()
                .any(|((t, _), (m, not_null))| *t == oid && m == number && *not_null);
            return Some(Refusal {
                table: Some(oid),
                what: format!("the NOT NULL {} {name}.{c}", by(added)),
                columns,
                added,
            });
        }
        // A partition's bound, over the rows of the table it's given.
        return Some(Refusal {
            table: Some(oid),
            what: format!("the partition bound the migration gives {name}"),
            columns: BTreeSet::new(),
            added: true,
        });
    }
    let domain = QualifiedName::new(schema, e.datatype()?);
    let rule = e.constraint().unwrap_or_default();
    let key = (domain.clone(), rule.to_owned());
    let added = !before.domains.contains(&key);
    if added && !after.domains.contains(&key) {
        return None;
    }
    let gives = if added {
        ", which the migration gives a column"
    } else {
        ""
    };
    Some(Refusal {
        table: None,
        what: if rule.is_empty() {
            format!("the NOT NULL of {domain}{gives}")
        } else {
            format!("the constraint {rule} of {domain}{gives}")
        },
        columns: BTreeSet::new(),
        added,
    })
}

/// [`refusal`], when it's of a constraint the migration adds.
fn added(e: &DbError, before: &Constraints, after: &Constraints) -> Option<Refusal> {
    refusal(e, before, after).filter(|r| r.added)
}

/// How to go on from a constraint that refuses what a trigger made of a
/// row, or wrote for it, and not the row.
fn trigger_breaks(what: &str, triggers: &str) -> String {
    format!(
        "{what} takes the row itself, and refuses what {triggers} makes of it or writes for it, so \
         a write like it fails on every database the migration runs on: change the trigger's \
         function so the constraint takes what it writes; or, if it's there to refuse such a \
         write, have it raise an error of its own, or make the constraint in one migration and \
         the trigger in the next"
    )
}

/// What the rows written after the up show of the triggers and rules on
/// `client`'s database, `wrote`, where `was` is the chain's and `now` the
/// up's: each row a constraint refused is put in again beside the others
/// with every trigger and rule off, in a transaction that's taken back. One
/// that goes in then is refused for what a trigger made of it, or wrote for
/// it. When the migration adds the constraint, or no row of a table that
/// took some goes in any more, that's a refusal, the first list; otherwise,
/// where the migration changes a trigger, a note, the second. The rows made
/// up for the constraint's own table are kept out, so a trigger's write
/// never meets one of them.
pub(crate) async fn triggers_break(
    client: &Client,
    was: &Guards,
    now: &Guards,
    wrote: &proof::Wrote,
    made: &MadeUp,
) -> Result<(Vec<String>, Vec<String>)> {
    let (mut refusals, mut notes) = (Vec::new(), Vec::new());
    // By the rows' table and the constraint's own.
    let mut groups: BTreeMap<_, Vec<(usize, Refusal, &DbError)>> = BTreeMap::new();
    for (i, e) in &wrote.refused {
        let table = &wrote.rows[*i].table;
        if !now.triggers.tables.contains_key(table) {
            continue;
        }
        if let Some(r) = refusal(e, &was.constraints, &now.constraints) {
            let on = r.table.and_then(|t| now.constraints.name(t));
            groups.entry((table, on)).or_default().push((*i, r, e));
        }
    }
    for ((table, on), tried) in groups {
        client
            .batch_execute("BEGIN; SET CONSTRAINTS ALL IMMEDIATE")
            .await?;
        let found = async {
            for i in &wrote.went {
                let row = &wrote.rows[*i];
                if row.table <= *table && (on == Some(table) || on != Some(&row.table)) {
                    proof::in_savepoint(client, &row.sql).await?;
                }
            }
            let mut found: BTreeMap<String, (&DbError, bool, usize)> = BTreeMap::new();
            for (i, r, e) in &tried {
                let sql = &wrote.rows[*i].sql;
                let again = proof::in_savepoint(client, sql).await?;
                let same = again.as_ref().and_then(|e| e.as_db_error()).is_some_and(|e| {
                    refusal(e, &was.constraints, &now.constraints).as_ref() == Some(r)
                });
                if !same {
                    continue;
                }
                client.batch_execute("SAVEPOINT morm_silent").await?;
                client
                    .batch_execute(&now.triggers.off.join("; "))
                    .await?;
                let silent = proof::in_savepoint(client, sql).await?;
                client
                    .batch_execute(
                        "ROLLBACK TO SAVEPOINT morm_silent; RELEASE SAVEPOINT morm_silent",
                    )
                    .await?;
                if silent.is_none() {
                    found
                        .entry(r.what.clone())
                        .or_insert((*e, r.added, 0))
                        .2 += 1;
                }
            }
            Ok::<_, Error>(found)
        }
        .await;
        let end = client.batch_execute("ROLLBACK").await;
        let found = found?;
        end?;
        let went = |t: &QualifiedName| wrote.went.iter().any(|i| wrote.rows[*i].table == *t);
        // Whether the chain's table took a row, under the name it had.
        let took = || {
            let oid = now.constraints.tables.get(table);
            let old = oid.and_then(|o| was.constraints.name(*o));
            old.is_none_or(|old| made.last.iter().any(|i| made.rows()[*i].table == *old))
        };
        for (what, (e, added, n)) in found {
            let triggers = now.triggers.on(table);
            if added || !went(table) && took() {
                refusals.push(format!(
                    "inserting a row into {table} after the up failed: {}; {}",
                    error_text(e),
                    trigger_breaks(&what, &triggers)
                ));
            } else if now.triggers.bodies != was.triggers.bodies {
                notes.push(format!(
                    "{n} of the rows made up for {table} after the up go in without {triggers} and \
                     are refused with it, by {what}: once this migration has run, a write like \
                     them fails, so check that it should"
                ));
            }
        }
    }
    Ok((refusals, notes))
}

/// The server's message with its detail.
fn error_text(e: &DbError) -> String {
    match e.detail() {
        Some(d) => format!("{}: {} ({d})", e.severity(), e.message()),
        None => format!("{}: {}", e.severity(), e.message()),
    }
}

/// The proof's made-up rows, and which of them are left out.
#[derive(Clone, Debug, Default)]
pub(crate) struct MadeUp {
    /// Every row, in the order they go in.
    rows: Option<Vec<Row>>,
    /// The places of the rows that went in the first time, before any was
    /// left out, and the last time.
    first: Option<BTreeSet<usize>>,
    last: BTreeSet<usize>,
    /// Each row a constraint the migration adds refuses, with what it is.
    refused: BTreeMap<usize, String>,
    /// Each table that gets no rows, with the columns its down can't give
    /// their values back.
    emptied: BTreeMap<QualifiedName, Vec<String>>,
}

impl MadeUp {
    /// Puts the rows that aren't left out in on `client`, whose schema is
    /// `schema`; the first time, it makes them.
    pub(crate) async fn put_in(
        &mut self,
        client: &Client,
        schema: &Schema,
        fill: &proof::Fill<'_>,
        skip: &[QualifiedName],
    ) {
        let rows = match self.rows.take() {
            Some(rows) => rows,
            None => proof::rows(client, schema, fill, skip).await,
        };
        let went = proof::insert(client, &rows, |i| {
            !self.refused.contains_key(&i) && !self.emptied.contains_key(&rows[i].table)
        })
        .await;
        self.first.get_or_insert_with(|| went.clone());
        self.last = went;
        self.rows = Some(rows);
    }

    fn rows(&self) -> &[Row] {
        self.rows.as_deref().unwrap_or_default()
    }

    /// What was left out of the proof, by table, each saying what that
    /// leaves unproven.
    pub(crate) fn notes(&self) -> Vec<String> {
        let Some(first) = &self.first else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (table, columns) in &self.emptied {
            out.push(format!(
                "no rows made up for {table}, since the down makes {} again with no value its \
                 constraints take: a rollback fails on a database where {table} holds a row, and \
                 nothing about its rows or its triggers was proven",
                columns.join(", ")
            ));
        }
        let of = |table: &QualifiedName, places: &BTreeSet<usize>| {
            places
                .iter()
                .filter(|i| self.rows()[**i].table == *table)
                .count()
        };
        let tables: BTreeSet<&QualifiedName> = self.rows().iter().map(|r| &r.table).collect();
        for table in tables {
            if self.emptied.contains_key(table) {
                continue;
            }
            let (had, left) = (of(table, first), of(table, &self.last));
            let refused: Vec<&String> = self
                .refused
                .iter()
                .filter(|(i, _)| self.rows()[**i].table == *table)
                .map(|(_, what)| what)
                .collect();
            let whats: BTreeSet<&str> = refused.iter().map(|w| w.as_str()).collect();
            if !refused.is_empty() {
                let whats: Vec<&str> = whats.into_iter().collect();
                out.push(format!(
                    "{} of the {had} rows made up for {table} left out of the proof, refused by \
                     {}: on a database where {table} holds such rows, this migration fails, or, \
                     where the constraint is NOT VALID, a later write to one of them does, so \
                     look for them first{}",
                    refused.len(),
                    whats.join(" and by "),
                    none_left(table, left)
                ));
            }
            let others = had.saturating_sub(left + refused.len());
            if others > 0 {
                out.push(format!(
                    "{others} of the {had} rows made up for {table} left out of the proof, since \
                     they reference rows that were{}",
                    none_left(table, left)
                ));
            }
        }
        out
    }
}

fn none_left(table: &QualifiedName, left: usize) -> String {
    if left > 0 {
        return String::new();
    }
    format!("; none is left, so nothing about {table}'s rows or its triggers was proven")
}

/// The database a proof starts from: the chain replayed, and, once a round
/// has to start again, a copy of it kept for the next ones.
pub(crate) struct Ground<'a> {
    scratch: &'a Scratch,
    chain: &'a [ChainMigration],
    /// The migration's up, and its down when that's written by hand: it
    /// may change the rows, which the up's second run then meets.
    up: &'a [ChainStep],
    down: Option<&'a [ChainStep]>,
    template: Option<Template>,
    /// The constraints before the up and after it, and the schema after
    /// it, read with no row in any table; `None` inside once the up is
    /// known to fail with none.
    known: Option<Option<(Constraints, Constraints, Schema)>>,
}

impl<'a> Ground<'a> {
    pub(crate) fn new(
        scratch: &'a Scratch,
        chain: &'a [ChainMigration],
        up: &'a [ChainStep],
        down: Option<&'a [ChainStep]>,
    ) -> Ground<'a> {
        Ground {
            scratch,
            chain,
            up,
            down,
            template: None,
            known: None,
        }
    }

    /// A database with the chain replayed, and no rows.
    pub(crate) async fn start(&self) -> Result<ScratchDb> {
        if let Some(t) = &self.template {
            return self.scratch.copy(t).await;
        }
        let mut db = self.scratch.create().await?;
        match db.replay(self.chain).await {
            Ok(()) => Ok(db),
            Err(e) => {
                let _ = db.drop().await;
                Err(e)
            }
        }
    }

    /// Drops the copy it keeps.
    pub(crate) async fn drop(self) -> Result<()> {
        match self.template {
            Some(t) => t.drop().await,
            None => Ok(()),
        }
    }

    /// Runs `steps` on `db`: the server's error, when one fails.
    async fn run(db: &mut ScratchDb, steps: &[ChainStep]) -> Result<Option<Box<DbError>>> {
        let migration = ChainMigration {
            id: "made-up-rows".to_owned(),
            steps: steps.to_vec(),
        };
        match db.replay(&[migration]).await {
            Ok(()) => Ok(None),
            Err(Error::Replay { source, .. }) => match source.as_db_error() {
                Some(e) => Ok(Some(Box::new(e.clone()))),
                None => Err(Error::Postgres(source)),
            },
            Err(e) => Err(e),
        }
    }

    /// The constraints before and after the up, as [`Ground::known`] says.
    async fn constraints(&mut self) -> Result<Option<&(Constraints, Constraints, Schema)>> {
        if self.template.is_none() {
            self.template = Some(self.start().await?.into_template().await);
        }
        if self.known.is_none() {
            let mut db = self.start().await?;
            let read = async {
                let before = Constraints::read(db.session().client()).await?;
                if Self::run(&mut db, self.up).await?.is_some() {
                    return Ok(None);
                }
                let after = Constraints::read(db.session().client()).await?;
                Ok::<_, Error>(Some((before, after, db.read().await?)))
            }
            .await;
            let dropped = db.drop().await;
            self.known = Some(read?);
            dropped?;
        }
        Ok(self.known.as_ref().and_then(Option::as_ref))
    }

    /// Whether `e`, which the up or the update after it failed with, is a
    /// constraint the migration adds refusing made-up rows; then they're
    /// left out of `made`, and the proof can start again.
    pub(crate) async fn blame(&mut self, made: &mut MadeUp, e: &DbError) -> Result<bool> {
        if !proof::integrity(Some(e.code())) {
            return Ok(false);
        }
        let Some((before, after, schema)) = self.constraints().await?.cloned() else {
            return Ok(false);
        };
        let Some(rule) = added(e, &before, &after) else {
            return Ok(false);
        };
        let rows = made.rows().to_vec();
        let mut found = Vec::new();
        {
            let refuses = async |keep: &BTreeSet<usize>| -> Result<Option<Added>> {
                let e = self.attempt(&rows, keep, &schema).await?;
                Ok(e.and_then(|e| added(&e, &before, &after)))
            };
            let all = made.last.clone();
            // The table whose rows it refuses: the one the server named, or
            // the last one that has to go for the rest to pass, since an up
            // may copy rows into the table the constraint is on.
            let without = |tables: &[&QualifiedName]| -> BTreeSet<usize> {
                all.iter()
                    .filter(|i| !tables.contains(&&rows[**i].table))
                    .copied()
                    .collect()
            };
            let named = before
                .tables
                .iter()
                .find(|(_, oid)| Some(**oid) == rule.table)
                .map(|(n, _)| n);
            let mut base = None;
            if let Some(t) = named {
                let rest = without(&[t]);
                if rest.len() < all.len() && refuses(&rest).await?.as_ref() != Some(&rule) {
                    base = Some((t, rest));
                }
            }
            if base.is_none() {
                let tables: BTreeSet<&QualifiedName> =
                    all.iter().map(|i| &rows[*i].table).collect();
                let mut gone = Vec::new();
                for t in tables {
                    gone.push(t);
                    let rest = without(&gone);
                    if refuses(&rest).await?.as_ref() != Some(&rule) {
                        base = Some((t, rest));
                        break;
                    }
                }
            }
            // No made-up row is behind it: the up's own statement is.
            let Some((table, mut keep)) = base else {
                return Ok(false);
            };
            for i in all.iter().filter(|i| rows[**i].table == *table) {
                keep.insert(*i);
                let why = refuses(&keep).await?;
                if let Some(why) = why
                    && (why == rule || why.table.is_some() && why.table == rule.table)
                {
                    keep.remove(i);
                    found.push((*i, why.what));
                }
            }
        }
        let progress = !found.is_empty();
        made.refused.extend(found);
        Ok(progress)
    }

    /// What refuses the rows in `keep` on a copy of the chain's database, if
    /// anything does: the up, an update after it, or the up's second run.
    async fn attempt(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        after: &Schema,
    ) -> Result<Option<Box<DbError>>> {
        let mut db = self.start().await?;
        let failed = async {
            proof::insert(db.session().client(), rows, |i| keep.contains(&i)).await;
            let failed = Self::run(&mut db, self.up).await?;
            if failed.is_some() {
                return Ok::<_, Error>(failed);
            }
            if let Err(e) = proof::update_all(db.session().client(), after).await {
                return Ok(e.as_db_error().map(|e| Box::new(e.clone())));
            }
            match self.down {
                Some(down) if Self::run(&mut db, down).await?.is_none() => {
                    Self::run(&mut db, self.up).await
                }
                _ => Ok(None),
            }
        }
        .await;
        let dropped = db.drop().await;
        let failed = failed?;
        dropped?;
        Ok(failed)
    }

    /// Whether `e`, which the down failed with, is a constraint refusing
    /// the rows of a table the up drops a column of: the down has no value
    /// to give them, so the table gets no rows, and the proof can start
    /// again.
    pub(crate) async fn lost(&mut self, made: &mut MadeUp, e: &DbError) -> Result<bool> {
        if !proof::integrity(Some(e.code())) {
            return Ok(false);
        }
        let Some((before, after, _)) = self.constraints().await? else {
            return Ok(false);
        };
        let name = QualifiedName::new(
            e.schema().unwrap_or_default(),
            e.table().unwrap_or_default(),
        );
        let Some(oid) = before.tables.get(&name).or_else(|| after.tables.get(&name)) else {
            return Ok(false);
        };
        let columns = before.lost(after, *oid);
        let Some(table) = before
            .tables
            .iter()
            .find(|(_, o)| *o == oid)
            .map(|(n, _)| n.clone())
        else {
            return Ok(false);
        };
        if columns.is_empty() || made.emptied.contains_key(&table) {
            return Ok(false);
        }
        made.emptied.insert(table, columns);
        Ok(true)
    }
}
