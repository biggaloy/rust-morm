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
//! same way ([`Ground::writes`]), so an `INSERT` trigger is found as an
//! `UPDATE` one is.
//!
//! A table that loses a column the constraint its down fails on reads, or
//! whose `NOT NULL` it fails on, gets no rows at all ([`Ground::undone`]),
//! until step 38's `down_fill`. What was left out, and what that leaves
//! unproven, is told ([`MadeUp::notes`]).

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::Client;
use tokio_postgres::error::{DbError, SqlState};

use crate::error::{Error, Result};
use crate::features::Token;
use crate::proof::{self, Row};
use crate::schema::{QualifiedName, Schema};
use crate::scratch::{ChainMigration, ChainStep, Scratch, ScratchDb, StepKind, Template};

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
    /// Whether one is checked, or may be, only when its transaction ends.
    deferrable: bool,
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
        let mut out = Constraints {
            deferrable: client
                .query_one(
                    "SELECT EXISTS (SELECT 1 FROM pg_constraint WHERE condeferrable)",
                    &[],
                )
                .await?
                .get(0),
            ..Constraints::default()
        };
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
struct Guards {
    constraints: Constraints,
    triggers: Triggers,
}

impl Guards {
    async fn read(client: &Client) -> Result<Guards> {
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
            if *e.code() != SqlState::NOT_NULL_VIOLATION {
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

/// What the rows `wrote` put in after the up show of the triggers and rules
/// on `client`'s database, where `was` is the chain's and `now` the up's:
/// each row a constraint refused is put in again beside the others with
/// every trigger and rule off, in a transaction that's taken back. One that
/// goes in then is refused for what a trigger made of it, or wrote for it.
/// When the migration adds the constraint, or no row of a table that took
/// some goes in any more, that's a refusal, the first list; otherwise, where
/// the migration changes a trigger, a note, the second.
async fn triggers_break(
    client: &Client,
    was: &Guards,
    now: &Guards,
    wrote: &proof::Wrote,
    made: &MadeUp,
) -> Result<(Vec<String>, Vec<String>)> {
    let (mut refusals, mut notes) = (Vec::new(), Vec::new());
    // By the rows' table and the constraint's own.
    let mut groups: BTreeMap<_, Vec<Tried<'_>>> = BTreeMap::new();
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
        // First with no row made up for the constraint's own table in, so a
        // trigger's write never meets one of them, and then, for a row that
        // needs one there, with them.
        let apart = on.filter(|on| *on != table);
        let (mut broken, rest) = broken(client, was, now, wrote, table, apart, &tried).await?;
        if !rest.is_empty() {
            let (more, _) = self::broken(client, was, now, wrote, table, None, &rest).await?;
            broken.extend(more);
        }
        let went = |t: &QualifiedName| wrote.went.iter().any(|i| wrote.rows[*i].table == *t);
        // Whether the chain's table took a row, under the name it had.
        let took = || {
            let oid = now.constraints.tables.get(table);
            let old = oid.and_then(|o| was.constraints.name(*o));
            old.is_none_or(|old| made.last.iter().any(|i| made.rows()[*i].table == *old))
        };
        let mut by: BTreeMap<String, (&DbError, bool, usize)> = BTreeMap::new();
        for (_, r, e) in broken {
            by.entry(r.what).or_insert((e, r.added, 0)).2 += 1;
        }
        for (what, (e, added, n)) in by {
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

/// A row a constraint refused: its place, the constraint and the error.
type Tried<'e> = (usize, Refusal, &'e DbError);

/// Those of `tried`, rows of `table`, that the same constraint refuses again
/// with the rows of `wrote` beside them, but `apart`'s, and that go in with
/// every trigger and rule off; and those a foreign key refuses instead.
async fn broken<'e>(
    client: &Client,
    was: &Guards,
    now: &Guards,
    wrote: &proof::Wrote,
    table: &QualifiedName,
    apart: Option<&QualifiedName>,
    tried: &[Tried<'e>],
) -> Result<(Vec<Tried<'e>>, Vec<Tried<'e>>)> {
    client
        .batch_execute("BEGIN; SET CONSTRAINTS ALL IMMEDIATE")
        .await?;
    let found = async {
        let (mut out, mut rest) = (Vec::new(), Vec::new());
        // In the order they were put in, so a row never meets a later one.
        for (i, row) in wrote.rows.iter().enumerate() {
            let sql = &row.sql;
            let Some(t) = tried.iter().find(|t| t.0 == i) else {
                if wrote.went.contains(&i) && row.table <= *table && apart != Some(&row.table) {
                    proof::in_savepoint(client, sql).await?;
                }
                continue;
            };
            let (_, r, _) = t;
            let Some(again) = proof::in_savepoint(client, sql).await? else {
                continue;
            };
            let why = again
                .as_db_error()
                .and_then(|e| refusal(e, &was.constraints, &now.constraints));
            if why.as_ref() != Some(r) {
                if again.code() == Some(&SqlState::FOREIGN_KEY_VIOLATION) {
                    rest.push(t.clone());
                }
                continue;
            }
            client
                .batch_execute(&format!(
                    "SAVEPOINT morm_silent; {}",
                    now.triggers.off.join("; ")
                ))
                .await?;
            let silent = proof::in_savepoint(client, sql).await?;
            client
                .batch_execute("ROLLBACK TO SAVEPOINT morm_silent; RELEASE SAVEPOINT morm_silent")
                .await?;
            if silent.is_none() {
                out.push(t.clone());
            }
        }
        Ok::<_, Error>((out, rest))
    }
    .await;
    let end = client.batch_execute("ROLLBACK").await;
    let found = found?;
    end?;
    Ok(found)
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
    /// What [`Ground::writes`] found a trigger refuses by a constraint the
    /// chain had.
    writes: Vec<String>,
    /// Whether the migration is written by hand, so its own statements may
    /// give a row the value a constraint refuses.
    by_hand: bool,
}

impl MadeUp {
    pub(crate) fn new(by_hand: bool) -> MadeUp {
        MadeUp {
            by_hand,
            ..MadeUp::default()
        }
    }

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

    /// Leaves every row of `table` out, since its down can't make `columns`
    /// again; whether it wasn't so already.
    pub(crate) fn empty(&mut self, table: &QualifiedName, columns: &[String]) -> bool {
        self.emptied
            .insert(table.clone(), columns.to_vec())
            .is_none()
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
            // A row that went in only once another was left out counts as
            // one that was there (S32-45).
            let tried: BTreeSet<usize> = first
                .iter()
                .chain(&self.last)
                .chain(self.refused.keys())
                .copied()
                .collect();
            let (had, left) = (of(table, &tried), of(table, &self.last));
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
                     look for them first{}{}",
                    refused.len(),
                    whats.join(" and by "),
                    if self.by_hand {
                        "; where up.sql itself writes the value the constraint refuses, no row \
                         shows it beforehand, so check that statement instead"
                    } else {
                        ""
                    },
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
        out.extend(self.writes.iter().cloned());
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
    /// What's known of both ends of the up, read with no row in any table;
    /// `None` inside once the up is known to fail with none.
    known: Option<Option<Known>>,
    /// A copy of the chain's database whose every try runs in one
    /// transaction that's taken back, which costs far less than a copy for
    /// each (S32-48); `None` where a try can't run so.
    bench: Option<ScratchDb>,
    /// Told what a search is for before it starts.
    progress: Option<Progress>,
}

/// Told what a long step of a run is doing, one line each.
pub type Progress = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// Both ends of a migration's up, on a database with no row.
#[derive(Clone, Debug)]
struct Known {
    before: Guards,
    after: Guards,
    /// The schema after it.
    schema: Schema,
}

/// What a constraint's refusal of made-up rows comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Rows are left out for it, and the proof starts again.
    Again,
    /// The proof fails, with what caused it and how to go on, when that's
    /// known.
    Stays(Option<String>),
}

/// What a constraint the down fails on comes to ([`Ground::undone`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Undone {
    /// The down makes these columns of the table again with no value the
    /// constraint takes.
    Columns(QualifiedName, Vec<String>),
    /// A foreign key finds nothing in what the down makes again empty: what
    /// that is and how to go on.
    Key(String),
    /// Neither.
    Other,
}

/// What a try of some rows came to.
struct Tries {
    /// What refused them, if anything did.
    failed: Option<Box<DbError>>,
    /// With the triggers off, each row that went in only with its table's
    /// on, with the columns they left otherwise than it was made up.
    helped: BTreeMap<usize, BTreeSet<i16>>,
}

impl<'a> Ground<'a> {
    pub(crate) fn new(
        scratch: &'a Scratch,
        chain: &'a [ChainMigration],
        up: &'a [ChainStep],
        down: Option<&'a [ChainStep]>,
        progress: Option<Progress>,
    ) -> Ground<'a> {
        Ground {
            scratch,
            chain,
            up,
            down,
            template: None,
            known: None,
            bench: None,
            progress,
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

    /// Drops the copies it keeps.
    pub(crate) async fn drop(self) -> Result<()> {
        let bench = match self.bench {
            Some(b) => b.drop().await,
            None => Ok(()),
        };
        if let Some(t) = self.template {
            t.drop().await?;
        }
        bench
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

    /// Both ends of the up, as [`Ground::known`] says.
    async fn ends(&mut self) -> Result<Option<Known>> {
        if self.template.is_none() {
            self.template = Some(self.start().await?.into_template().await);
        }
        if self.known.is_none() {
            let mut db = self.start().await?;
            let read = async {
                let before = Guards::read(db.session().client()).await?;
                if Self::run(&mut db, self.up).await?.is_some() {
                    return Ok(None);
                }
                let after = Guards::read(db.session().client()).await?;
                let schema = db.read().await?;
                Ok::<_, Error>(Some(Known {
                    before,
                    after,
                    schema,
                }))
            }
            .await;
            let dropped = db.drop().await;
            self.known = Some(read?);
            dropped?;
        }
        Ok(self.known.clone().flatten())
    }

    /// Whether `e`, which the up or the update after it failed with, is a
    /// constraint the migration adds refusing made-up rows itself; then
    /// they're left out of `made`, and the proof can start again. Where it
    /// refuses what a trigger or a rule made of one, or wrote for it, the
    /// refusal stays, and says so (S32-42).
    pub(crate) async fn blame(&mut self, made: &mut MadeUp, e: &DbError) -> Result<Verdict> {
        const STAYS: Verdict = Verdict::Stays(None);
        if !proof::integrity(Some(e.code())) {
            return Ok(STAYS);
        }
        let Some(known) = self.ends().await? else {
            return Ok(STAYS);
        };
        let (before, after) = (&known.before.constraints, &known.after.constraints);
        let Some(mut rule) = added(e, before, after) else {
            return Ok(STAYS);
        };
        // Steps that each commit for a reason, or a constraint checked only
        // then, need a copy for every try.
        let steps = self.up.iter().chain(self.down.unwrap_or_default());
        if self.bench.is_none()
            && !before.deferrable
            && !after.deferrable
            && !steps
                .clone()
                .any(|s| s.kind == StepKind::NoTx || ends_transaction(&s.sql))
        {
            self.bench = Some(self.start().await?);
        }
        // Each constraint that refuses the rows left is taken in turn, so
        // the proof starts again once for all of them.
        let verdict = self.leave_out(made, &known, &rule).await?;
        if verdict == Verdict::Again {
            loop {
                let left = self.attempt(made.rows(), &made.last, &known, false).await?;
                let Some(next) = left.failed.and_then(|e| added(&e, before, after)) else {
                    break;
                };
                // One that stays, the proof meets again and refuses.
                if next == rule || self.leave_out(made, &known, &next).await? != Verdict::Again {
                    break;
                }
                rule = next;
            }
        }
        Ok(verdict)
    }

    /// Leaves out the rows of `made` that `rule`, a constraint the migration
    /// adds that refused one, refuses itself.
    async fn leave_out(&self, made: &mut MadeUp, known: &Known, rule: &Refusal) -> Result<Verdict> {
        const STAYS: Verdict = Verdict::Stays(None);
        let (before, after) = (&known.before.constraints, &known.after.constraints);
        if let Some(say) = &self.progress {
            say(&format!(
                "{} refuses rows the proof made up; looking for which, which runs the migration \
                 on scratch once for each row tried",
                rule.what
            ));
        }
        let rows = made.rows().to_vec();
        let refuses = async |keep: &BTreeSet<usize>| -> Result<Option<Refusal>> {
            let tried = self.attempt(&rows, keep, known, false).await?;
            Ok(tried.failed.and_then(|e| added(&e, before, after)))
        };
        let all = made.last.clone();
        // The table whose rows it refuses: the one the server named, or the
        // last one that has to go for the rest to pass, since an up may copy
        // rows into the table the constraint is on.
        let without = |tables: &[&QualifiedName]| -> BTreeSet<usize> {
            all.iter()
                .filter(|i| !tables.contains(&&rows[**i].table))
                .copied()
                .collect()
        };
        let mut base = None;
        if let Some(t) = rule.table.and_then(|t| before.name(t)) {
            let rest = without(&[t]);
            if rest.len() < all.len() && refuses(&rest).await?.as_ref() != Some(rule) {
                base = Some((t, rest));
            }
        }
        if base.is_none() {
            let tables: BTreeSet<&QualifiedName> = all.iter().map(|i| &rows[*i].table).collect();
            let mut gone = Vec::new();
            for t in tables {
                gone.push(t);
                let rest = without(&gone);
                if refuses(&rest).await?.as_ref() != Some(rule) {
                    base = Some((t, rest));
                    break;
                }
            }
        }
        // No made-up row is behind it: the up's own statement is.
        let Some((table, base)) = base else {
            return Ok(STAYS);
        };
        let mut keep = base.clone();
        let mut found = Vec::new();
        for i in all.iter().filter(|i| rows[**i].table == *table) {
            keep.insert(*i);
            if let Some(why) = refuses(&keep).await?
                && (why == *rule || why.table.is_some() && why.table == rule.table)
            {
                keep.remove(i);
                found.push((*i, why));
            }
        }
        if found.is_empty() {
            return Ok(STAYS);
        }
        if !known.before.triggers.off.is_empty() || !known.after.triggers.off.is_empty() {
            let places: Vec<usize> = found.iter().map(|(i, _)| *i).collect();
            if let Some(i) = self.broken(&rows, &keep, &places, known).await? {
                let what = found
                    .iter()
                    .find(|(f, _)| *f == i)
                    .map_or(rule.what.as_str(), |(_, why)| why.what.as_str());
                let triggers = if known.after.triggers.tables.contains_key(table) {
                    known.after.triggers.on(table)
                } else {
                    known.before.triggers.on(table)
                };
                return Ok(Verdict::Stays(Some(trigger_breaks(what, &triggers))));
            }
        }
        for (i, why) in found {
            made.last.remove(&i);
            made.refused.insert(i, why.what);
        }
        Ok(Verdict::Again)
    }

    /// The first of `found`, rows refused beside those in `keep`, that no
    /// constraint the migration adds refuses with every trigger and rule
    /// off: what one of them made of it, or wrote for it, is what's refused.
    async fn broken(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        found: &[usize],
        known: &Known,
    ) -> Result<Option<usize>> {
        let (before, after) = (&known.before.constraints, &known.after.constraints);
        let refuses = async |keep: &BTreeSet<usize>| -> Result<(Option<Refusal>, Tries)> {
            let tried = self.attempt(rows, keep, known, true).await?;
            let why = tried.failed.as_ref().and_then(|e| added(e, before, after));
            Ok((why, tried))
        };
        // The rows that pass may need a trigger to: then only those that
        // don't stay beside the row that's tried.
        let mut plain = keep.clone();
        if refuses(&plain).await?.0.is_some() {
            plain.clear();
            for i in keep {
                plain.insert(*i);
                if refuses(&plain).await?.0.is_some() {
                    plain.remove(i);
                }
            }
        }
        for i in found {
            let mut with = plain.clone();
            with.insert(*i);
            let (why, tried) = refuses(&with).await?;
            let itself = why.is_some_and(|why| match tried.helped.get(i) {
                None => true,
                Some(changed) => {
                    why.table.is_some()
                        && why.table == before.tables.get(&rows[*i].table).copied()
                        && !why.columns.is_empty()
                        && why.columns.is_disjoint(changed)
                }
            });
            if !itself {
                return Ok(Some(*i));
            }
        }
        Ok(None)
    }

    /// What refuses the rows in `keep` on a copy of the chain's database, if
    /// anything does: the up, an update after it, or the up's second run.
    /// With `silent`, every trigger and rule someone wrote is off but while
    /// the up and the down run: those they make fire then.
    async fn attempt(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        known: &Known,
        silent: bool,
    ) -> Result<Tries> {
        if !silent && let Some(tried) = self.in_place(rows, keep, known).await? {
            return Ok(tried);
        }
        let mut db = self.start().await?;
        let mut helped = BTreeMap::new();
        let failed = async {
            if silent {
                let client = db.session().client();
                let all = Triggers::silence(client).await?;
                for i in keep {
                    if client.batch_execute(&rows[*i].sql).await.is_err() && !all.off.is_empty() {
                        let changed =
                            with_triggers(client, &rows[*i], &all, &known.before.constraints)
                                .await?;
                        helped.extend(changed.map(|c| (*i, c)));
                    }
                }
            } else {
                proof::insert(db.session().client(), rows, |i| keep.contains(&i)).await;
            }
            let failed = Self::run(&mut db, self.up).await?;
            if failed.is_some() {
                return Ok::<_, Error>(failed);
            }
            if silent {
                Triggers::silence(db.session().client()).await?;
            }
            proof::past_made_up(db.session().client()).await?;
            if let Err(e) = proof::update_all(db.session().client(), &known.schema).await {
                return Ok(e.as_db_error().map(|e| Box::new(e.clone())));
            }
            match self.down {
                Some(down) if Self::run(&mut db, down).await?.is_none() => {
                    if silent {
                        Triggers::silence(db.session().client()).await?;
                    }
                    Self::run(&mut db, self.up).await
                }
                _ => Ok(None),
            }
        }
        .await;
        let dropped = db.drop().await;
        let failed = failed?;
        dropped?;
        Ok(Tries { failed, helped })
    }

    /// [`Ground::attempt`] in one transaction on the bench, or `None` when
    /// there's none, or when something other than a constraint the migration
    /// adds failed: that may be the one transaction's doing, such as a use of
    /// an enum's label before the step that adds it commits.
    async fn in_place(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        known: &Known,
    ) -> Result<Option<Tries>> {
        let Some(bench) = &self.bench else {
            return Ok(None);
        };
        let client = bench.session().client();
        client.batch_execute("BEGIN").await?;
        let run = async |steps: &[ChainStep]| -> std::result::Result<(), tokio_postgres::Error> {
            for step in steps {
                client.batch_execute(&step.sql).await?;
            }
            Ok(())
        };
        let tried = async {
            for i in keep {
                proof::in_savepoint(client, &rows[*i].sql).await?;
            }
            run(self.up).await?;
            proof::past_made_up(client).await?;
            client.batch_execute("SAVEPOINT morm_updates").await?;
            proof::updates(client, &known.schema).await?;
            client
                .batch_execute("ROLLBACK TO SAVEPOINT morm_updates")
                .await?;
            if let Some(down) = self.down {
                client.batch_execute("SAVEPOINT morm_down").await?;
                if run(down).await.is_ok() {
                    run(self.up).await?;
                }
            }
            Ok::<_, tokio_postgres::Error>(())
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        let failed = match tried {
            Ok(()) => None,
            Err(e) => match e.as_db_error() {
                Some(d)
                    if added(d, &known.before.constraints, &known.after.constraints).is_some() =>
                {
                    Some(Box::new(d.clone()))
                }
                Some(_) => return Ok(None),
                None => return Err(Error::Postgres(Box::new(e))),
            },
        };
        Ok(Some(Tries {
            failed,
            helped: BTreeMap::new(),
        }))
    }

    /// Writes rows after the up on a database that holds none made up, and
    /// tells each a constraint refuses itself from one a trigger or a rule
    /// broke it with (S32-42): the refusals. What only needs saying goes to
    /// `made`. Called where the up leaves a trigger or a rule
    /// ([`Ground::watched`]).
    pub(crate) async fn writes(
        &self,
        made: &mut MadeUp,
        fill: &proof::Fill<'_>,
    ) -> Result<Vec<String>> {
        let mut db = self.start().await?;
        let found = async {
            let was = Guards::read(db.session().client()).await?;
            if let Some(e) = Self::run(&mut db, self.up).await? {
                return Ok((
                    vec![format!(
                        "the up fails on a database with no rows: {}",
                        error_text(&e)
                    )],
                    Vec::new(),
                ));
            }
            let schema = db.read().await?;
            let client = db.session().client();
            let now = Guards::read(client).await?;
            match proof::insert_after(client, &schema, fill).await {
                Ok(wrote) => triggers_break(client, &was, &now, &wrote, made).await,
                Err(e) => Ok((vec![e.message], Vec::new())),
            }
        }
        .await;
        let dropped = db.drop().await;
        let (refusals, notes) = found?;
        dropped?;
        made.writes = notes;
        Ok(refusals)
    }

    /// Whether `client`'s database has a trigger or a rule someone wrote.
    pub(crate) async fn watched(client: &Client) -> Result<bool> {
        Ok(!Triggers::read(client).await?.off.is_empty())
    }

    /// What `e`, which the down failed with, comes from (S32-44): columns
    /// the up drops, when the constraint is on them, since the down has no
    /// value to give them; or a foreign key to a table or a column the up
    /// drops, which the down makes again empty.
    pub(crate) async fn undone(&mut self, e: &DbError) -> Result<Undone> {
        if !proof::integrity(Some(e.code())) {
            return Ok(Undone::Other);
        }
        let Some(known) = self.ends().await? else {
            return Ok(Undone::Other);
        };
        let (before, after) = (&known.before.constraints, &known.after.constraints);
        let Some(why) = refusal(e, before, after) else {
            return Ok(Undone::Other);
        };
        let Some((oid, table)) = why.table.and_then(|t| Some((t, before.name(t)?))) else {
            return Ok(Undone::Other);
        };
        let gone = |table: u32, of: &BTreeSet<i16>| -> Vec<String> {
            before
                .lost(after, table)
                .into_iter()
                .filter(|(n, _)| of.contains(n))
                .map(|(_, c)| c)
                .collect()
        };
        let columns = gone(oid, &why.columns);
        if !columns.is_empty() {
            return Ok(Undone::Columns(table.clone(), columns));
        }
        let Some(name) = e.constraint() else {
            return Ok(Undone::Other);
        };
        let Some((to, on)) = before
            .rules
            .get(&(oid, name.to_owned()))
            .and_then(|r| r.references.as_ref())
        else {
            return Ok(Undone::Other);
        };
        let Some(target) = before.name(*to) else {
            return Ok(Undone::Other);
        };
        let (made, drop) = if after.name(*to).is_none() {
            (
                format!("{target} again with none of its rows"),
                format!("the table {target}"),
            )
        } else {
            let columns = gone(*to, on);
            if columns.is_empty() {
                return Ok(Undone::Other);
            }
            let columns = columns.join(", ");
            (
                format!("{columns} of {target} again with none of its values"),
                format!("{columns} of {target}"),
            )
        };
        Ok(Undone::Key(format!(
            "the down makes {made}, so {table}'s rows name nothing there and its foreign key \
             {name} refuses them, as it would in a rollback on a database that holds such rows. \
             Do it in two migrations, the key first: take the foreign key {name} out of {table} \
             alone and run makemigrations, then drop {drop} and run it again"
        )))
    }
}

/// Whether `sql` may start or end a transaction itself, or change how its
/// strings are read, so what it does can't be told from its tokens.
fn ends_transaction(sql: &str) -> bool {
    const WORDS: [&str; 10] = [
        "abort",
        "begin",
        "commit",
        "end",
        "prepare",
        "release",
        "rollback",
        "savepoint",
        "standard_conforming_strings",
        "start",
    ];
    crate::features::tokens(sql).iter().any(|t| {
        matches!(t, Token::Word(w) | Token::Quoted(w)
            if WORDS.contains(&w.to_ascii_lowercase().as_str()))
    })
}

/// Puts `row` in on `client`, whose triggers and rules are `all`, turned
/// off, with them on for this row alone: the numbers of the columns they
/// left otherwise than it gives them, every column of the table when that
/// can't be read, or `None` when it's refused with them too.
async fn with_triggers(
    client: &Client,
    row: &Row,
    all: &Triggers,
    before: &Constraints,
) -> Result<Option<BTreeSet<i16>>> {
    client
        .batch_execute(&format!("BEGIN; {}", all.on.join("; ")))
        .await?;
    let table = proof::qualified(&row.table);
    let number = |c: &str| {
        let oid = before.tables.get(&row.table)?;
        before.columns.get(&(*oid, c.to_owned())).map(|(n, _)| *n)
    };
    let every: BTreeSet<i16> = row.values.iter().filter_map(|(c, _)| number(c)).collect();
    let put = async {
        let placed = client
            .query(&format!("{} RETURNING tableoid, ctid::text", row.sql), &[])
            .await?;
        let Some(at) = placed.first() else {
            return Ok(every.clone());
        };
        let (part, at): (u32, String) = (at.get(0), at.get(1));
        let same: Vec<String> = row
            .values
            .iter()
            .map(|(c, v)| format!("{}::text IS NOT DISTINCT FROM ({v})::text", proof::quote(c)))
            .collect();
        let found = client
            .query(
                &format!(
                    "SELECT ARRAY[{}]::bool[] FROM {table} WHERE tableoid = {part}::oid \
                     AND ctid = '{at}'::tid",
                    same.join(", ")
                ),
                &[],
            )
            .await?;
        let Some(same) = found.first().map(|r| r.get::<_, Vec<bool>>(0)) else {
            return Ok(every.clone());
        };
        Ok::<_, tokio_postgres::Error>(
            row.values
                .iter()
                .zip(same)
                .filter(|(_, same)| !same)
                .filter_map(|((c, _), _)| number(c))
                .collect(),
        )
    }
    .await;
    let Ok(changed) = put else {
        client.batch_execute("ROLLBACK").await?;
        return Ok(None);
    };
    let end = format!(
        "SET CONSTRAINTS ALL IMMEDIATE; {}; COMMIT",
        all.off.join("; ")
    );
    if client.batch_execute(&end).await.is_err() {
        client.batch_execute("ROLLBACK").await?;
        return Ok(None);
    }
    Ok(Some(changed))
}
