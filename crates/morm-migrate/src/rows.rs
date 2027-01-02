//! Which of the proof's made-up rows are left out (R-0593, step 32's review
//! 3, S32-36), and when a refusal fails the proof instead.
//!
//! The rows are made up from a table of values per type, so a new `CHECK
//! (price >= 0)` meets a row priced `-1.5` that no one wrote. Such a row
//! says nothing about the migration, and would stop an ordinary change for
//! good. **One rule holds for all of them (its check 5):**
//!
//! - a made-up row that doesn't go in, or can't be updated, is left out and
//!   named, whatever refused it: a constraint the migration adds, `NOT
//!   VALID` or not, whether it refuses the row itself or what a trigger
//!   makes of it, or an error a trigger raises;
//! - the proof fails only when what a trigger does makes every write fail
//!   for a table that took such writes before, or that the migration makes,
//!   and not when the trigger raises the error itself, which it may be right
//!   to (its check 6, S32-57); when the up fails on every row of a table by a
//!   value it gives them itself, in a column it adds or writes (S32-42); or
//!   when a write that worked before the up fails, and no constraint the
//!   migration adds and no trigger explains it.
//!
//! When the up fails on rows, [`Ground::blame`] finds those it fails on by
//! running it on copies of the chain's database, adding the table's rows
//! one at a time. What the writes after the up come to is
//! [`Ground::writes`]' part, in `writes`.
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
use crate::writes::Left;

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
pub(crate) struct Constraints {
    pub(crate) tables: BTreeMap<QualifiedName, u32>,
    /// Each one's owner.
    pub(crate) owners: BTreeMap<QualifiedName, String>,
    /// By table and name.
    rules: BTreeMap<(u32, String), Rule>,
    /// Each column's number, and whether it's `NOT NULL`, by table and name.
    columns: BTreeMap<(u32, String), (i16, bool)>,
    /// Whether one is checked, or may be, only when its transaction ends.
    pub(crate) deferrable: bool,
    /// The columns each constraint of a domain is on, by table and number:
    /// by the domain and the constraint's own name, empty for `NOT NULL`.
    domains: BTreeMap<(QualifiedName, String), BTreeSet<(u32, i16)>>,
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
                "SELECT n.nspname::text, c.relname::text, c.oid, \
                 pg_get_userbyid(c.relowner)::text FROM pg_class c \
                 JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r', 'p', 'm') AND n.nspname !~ '^pg_' \
                 AND n.nspname <> 'information_schema'",
                &[],
            )
            .await?
        {
            let (schema, name): (String, String) = (r.get(0), r.get(1));
            let table = QualifiedName::new(schema, name);
            out.owners.insert(table.clone(), r.get(3));
            out.tables.insert(table, r.get(2));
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
                "SELECT n.nspname::text, t.typname::text, k.name, a.attrelid, a.attnum \
                 FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
                 JOIN pg_attribute a ON a.atttypid = t.oid AND NOT a.attisdropped \
                 JOIN pg_class c ON c.oid = a.attrelid AND c.relkind IN ('r', 'p'), LATERAL (\
                 SELECT conname::text AS name FROM pg_constraint WHERE contypid = t.oid \
                 UNION ALL SELECT '' WHERE t.typnotnull) k WHERE t.typtype = 'd'",
                &[],
            )
            .await?
        {
            let (schema, name): (String, String) = (r.get(0), r.get(1));
            out.domains
                .entry((QualifiedName::new(schema, name), r.get(2)))
                .or_default()
                .insert((r.get(3), r.get(4)));
        }
        Ok(out)
    }

    /// The name of the table `oid`.
    pub(crate) fn name(&self, oid: u32) -> Option<&QualifiedName> {
        self.tables.iter().find(|(_, o)| **o == oid).map(|(n, _)| n)
    }

    /// The statement that drops the constraint `e` names, or `None` when it
    /// names none of a table's.
    pub(crate) fn unbind(&self, e: &DbError) -> Option<(QualifiedName, String)> {
        let table = QualifiedName::new(e.schema()?, e.table()?);
        let oid = self.tables.get(&table)?;
        let on = proof::qualified(&table);
        let sql = match (e.constraint(), e.column()) {
            (Some(c), _) => {
                let rule = self.rules.get(&(*oid, c.to_owned()))?;
                if rule.definition.starts_with("CREATE ") {
                    format!(
                        "DROP INDEX {}.{}",
                        proof::quote(&table.schema),
                        proof::quote(c)
                    )
                } else {
                    format!(
                        "ALTER TABLE {on} DROP CONSTRAINT {} CASCADE",
                        proof::quote(c)
                    )
                }
            }
            (None, Some(c)) => format!("ALTER TABLE {on} ALTER {} DROP NOT NULL", proof::quote(c)),
            (None, None) => return None,
        };
        Some((table, sql))
    }

    /// `table`, and every table its rows reference, or that those do.
    pub(crate) fn needs(&self, table: &QualifiedName) -> BTreeSet<QualifiedName> {
        let mut all: BTreeSet<u32> = self.tables.get(table).copied().into_iter().collect();
        loop {
            let more: Vec<u32> = self
                .rules
                .iter()
                .filter(|((t, _), _)| all.contains(t))
                .filter_map(|(_, r)| r.references.as_ref().map(|(t, _)| *t))
                .filter(|t| !all.contains(t))
                .collect();
            if more.is_empty() {
                break;
            }
            all.extend(more);
        }
        all.iter().filter_map(|t| self.name(*t)).cloned().collect()
    }

    /// The columns of `table` that a unique or exclusion constraint or index
    /// reads.
    pub(crate) fn keys(&self, table: &QualifiedName) -> BTreeSet<String> {
        let Some(oid) = self.tables.get(table) else {
            return BTreeSet::new();
        };
        let starts = ["PRIMARY KEY", "UNIQUE", "EXCLUDE", "CREATE UNIQUE"];
        let numbers: BTreeSet<i16> = self
            .rules
            .iter()
            .filter(|((t, _), r)| t == oid && starts.iter().any(|s| r.definition.starts_with(s)))
            .flat_map(|(_, r)| r.columns.iter().copied())
            .collect();
        self.columns
            .iter()
            .filter(|((t, _), (n, _))| t == oid && numbers.contains(n))
            .map(|((_, c), _)| c.clone())
            .collect()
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
pub(crate) struct Triggers {
    /// What turns each off, with its table's owner, who may.
    off: Vec<(String, String)>,
    /// Their functions' names, quoted where SQL needs it, each with the
    /// triggers that run it: their table, and what turns them off and on.
    functions: BTreeMap<String, Vec<(QualifiedName, Switch)>>,
    /// Each of their tables, with itself and those it's a partition of.
    within: BTreeMap<QualifiedName, BTreeSet<QualifiedName>>,
    /// Their names, by the table a write to which fires them: a
    /// partition's by the tables it's a partition of too.
    pub(crate) tables: BTreeMap<QualifiedName, BTreeSet<String>>,
    /// Whether one's function reads a setting.
    pub(crate) settings: bool,
}

/// What turns a trigger off, and on again as it was.
type Switch = (String, String);

impl Triggers {
    pub(crate) async fn read(client: &Client) -> Result<Triggers> {
        let mut out = Triggers::default();
        for r in client
            .query(
                "WITH own AS (SELECT c.oid, pg_catalog.format('%I.%I', n.nspname, c.relname) \
                 AS name, pg_catalog.pg_get_userbyid(c.relowner)::text AS owner \
                 FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r', 'p') AND n.nspname !~ '^pg_' \
                 AND n.nspname <> 'information_schema' \
                 AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_depend d \
                 WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                 AND d.objid = c.oid AND d.deptype = 'e')), \
                 each AS (SELECT t.tgrelid AS rel, 'TRIGGER ' AS what, t.tgname::text AS name, \
                 t.tgenabled AS state, pg_catalog.quote_ident(p.proname) AS fn, \
                 p.prosrc LIKE '%current_setting%' AS reads, t.tgparentid = 0 AS own \
                 FROM pg_catalog.pg_trigger t JOIN pg_catalog.pg_proc p ON p.oid = t.tgfoid \
                 WHERE NOT t.tgisinternal \
                 UNION ALL SELECT r.ev_class, 'RULE ', r.rulename::text, r.ev_enabled, NULL, false, \
                 true \
                 FROM pg_catalog.pg_rewrite r \
                 WHERE r.rulename <> '_RETURN') \
                 SELECT own.name, e.what, pg_catalog.quote_ident(e.name), own.owner, e.reads, \
                 ARRAY(SELECT n.nspname::text FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.oid = own.oid OR c.oid IN (SELECT \
                 pg_catalog.pg_partition_ancestors(own.oid)) ORDER BY c.oid <> own.oid, c.oid), \
                 ARRAY(SELECT c.relname::text FROM pg_catalog.pg_class c \
                 WHERE c.oid = own.oid OR c.oid IN (SELECT \
                 pg_catalog.pg_partition_ancestors(own.oid)) ORDER BY c.oid <> own.oid, c.oid), e.fn, e.own, \
                 e.state = 'A' \
                 FROM each e JOIN own ON own.oid = e.rel WHERE e.state IN ('O', 'A') \
                 ORDER BY 1, 2, 3",
                &[],
            )
            .await?
        {
            let (table, what, name): (String, String, String) = (r.get(0), r.get(1), r.get(2));
            out.off.push((
                r.get(3),
                format!("ALTER TABLE ONLY {table} DISABLE {what}{name}"),
            ));
            out.settings |= r.get::<_, bool>(4);
            // Its own table is the first.
            let (schemas, names): (Vec<String>, Vec<String>) = (r.get(5), r.get(6));
            let names = schemas.into_iter().zip(names);
            let tables: Vec<_> = names.map(|(s, n)| QualifiedName::new(s, n)).collect();
            for t in &tables {
                out.tables.entry(t.clone()).or_default().insert(name.clone());
            }
            let Some(own) = tables.first().cloned() else {
                continue;
            };
            if let Some(f) = r.get::<_, Option<String>>(7) {
                let all = out.functions.entry(f).or_default();
                // A partition's copy goes off with its parent's.
                if r.get(8) {
                    let on = if r.get(9) { "ENABLE ALWAYS" } else { "ENABLE" };
                    let to = |state| format!("ALTER TABLE {table} {state} TRIGGER {name}");
                    all.push((own.clone(), (to("DISABLE"), to(on))));
                }
            }
            out.within.entry(own).or_default().extend(tables);
        }
        Ok(out)
    }

    pub(crate) fn none(&self) -> bool {
        self.off.is_empty()
    }

    /// Turns every one off in the transaction `client` is in, as the table's
    /// owner where the session's role isn't it but may act as it: why it
    /// can't be done, or `None`.
    pub(crate) async fn silence(&self, client: &Client) -> Result<Option<String>> {
        client.batch_execute("SAVEPOINT morm_off").await?;
        for (owner, sql) in &self.off {
            if let Some(e) = as_owner(client, owner, sql).await? {
                client
                    .batch_execute("ROLLBACK TO SAVEPOINT morm_off; RELEASE SAVEPOINT morm_off")
                    .await?;
                return Ok(Some(crate::error::db_text(&e)));
            }
        }
        client.batch_execute("RELEASE SAVEPOINT morm_off").await?;
        Ok(None)
    }

    /// The function of one of them that `e` was raised in, as the error's
    /// context names it.
    pub(crate) fn raised(&self, e: &DbError) -> Option<&str> {
        self.raised_at(e).map(|(_, f)| f)
    }

    /// [`Triggers::raised`], with where the context names it.
    fn raised_at(&self, e: &DbError) -> Option<(usize, &str)> {
        let at = e.where_()?;
        self.functions
            .keys()
            .filter_map(|f| {
                let call = format!("{f}()");
                let found = at.match_indices(&call).find(|(i, _)| {
                    !at[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$')
                })?;
                Some((found.0, f.as_str()))
            })
            .min()
    }

    /// Those a write to `table` fires, as a message names them.
    pub(crate) fn on(&self, table: &QualifiedName) -> String {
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
    pub(crate) constraints: Constraints,
    pub(crate) triggers: Triggers,
}

/// Runs `sql` in the transaction `client` is in, as `owner` when the
/// session's role may not itself: why it can't, or `None`.
pub(crate) async fn as_owner(
    client: &Client,
    owner: &str,
    sql: &str,
) -> Result<Option<tokio_postgres::Error>> {
    let Some(e) = proof::in_savepoint(client, sql).await? else {
        return Ok(None);
    };
    if e.code() != Some(&SqlState::INSUFFICIENT_PRIVILEGE) {
        return Ok(Some(e));
    }
    let role: String = client
        .query_one("SELECT pg_catalog.current_setting('role')", &[])
        .await?
        .get(0);
    let be = |role: &str| {
        format!(
            "SELECT pg_catalog.set_config('role', {}, true)",
            proof::literal(role)
        )
    };
    let sql = format!("{}; {sql}; {}", be(owner), be(&role));
    Ok(proof::in_savepoint(client, &sql).await?)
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
pub(crate) struct Refusal {
    /// The table it's on, when the server named one.
    table: Option<u32>,
    /// What it is, as a message names it.
    pub(crate) what: String,
    /// The columns it reads, by table and number; none when that isn't
    /// known.
    reads: BTreeSet<(u32, i16)>,
    /// Whether the migration adds it: not one the chain's schema had
    /// already, under the same name or another.
    pub(crate) added: bool,
}

/// The constraint `e` is about, of `before`, the chain's, or `after`, what
/// the up leaves. An error that names no constraint either has isn't one,
/// such as a trigger's own.
pub(crate) fn refusal(e: &DbError, before: &Constraints, after: &Constraints) -> Option<Refusal> {
    if !proof::integrity(Some(e.code())) || deliberate(e) {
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
                reads: a
                    .or(b)
                    .map(|r| r.columns.iter().map(|n| (oid, *n)).collect())
                    .unwrap_or_default(),
                added,
            });
        }
        if let Some(c) = e.column() {
            let key = (oid, c.to_owned());
            let (number, _) = after
                .columns
                .get(&key)
                .or_else(|| before.columns.get(&key))?;
            let reads = BTreeSet::from([(oid, *number)]);
            if *e.code() != SqlState::NOT_NULL_VIOLATION {
                return Some(Refusal {
                    table: Some(oid),
                    what: format!(
                        "the check the migration adds to the domain of {name}'s column {c}"
                    ),
                    reads,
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
                reads,
                added,
            });
        }
        // A partition's bound, over the rows of the table it's given.
        return Some(Refusal {
            table: Some(oid),
            what: format!("the partition bound the migration gives {name}"),
            reads: BTreeSet::new(),
            added: true,
        });
    }
    let domain = QualifiedName::new(schema, e.datatype()?);
    let rule = e.constraint().unwrap_or_default();
    let key = (domain.clone(), rule.to_owned());
    let added = !before.domains.contains_key(&key);
    let now = after.domains.get(&key);
    if added && now.is_none() {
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
        reads: now.cloned().unwrap_or_default(),
        added,
    })
}

/// Whether `e` is one a PL/pgSQL `RAISE` gave.
pub(crate) fn deliberate(e: &DbError) -> bool {
    e.routine() == Some("exec_stmt_raise")
}

/// What `e`, which the up failed with, says refuses a row when rows may be
/// left out for it: a constraint the migration adds, or a trigger, by an
/// error raised in it. With whether it's the latter.
fn excuse(e: &DbError, known: &Known) -> Option<(Refusal, bool)> {
    let (before, after) = (&known.before.constraints, &known.after.constraints);
    if let Some(r) = refusal(e, before, after).filter(|r| r.added) {
        return Some((r, false));
    }
    let f = known
        .before
        .triggers
        .raised(e)
        .or_else(|| known.after.triggers.raised(e))?;
    Some((
        Refusal {
            table: None,
            what: format!("an error in the trigger function {f}"),
            reads: BTreeSet::new(),
            added: false,
        },
        true,
    ))
}

/// The server's message with its detail.
pub(crate) fn error_text(e: &DbError) -> String {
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
    /// Of those, by table, each that an error a trigger raises itself
    /// refuses, with the triggers that may have.
    raised: BTreeMap<(QualifiedName, String), BTreeSet<Switch>>,
    /// Each table that gets no rows, with the columns its down can't give
    /// their values back.
    emptied: BTreeMap<QualifiedName, Vec<String>>,
    /// The writes after the up that were refused ([`Ground::writes`]).
    pub(crate) writes: Vec<Left>,
    /// What those writes say nothing of, or wrote nothing for, by table.
    pub(crate) unseen: Vec<(QualifiedName, String)>,
    /// Whether the migration is written by hand, so its own statements may
    /// give a row the value a constraint refuses.
    pub(crate) by_hand: bool,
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

    pub(crate) fn rows(&self) -> &[Row] {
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
            // What a trigger made of the rows, where the writes after the up
            // show it.
            let made = self
                .writes
                .iter()
                .find(|l| l.table == *table && l.by.is_some() && whats.contains(l.what.as_str()))
                .and_then(|l| l.by.clone())
                .map(|by| format!(", of what {by} makes of them or writes for them"))
                .unwrap_or_default();
            if !refused.is_empty() {
                let whats: Vec<&str> = whats.into_iter().collect();
                let raised: Vec<_> = whats
                    .iter()
                    .filter_map(|w| self.raised.get(&(table.clone(), (*w).to_owned())))
                    .collect();
                let then = if refused.len() == had && raised.len() == whats.len() {
                    // None where another table's can't be told from the error.
                    let (which, how) = if raised.iter().any(|s| s.is_empty()) {
                        (format!(", which isn't on {table} itself"), String::new())
                    } else {
                        let all: BTreeSet<&Switch> = raised.iter().copied().flatten().collect();
                        let (off, on): (Vec<&str>, Vec<&str>) =
                            all.iter().map(|(a, b)| (a.as_str(), b.as_str())).unzip();
                        let how =
                            format!(" ({} before it, {} after)", off.join("; "), on.join("; "));
                        (String::new(), how)
                    };
                    format!(
                        "that's every row the proof made up, so this migration most likely fails \
                         on any database where {table} holds a row: change the trigger{which}, or, \
                         if the migration may do what it stops, turn it off for that statement, in \
                         the same `tx` step{how}"
                    )
                } else {
                    format!(
                        "on a database where {table} holds such rows, this migration fails, so \
                         look for them first"
                    )
                };
                // Of a constraint's refusal, and not a trigger's alone.
                let own = if raised.len() < whats.len() {
                    self.own_statement()
                } else {
                    ""
                };
                out.push(format!(
                    "{} of the {had} rows made up for {table} left out of the proof, refused by \
                     {}{made}: {then}{own}{}",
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
        // Not of a table said above to have no row left.
        out.extend(
            self.unseen
                .iter()
                .filter(|(t, _)| !self.emptied.contains_key(t))
                .map(|(_, line)| line.clone()),
        );
        // Once for a table and what refuses its rows.
        let named = |l: &&Left| {
            self.refused.iter().any(|(i, what)| {
                self.rows()[*i].table == l.table
                    && (*what == l.what || what.starts_with(&format!("{} (", l.what)))
            })
        };
        out.extend(
            self.writes
                .iter()
                .filter(|l| !named(l))
                .map(|l| l.note(self.own_statement())),
        );
        out
    }

    /// What a hand-written migration's line adds: its own statements may
    /// give a row the value a constraint refuses.
    fn own_statement(&self) -> &'static str {
        if self.by_hand {
            "; where up.sql itself writes the value the constraint refuses, no row shows it \
             beforehand, so check that statement instead"
        } else {
            ""
        }
    }
}

pub(crate) fn none_left(table: &QualifiedName, left: usize) -> String {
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
    known: Option<Option<std::sync::Arc<Known>>>,
    /// A copy of the chain's database where every try runs in one
    /// transaction that's taken back, which costs far less than a copy for
    /// each (S32-48).
    bench: Option<ScratchDb>,
    /// Whether the up and the down can run on the bench so.
    one: bool,
    /// The chain's database after the up, with no row in any table before
    /// it, for writes in a transaction that's taken back.
    pub(crate) ended: Option<ScratchDb>,
    /// Told what a search is for before it starts.
    pub(crate) progress: Option<Progress>,
}

/// Told what a long step of a run is doing, one line each.
pub type Progress = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// Both ends of a migration's up, on a database with no row.
#[derive(Clone, Debug)]
pub(crate) struct Known {
    pub(crate) before: Guards,
    pub(crate) after: Guards,
    /// The schema before it.
    pub(crate) was: Schema,
}

impl Known {
    /// The triggers that run the function `e` was raised in, or `None` when
    /// it wasn't in one: those on the table a statement inside the up wrote,
    /// as a key's `CASCADE` does, when that fired it (S32-72), or those on
    /// `table` or on one it's a partition of.
    fn switches(&self, e: &DbError, table: &QualifiedName) -> Option<BTreeSet<Switch>> {
        if refusal(e, &self.before.constraints, &self.after.constraints).is_some() {
            return None;
        }
        let of = |t: &Triggers| {
            let (at, f) = t.raised_at(e)?;
            let all = t.functions.get(f)?;
            let on = |own: &QualifiedName, is: &dyn Fn(&QualifiedName) -> bool| {
                let mut tables = t.within.iter();
                tables.any(|(t, within)| is(t) && within.contains(own))
            };
            let inner = written(e.where_()?.get(at..)?);
            let is = |t: &QualifiedName| {
                let mut all = inner.iter();
                all.any(|(s, n)| t.name == *n && s.as_ref().is_none_or(|s| t.schema == *s))
            };
            // A partition's own trigger too, when its parent is written.
            let part = |own: &QualifiedName| {
                let within = t.within.get(own);
                within.is_some_and(|w| w.iter().any(&is))
            };
            let pick = |hit: &dyn Fn(&QualifiedName) -> bool| -> BTreeSet<Switch> {
                let hits = all.iter().filter(|(own, _)| hit(own));
                hits.map(|(_, s)| s.clone()).collect()
            };
            let inner = pick(&|own| on(own, &is) || part(own));
            Some(if inner.is_empty() {
                pick(&|own| on(own, &|t| t == table))
            } else {
                inner
            })
        };
        let before = of(&self.before.triggers);
        if before.as_ref().is_some_and(|s| !s.is_empty()) {
            return before;
        }
        of(&self.after.triggers).or(before)
    }
}

/// Each table, with its schema where that's given, that the statement an
/// error's context names after `at`'s first line writes: the one that fired
/// the trigger of that line, when it isn't the up's own.
fn written(at: &str) -> Vec<(Option<String>, String)> {
    let next = at.split_once('\n').and_then(|(_, n)| n.split_once('"'));
    // Not the statements outside it, each on a line of its own.
    let sql = next.and_then(|(_, sql)| sql.split("\"\n").next());
    let t = crate::features::tokens(sql.unwrap_or_default());
    let is = |i: usize, words: &[&str]| match t.get(i) {
        Some(Token::Word(w)) => words.contains(&w.as_str()),
        _ => false,
    };
    let name = |i: usize| match t.get(i) {
        Some(Token::Word(w) | Token::Quoted(w)) => Some(w.clone()),
        _ => None,
    };
    let writes = (0..t.len()).filter(|i| is(*i, &["update", "insert", "delete", "merge"]));
    let tables = writes.filter_map(|i| {
        let mut i = i + 1;
        while is(i, &["from", "into", "only"]) {
            i += 1;
        }
        let first = name(i)?;
        if t.get(i + 1) == Some(&Token::Dot) {
            return Some((Some(first), name(i + 2)?));
        }
        Some((None, first))
    });
    tables.collect()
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
            one: false,
            ended: None,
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
        let mut all = Ok(());
        for db in [self.bench, self.ended].into_iter().flatten() {
            all = all.and(db.drop().await);
        }
        if let Some(t) = self.template {
            all = all.and(t.drop().await);
        }
        all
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
    pub(crate) async fn ends(&mut self) -> Result<Option<std::sync::Arc<Known>>> {
        if self.template.is_none() {
            self.template = Some(self.start().await?.into_template().await);
        }
        if self.known.is_none() {
            let mut db = self.start().await?;
            let read = async {
                let before = Guards::read(db.session().client()).await?;
                let was = db.read().await?;
                if Self::run(&mut db, self.up).await?.is_some() {
                    return Ok(None);
                }
                let after = Guards::read(db.session().client()).await?;
                Ok::<_, Error>(Some(std::sync::Arc::new(Known { before, after, was })))
            }
            .await;
            match read {
                Ok(Some(known)) => {
                    self.ended = Some(db);
                    self.known = Some(Some(known));
                }
                read => {
                    let dropped = db.drop().await;
                    self.known = Some(read?);
                    dropped?;
                }
            }
        }
        Ok(self.known.clone().flatten())
    }

    /// The bench, made the first time it's asked for.
    pub(crate) async fn bench(&mut self, known: &Known) -> Result<&ScratchDb> {
        if self.bench.is_none() {
            // Steps that each commit for a reason, or a constraint checked
            // only then, need a copy for every try.
            let mut steps = self.up.iter().chain(self.down.unwrap_or_default());
            self.one = !known.before.constraints.deferrable
                && !known.after.constraints.deferrable
                && !steps.any(|s| s.kind == StepKind::NoTx || ends_transaction(&s.sql));
            self.bench = Some(self.start().await?);
        }
        Ok(self.bench.as_ref().expect("made above"))
    }

    /// Whether `e`, which the up failed with, is a constraint the migration
    /// adds, or a trigger, refusing made-up rows; then they're left out of
    /// `made`, and the proof can start again.
    pub(crate) async fn blame(&mut self, made: &mut MadeUp, e: &DbError) -> Result<Verdict> {
        const STAYS: Verdict = Verdict::Stays(None);
        let Some(known) = self.ends().await? else {
            return Ok(STAYS);
        };
        let Some((mut rule, _)) = excuse(e, &known) else {
            return Ok(STAYS);
        };
        self.bench(&known).await?;
        // Each thing that refuses the rows left is taken in turn, so the
        // proof starts again once for all of them.
        let verdict = self.leave_out(made, &known, &rule, e).await?;
        if verdict == Verdict::Again {
            loop {
                let Some(e) = self.attempt(made.rows(), &made.last, &known, false).await? else {
                    break;
                };
                let Some((next, _)) = excuse(&e, &known) else {
                    break;
                };
                // One that stays, the proof meets again and refuses.
                if next == rule || self.leave_out(made, &known, &next, &e).await? != Verdict::Again
                {
                    break;
                }
                rule = next;
            }
        }
        Ok(verdict)
    }

    /// Leaves out the rows of `made` that `rule` refused, by `e` the first
    /// time. The refusal stays when that's every row of a table, and the
    /// reason is what a trigger makes of them, and not an error it raises
    /// itself (S32-57), or a value the up gives them (S32-42).
    async fn leave_out(
        &self,
        made: &mut MadeUp,
        known: &Known,
        rule: &Refusal,
        e: &DbError,
    ) -> Result<Verdict> {
        const STAYS: Verdict = Verdict::Stays(None);
        if let Some(say) = &self.progress {
            say(&format!(
                "{} refuses rows the proof made up; looking for which, which runs the migration \
                 on scratch once for each row tried",
                rule.what
            ));
        }
        let rows = made.rows().to_vec();
        let refuses = async |keep: &BTreeSet<usize>| -> Result<Option<(Refusal, String)>> {
            let tried = self.attempt(&rows, keep, known, false).await?;
            Ok(tried.and_then(|e| {
                let (r, raised) = excuse(&e, known)?;
                let what = if raised {
                    format!("{} ({})", r.what, error_text(&e))
                } else {
                    r.what.clone()
                };
                Some((r, what))
            }))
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
        let same = |r: &Option<(Refusal, String)>| r.as_ref().is_some_and(|(r, _)| r == rule);
        let mut base = None;
        if let Some(t) = rule.table.and_then(|t| known.before.constraints.name(t)) {
            let rest = without(&[t]);
            if rest.len() < all.len() && !same(&refuses(&rest).await?) {
                base = Some((t, rest));
            }
        }
        if base.is_none() {
            let tables: BTreeSet<&QualifiedName> = all.iter().map(|i| &rows[*i].table).collect();
            let mut gone = Vec::new();
            for t in tables {
                gone.push(t);
                let rest = without(&gone);
                if !same(&refuses(&rest).await?) {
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
            if let Some((why, what)) = refuses(&keep).await?
                && (why == *rule || why.table.is_some() && why.table == rule.table)
            {
                keep.remove(i);
                found.push((*i, what));
            }
        }
        if found.is_empty() {
            return Ok(STAYS);
        }
        let left = keep.iter().any(|i| rows[*i].table == *table);
        if !left && !deliberate(e) && self.fires_in_up(&rows, &base, &found, known, rule).await? {
            let triggers = if known.before.triggers.none() {
                known.after.triggers.on(table)
            } else {
                known.before.triggers.on(table)
            };
            return Ok(Verdict::Stays(Some(format!(
                "it fails on every row the proof made up for {table}, and {triggers}, which the \
                 up's own statements fire, is why, so it fails on every database where {table} \
                 holds a row: {}",
                crate::writes::WAY
            ))));
        }
        if !left && let Some(given) = self.gives(&rows, &all, known, rule, made.by_hand).await? {
            return Ok(Verdict::Stays(Some(format!(
                "it fails on every row the proof made up for {table}, by the value this migration \
                 gives {given}, which {} reads: give it one the constraint takes; or do it in two \
                 migrations, the column and its values first and the constraint in the next, \
                 whose run leaves out the rows it refuses and names them",
                rule.what
            ))));
        }
        if let Some(s) = known.switches(e, table) {
            let whats = found.iter().map(|(_, w)| (table.clone(), w.clone()));
            made.raised.extend(whats.map(|w| (w, s.clone())));
        }
        for (i, what) in found {
            made.last.remove(&i);
            made.refused.insert(i, what);
        }
        Ok(Verdict::Again)
    }

    /// The columns `rule` reads that the up adds or writes, as a message
    /// names them, when its first run fails on `rule` with the rows of
    /// `keep` in. It's run on a copy where a trigger on each table `rule`
    /// reads tells a write to those columns, in a sequence, which keeps it
    /// when the up fails. Two writes it can't see are read for in a
    /// hand-written up: a type change `USING` another value, and one where a
    /// `DO` block or a function turns triggers off, which counts whatever it
    /// writes (S32-65).
    async fn gives(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        known: &Known,
        rule: &Refusal,
        by_hand: bool,
    ) -> Result<Option<String>> {
        let (before, after) = (&known.before.constraints, &known.after.constraints);
        let named = |reads: &[(u32, i16)]| {
            let each = reads.iter().filter_map(|(t, n)| {
                let of = |c: &Constraints| {
                    let name = c.columns.iter().find(|((u, _), (m, _))| u == t && m == n)?;
                    Some(format!("{}.{}", c.name(*t)?, name.0.1))
                };
                of(after).or_else(|| of(before))
            });
            each.collect::<Vec<_>>().join(", ")
        };
        let (had, adds): (Vec<_>, Vec<_>) = rule.reads.iter().partition(|(t, n)| {
            let mut all = before.columns.iter();
            all.any(|((u, _), (m, _))| u == t && m == n)
        });
        let sql: String = self.up.iter().map(|s| format!("{};\n", s.sql)).collect();
        let retyped = if by_hand {
            crate::effect::retyped(&sql)
        } else {
            BTreeSet::new()
        };
        let mut db = self.start().await?;
        let tried = async {
            let client = db.session().client();
            proof::insert(client, rows, |i| keep.contains(&i)).await;
            let functions: Vec<(String, String)> = client
                .query(
                    "SELECT proname::text, \
                     COALESCE(pg_catalog.pg_get_function_sqlbody(oid), prosrc) \
                     FROM pg_catalog.pg_proc WHERE oid >= 16384",
                    &[],
                )
                .await?
                .iter()
                .map(|r| (r.get(0), r.get(1)))
                .collect();
            let hidden = by_hand && crate::effect::turns_triggers_off_inside(&sql, &functions);
            let mut told = client.batch_execute(TOLD).await.is_ok();
            client.batch_execute("BEGIN").await?;
            for table in had.iter().map(|(t, _)| *t).collect::<BTreeSet<u32>>() {
                let numbers: Vec<String> = had
                    .iter()
                    .filter(|(t, _)| *t == table)
                    .map(|(_, n)| n.to_string())
                    .collect();
                let Some(name) = before.name(table) else {
                    continue;
                };
                let on = format!(
                    "CREATE TRIGGER \"~morm_told\" BEFORE INSERT OR UPDATE ON {0} FOR EACH ROW \
                     EXECUTE FUNCTION pg_temp.morm_told('{{{1}}}'); \
                     ALTER TABLE {0} ENABLE ALWAYS TRIGGER \"~morm_told\"",
                    proof::qualified(name),
                    numbers.join(",")
                );
                let owner = before.owners.get(name).map_or("", String::as_str);
                told = told && as_owner(client, owner, &on).await?.is_none();
            }
            client.batch_execute("COMMIT").await?;
            let steps: Vec<ChainStep> = self.up.iter().flat_map(kept_on).collect();
            let steps = if told { &steps[..] } else { self.up };
            let failed = Self::run(&mut db, steps).await?;
            if failed
                .and_then(|e| excuse(&e, known))
                .is_none_or(|(r, _)| r != *rule)
            {
                return Ok::<_, Error>(None);
            }
            if !adds.is_empty() {
                return Ok(Some(named(&adds)));
            }
            let client = db.session().client();
            let wrote = told
                && client
                    .query_one("SELECT is_called FROM pg_temp.morm_told", &[])
                    .await?
                    .get::<_, bool>(0);
            let retyped = before
                .columns
                .iter()
                .any(|((t, c), (n, _))| had.contains(&(*t, *n)) && retyped.contains(c));
            if wrote || retyped {
                return Ok(Some(named(&had)));
            }
            Ok((hidden && !had.is_empty()).then(|| {
                format!(
                    "{}, as far as can be told where a DO block or a function turns triggers off",
                    named(&had)
                )
            }))
        }
        .await;
        let dropped = db.drop().await;
        let tried = tried?;
        dropped?;
        Ok(tried)
    }

    /// Whether a trigger the up fires is why the up fails on one of `found`,
    /// beside the rows of `base`: with every trigger and rule the chain has
    /// off once the rows are in, it doesn't. What a trigger made of the row
    /// before the up is in a database's rows too, and is the row's.
    async fn fires_in_up(
        &self,
        rows: &[Row],
        base: &BTreeSet<usize>,
        found: &[(usize, String)],
        known: &Known,
        rule: &Refusal,
    ) -> Result<bool> {
        if rule.table.is_none() && !rule.added {
            return Ok(true);
        }
        if known.before.triggers.none() {
            return Ok(false);
        }
        for (i, _) in found {
            let mut with = base.clone();
            with.insert(*i);
            let e = self.attempt(rows, &with, known, true).await?;
            if e.and_then(|e| excuse(&e, known))
                .is_none_or(|(r, _)| r != *rule)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What refuses the rows in `keep` on a copy of the chain's database, if
    /// anything does: the up, or its second run. With `quiet`, the chain's
    /// triggers and rules are off from when the rows are in, where the role
    /// may turn them off.
    async fn attempt(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        known: &Known,
        quiet: bool,
    ) -> Result<Option<Box<DbError>>> {
        if let Some(tried) = self.in_place(rows, keep, known, quiet).await? {
            return Ok(tried);
        }
        let mut db = self.start().await?;
        let failed = async {
            let client = db.session().client();
            proof::insert(client, rows, |i| keep.contains(&i)).await;
            if quiet {
                client.batch_execute("BEGIN").await?;
                known.before.triggers.silence(client).await?;
                client.batch_execute("COMMIT").await?;
            }
            let failed = Self::run(&mut db, self.up).await?;
            if failed.is_some() {
                return Ok::<_, Error>(failed);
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

    /// [`Ground::attempt`] in one transaction on the bench, or `None` when
    /// it can't run so, or when something that excuses no row failed: that
    /// may be the one transaction's doing, such as a use of an enum's label
    /// before the step that adds it commits.
    async fn in_place(
        &self,
        rows: &[Row],
        keep: &BTreeSet<usize>,
        known: &Known,
        quiet: bool,
    ) -> Result<Option<Option<Box<DbError>>>> {
        let Some(bench) = self.bench.as_ref().filter(|_| self.one) else {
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
            let order: Vec<usize> = keep.iter().copied().collect();
            proof::place(client, rows, &order).await?;
            if quiet {
                known.before.triggers.silence(client).await?;
            }
            let ran = async {
                run(self.up).await?;
                if let Some(down) = self.down {
                    client.batch_execute("SAVEPOINT morm_down").await?;
                    if run(down).await.is_ok() {
                        run(self.up).await?;
                    }
                }
                Ok::<_, tokio_postgres::Error>(())
            };
            Ok::<_, Error>(ran.await)
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        match tried? {
            Ok(()) => Ok(Some(None)),
            Err(e) => match e.as_db_error() {
                Some(d) if excuse(d, known).is_some() => Ok(Some(Some(Box::new(d.clone())))),
                Some(_) => Ok(None),
                None => Err(Error::Postgres(Box::new(e))),
            },
        }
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
        let of = |(t, n): &(u32, i16)| (*t == oid).then_some(*n);
        let columns = gone(oid, &why.reads.iter().filter_map(of).collect());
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

/// What tells a write to the columns a trigger of [`Ground::gives`]' names by
/// number, or to any when one of those is generated, and what turns such a
/// trigger on again once the up has turned a table's off.
const TOLD: &str = "CREATE EXTENSION IF NOT EXISTS plpgsql; \
     CREATE TEMPORARY SEQUENCE morm_told; \
     CREATE FUNCTION pg_temp.morm_told() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS \
     $f$ BEGIN \
     IF TG_OP = 'INSERT' OR EXISTS (SELECT 1 FROM pg_catalog.pg_attribute a \
     WHERE a.attrelid = TG_RELID AND a.attnum > 0 AND a.attgenerated = '' \
     AND EXISTS (SELECT 1 FROM pg_catalog.pg_attribute r WHERE r.attrelid = TG_RELID \
     AND r.attnum = ANY (TG_ARGV[0]::pg_catalog.int2[]) \
     AND (r.attnum = a.attnum OR r.attgenerated <> '')) \
     AND pg_catalog.to_jsonb(OLD) -> a.attname::text \
     IS DISTINCT FROM pg_catalog.to_jsonb(NEW) -> a.attname::text) \
     THEN PERFORM pg_catalog.nextval('pg_temp.morm_told'); END IF; \
     RETURN NEW; END $f$; \
     CREATE FUNCTION pg_temp.morm_tell() RETURNS void LANGUAGE plpgsql AS \
     $f$ DECLARE t pg_catalog.regclass; BEGIN \
     FOR t IN SELECT tgrelid FROM pg_catalog.pg_trigger \
     WHERE tgname = '~morm_told' AND tgenabled <> 'A' \
     LOOP EXECUTE pg_catalog.format('ALTER TABLE %s ENABLE ALWAYS TRIGGER %I', t, '~morm_told'); \
     END LOOP; END $f$";

/// `step`, with [`TOLD`]'s trigger turned on again after each statement that
/// names triggers, such as one that turns a table's off.
fn kept_on(step: &ChainStep) -> Vec<ChainStep> {
    const TELL: &str = "SELECT pg_temp.morm_tell()";
    let names = |t: &Token| matches!(t, Token::Word(w) if w == "trigger");
    let tokens = crate::features::tokens_at(&step.sql);
    if !tokens.iter().any(|(_, t)| names(t)) {
        return vec![step.clone()];
    }
    if step.kind == StepKind::NoTx {
        return vec![step.clone(), ChainStep::new(step.kind, TELL)];
    }
    let mut sql = String::new();
    let (mut from, mut named) = (0, false);
    for (at, t) in &tokens {
        named |= names(t);
        if *t == Token::Semi && std::mem::take(&mut named) {
            sql.push_str(&step.sql[from..*at]);
            sql.push_str("; ");
            sql.push_str(TELL);
            from = *at;
        }
    }
    sql.push_str(&step.sql[from..]);
    if named {
        sql.push_str("\n; ");
        sql.push_str(TELL);
    }
    vec![ChainStep::new(step.kind, sql)]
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
