//! What writes after the up come to (R-0593): every row the proof holds is
//! updated, and rows made up for the schema the up leaves are inserted and
//! updated, so a trigger the migration breaks fails on scratch and not in
//! production.
//!
//! The rule is `rows`': a row that can't be written is left out and named,
//! and the proof fails only when a trigger leaves a table no row to write,
//! or when something no new constraint and no trigger explains stops a write
//! that worked before the up. Each row gets every chance to go in, since
//! what the proof made up must not be what stops it: beside the rows of
//! every other table, tried again once later ones are in; before them;
//! without those of the table whose constraint refused it, which may hold
//! the key its trigger writes; and, where a check is deferred, all at once.
//! A trigger is told from the row by trying the row with every trigger and
//! rule off ([`Fault`]), and a deferred check is made at each row. Most
//! tables need none of this: [`Rules::suspects`] finds those that do.

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::Client;
use tokio_postgres::error::DbError;

use crate::error::{Error, Result};
use crate::proof::{self, CHECK_NOW, Row};
use crate::rows::{
    Constraints, Ground, Guards, Known, MadeUp, as_owner, deliberate, error_text, none_left,
    refusal,
};
use crate::schema::{QualifiedName, Schema};

/// What refuses a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// A trigger or a rule: the row can be written with them off, or the
    /// error was raised in a trigger's function.
    Trigger,
    /// A constraint, where the scratch role may not turn the table's
    /// triggers off to tell which (S32-54).
    Unknown,
    /// A constraint refuses the row itself; whether the migration adds it.
    Itself(bool),
    /// Something else, such as an expression that fails on the value.
    Other,
}

/// A write that was refused.
#[derive(Clone, Debug)]
struct Failed {
    fault: Fault,
    /// What refuses it, as a message names it.
    what: String,
    /// Whether the migration adds that.
    added: bool,
    error: Box<DbError>,
    /// Why the triggers couldn't be turned off to tell.
    unable: Option<String>,
}

/// What came of one kind of write to a table.
#[derive(Clone, Debug, Default)]
struct Way {
    all: usize,
    failed: Vec<Failed>,
}

impl Way {
    fn passed(&self) -> usize {
        self.all - self.failed.len()
    }
}

/// A kind of write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Insert,
    Update,
}

/// What came of writing a table's rows.
#[derive(Clone, Debug, Default)]
struct Outcome {
    inserts: Way,
    updates: Way,
}

impl Outcome {
    fn way(&self, kind: Kind) -> &Way {
        match kind {
            Kind::Insert => &self.inserts,
            Kind::Update => &self.updates,
        }
    }

    /// Whether a write was refused with `code`.
    fn met(&self, code: &str) -> bool {
        let all = self.inserts.failed.iter().chain(&self.updates.failed);
        all.into_iter().any(|f| f.error.code().code() == code)
    }
}

/// Rows of a table left out of what's written after the up, for one thing
/// that refuses them.
#[derive(Clone, Debug)]
pub(crate) struct Left {
    pub(crate) table: QualifiedName,
    /// What refuses them.
    pub(crate) what: String,
    /// What it said of the first, when a constraint isn't what refuses it.
    error: Option<String>,
    /// The triggers, when what one makes of the rows is refused.
    pub(crate) by: Option<String>,
    /// The triggers, and why they couldn't be turned off to tell.
    unknown: Option<String>,
    /// How many, of how many, when inserted and when updated.
    inserts: Option<(usize, usize)>,
    updates: Option<(usize, usize)>,
    /// Whether the chain's own trigger and constraint refuse them, as
    /// before the migration.
    same: bool,
}

impl Left {
    fn count(&self, kind: Kind) -> Option<(usize, usize)> {
        match kind {
            Kind::Insert => self.inserts,
            Kind::Update => self.updates,
        }
    }

    /// The line the run prints, with what a hand-written migration's adds.
    pub(crate) fn note(&self, own: &str) -> String {
        let table = &self.table;
        let rows = |(n, all): (usize, usize)| {
            format!("{n} of the {all} rows made up for {table} left out when")
        };
        let mut out = match (self.inserts, self.updates) {
            (Some(i), Some(u)) if i == u => {
                format!("{} inserted and when updated after the up", rows(i))
            }
            (Some(i), Some(u)) => format!(
                "{} inserted after the up, and {} of {} when updated",
                rows(i),
                u.0,
                u.1
            ),
            (Some(i), None) => format!("{} inserted after the up", rows(i)),
            (None, u) => format!("{} updated after the up", rows(u.unwrap_or_default())),
        };
        out.push_str(&format!(", refused by {}", self.what));
        if let Some(e) = &self.error {
            out.push_str(&format!(" ({e})"));
        }
        if let Some(by) = &self.by {
            out.push_str(&format!(", of what {by} makes of them or writes for them"));
        }
        if self.same {
            out.push_str(
                ", as before this migration: a write like theirs fails, and nothing about such \
                 rows was proven",
            );
        } else if self.by.is_some() || self.error.is_some() {
            out.push_str(
                ": once this migration has run, a write like theirs fails, so check that it should",
            );
        } else {
            out.push_str(&format!(
                ": on a database where {table} holds such rows, a later write to one of them \
                 fails, so look for them first{own}"
            ));
        }
        if let Some(triggers) = &self.unknown {
            out.push_str(&format!(
                "; whether {triggers} or the row itself is why couldn't be told"
            ));
        }
        let none = match (self.inserts, self.updates) {
            (Some((n, all)), _) => n == all,
            (None, Some((n, all))) => n == all && self.by.is_none() && self.error.is_none(),
            (None, None) => false,
        };
        if none {
            out.push_str(&none_left(table, 0));
        }
        out
    }
}

/// How to go on from a trigger that refuses every row, `on_purpose` when it
/// raises the error itself, and on an `update`.
pub(crate) fn way(on_purpose: bool, update: bool) -> String {
    let mut out = "change the trigger's function so that the rows it should take go through, in \
                   this migration when it makes or changes the trigger, and otherwise first, in a \
                   migration of your own, written with makemigrations --empty"
        .to_owned();
    if on_purpose {
        out.push_str(if update {
            "; if the trigger is there to refuse every update, let one that changes nothing \
             through, with WHEN (OLD.* IS DISTINCT FROM NEW.*) on the trigger"
        } else {
            "; to refuse every insert on purpose, revoke INSERT from the roles that write, in \
             place of the trigger"
        });
    }
    out
}

/// Runs `sql` in the transaction `client` is in, its deferred checks too,
/// and takes it back: why it's refused, if it is.
async fn trial(client: &Client, sql: &str) -> Result<Option<Box<DbError>>> {
    let ran = client
        .batch_execute(&format!("SAVEPOINT morm_trial; {sql}; {CHECK_NOW}"))
        .await;
    let why = match ran {
        Ok(()) => None,
        Err(e) => match e.as_db_error() {
            Some(d) => Some(Box::new(d.clone())),
            None => return Err(Error::Postgres(Box::new(e))),
        },
    };
    client
        .batch_execute("ROLLBACK TO SAVEPOINT morm_trial; RELEASE SAVEPOINT morm_trial")
        .await?;
    Ok(why)
}

/// What a database's tables refuse and fire, `now`, and the constraints it
/// had before the migration, `was`.
struct Rules<'k> {
    was: &'k Constraints,
    now: &'k Guards,
}

impl Rules<'_> {
    /// What refused `sql`, a write to `table`, with `error`.
    async fn failed(
        &self,
        client: &Client,
        table: &QualifiedName,
        sql: &str,
        error: Box<DbError>,
    ) -> Result<Failed> {
        let why = refusal(&error, self.was, &self.now.constraints);
        let raised = self.now.triggers.raised(&error);
        let (fault, unable) = if raised.is_none() && !self.now.triggers.tables.contains_key(table) {
            (plain(why.as_ref().map(|w| w.added)), None)
        } else {
            client.batch_execute("SAVEPOINT morm_fault").await?;
            let fault = self.fault(client, sql, &error).await;
            client
                .batch_execute("ROLLBACK TO SAVEPOINT morm_fault; RELEASE SAVEPOINT morm_fault")
                .await?;
            fault?
        };
        let what = match (&why, raised) {
            (Some(why), _) => why.what.clone(),
            (None, Some(f)) => format!("an error in the trigger function {f}"),
            (None, None) => "an error".to_owned(),
        };
        Ok(Failed {
            fault,
            what,
            added: why.is_some_and(|w| w.added),
            error,
            unable,
        })
    }

    /// [`Rules::failed`]'s fault, leaving every trigger off. A row that goes
    /// in only with a trigger's help is refused by another constraint
    /// without it: those are dropped one by one, until the row goes in or
    /// the same one refuses it.
    async fn fault(
        &self,
        client: &Client,
        sql: &str,
        error: &DbError,
    ) -> Result<(Fault, Option<String>)> {
        let constraints = &self.now.constraints;
        let why = refusal(error, self.was, constraints);
        let raised = self.now.triggers.raised(error).is_some();
        let otherwise = if raised {
            Fault::Trigger
        } else {
            plain(why.as_ref().map(|w| w.added))
        };
        if let Some(e) = self.now.triggers.silence(client).await? {
            return Ok(match otherwise {
                Fault::Itself(_) | Fault::Other => (Fault::Unknown, Some(e)),
                known => (known, None),
            });
        }
        for _ in 0..50 {
            let Some(e) = trial(client, sql).await? else {
                return Ok((Fault::Trigger, None));
            };
            let Some(alone) = refusal(&e, self.was, constraints) else {
                return Ok((otherwise, None));
            };
            if alone.added || why.as_ref() == Some(&alone) {
                return Ok((Fault::Itself(alone.added), None));
            }
            let Some((table, drop)) = constraints.unbind(&e) else {
                return Ok((otherwise, None));
            };
            let owner = constraints.owners.get(&table).map_or("", String::as_str);
            if as_owner(client, owner, &drop).await?.is_some() {
                return Ok((otherwise, None));
            }
        }
        Ok((otherwise, None))
    }

    /// Updates each row `table` holds, and takes each back.
    async fn updates(
        &self,
        client: &Client,
        schema: &Schema,
        table: &QualifiedName,
    ) -> Result<Way> {
        let Some(sql) = schema
            .tables
            .get(table)
            .and_then(|t| proof::update(table, t))
        else {
            return Ok(Way::default());
        };
        // An up may have written any number of its own.
        let rows = client
            .query(
                &format!(
                    "SELECT tableoid, ctid::text FROM {} ORDER BY tableoid, ctid LIMIT 1000",
                    proof::qualified(table)
                ),
                &[],
            )
            .await?;
        let mut way = Way {
            all: rows.len(),
            failed: Vec::new(),
        };
        if trial(client, &sql).await?.is_none() {
            return Ok(way);
        }
        for r in rows {
            let (part, at): (u32, String) = (r.get(0), r.get(1));
            let sql = format!("{sql} WHERE tableoid = {part}::pg_catalog.oid AND ctid = '{at}'");
            if let Some(e) = trial(client, &sql).await? {
                way.failed.push(self.failed(client, table, &sql, e).await?);
            }
        }
        Ok(way)
    }

    /// Row `i`'s refusal by a constraint the migration adds beside the rows
    /// `rest`, when they all go in with every trigger and rule off: what a
    /// trigger made of them meets there, such as two names with one slug.
    async fn beside(
        &self,
        client: &Client,
        rows: &[Row],
        rest: &[usize],
        i: usize,
    ) -> Result<Option<Failed>> {
        let sql = &rows[i].sql;
        let refused = async |quiet: bool| -> Result<Option<Box<DbError>>> {
            client.batch_execute("BEGIN").await?;
            let tried = async {
                if quiet && self.now.triggers.silence(client).await?.is_some() {
                    return Ok(None);
                }
                proof::place(client, rows, rest, true).await?;
                trial(client, sql).await
            }
            .await;
            client.batch_execute("ROLLBACK").await?;
            tried
        };
        let Some(error) = refused(false).await? else {
            return Ok(None);
        };
        let why = refusal(&error, self.was, &self.now.constraints).filter(|w| w.added);
        let Some(why) = why else {
            return Ok(None);
        };
        if refused(true).await?.is_some() {
            return Ok(None);
        }
        Ok(Some(Failed {
            fault: Fault::Trigger,
            what: why.what,
            added: true,
            error,
            unable: None,
        }))
    }

    /// Puts the rows `order` names in, each with its checks made at once, or
    /// all of them with the checks left to the end: those refused.
    async fn put_in(
        &self,
        client: &Client,
        rows: &[Row],
        order: &[usize],
        together: bool,
    ) -> Result<BTreeMap<usize, Box<DbError>>> {
        let refused = proof::place(client, rows, order, !together).await?;
        if together
            && let Some(e) = proof::in_savepoint(client, CHECK_NOW).await?
            && let Some(e) = e.as_db_error()
        {
            return Ok(order.iter().map(|i| (*i, Box::new(e.clone()))).collect());
        }
        Ok(refused.into_iter().map(|(i, r)| (i, r.last)).collect())
    }

    /// The tables with a trigger that may have a part in what's refused
    /// when every row of every table is written once: those with a row an
    /// update fails on, and with one an insert of which fails otherwise than
    /// by a constraint that refuses it with every trigger off too.
    async fn suspects(
        &self,
        client: &Client,
        schema: &Schema,
        rows: &[Row],
    ) -> Result<BTreeSet<QualifiedName>> {
        let watched = &self.now.triggers.tables;
        let mut out = BTreeSet::new();
        client.batch_execute("BEGIN").await?;
        let looked = async {
            let order: Vec<usize> = (0..rows.len()).collect();
            let refused = proof::place(client, rows, &order, true).await?;
            for table in watched.keys() {
                let all = schema
                    .tables
                    .get(table)
                    .and_then(|t| proof::update(table, t));
                if let Some(sql) = all
                    && trial(client, &sql).await?.is_some()
                {
                    out.insert(table.clone());
                }
            }
            let may = self.now.triggers.silence(client).await?.is_none();
            for (i, r) in &refused {
                let table = &rows[*i].table;
                if !watched.contains_key(table) || out.contains(table) {
                    continue;
                }
                let why = |e: &DbError| refusal(e, self.was, &self.now.constraints);
                let first = why(&r.first);
                let alone = match &first {
                    Some(f) if may && !f.added => trial(client, &rows[*i].sql).await?,
                    _ => None,
                };
                if alone.and_then(|e| why(&e)).is_none_or(|a| Some(a) != first) {
                    out.insert(table.clone());
                }
            }
            Ok::<_, Error>(())
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        looked?;
        Ok(out)
    }

    /// Writes the rows of `table` among `rows`, in every way the module's
    /// description gives, and takes them back.
    async fn outcome(
        &self,
        client: &Client,
        schema: &Schema,
        rows: &[Row],
        table: &QualifiedName,
    ) -> Result<Outcome> {
        let (mine, others): (Vec<usize>, Vec<usize>) =
            (0..rows.len()).partition(|i| rows[*i].table == *table);
        // Each way to put them in, and whether every check waits for the
        // last one.
        let mut ways = vec![([&others[..], &mine].concat(), false)];
        let mut apart: BTreeSet<QualifiedName> = BTreeSet::new();
        let mut went: BTreeSet<usize> = BTreeSet::new();
        let mut best = (0, ways[0].clone());
        let mut updates: Option<Way> = None;
        let mut at = 0;
        while let Some((order, together)) = ways.get(at).cloned() {
            client.batch_execute("BEGIN").await?;
            let tried = async {
                let refused = self.put_in(client, rows, &order, together).await?;
                let way = self.updates(client, schema, table).await?;
                Ok::<_, Error>((refused, way))
            }
            .await;
            client.batch_execute("ROLLBACK").await?;
            let (refused, way) = tried?;
            let here: BTreeSet<usize> = mine
                .iter()
                .filter(|i| !refused.contains_key(i))
                .copied()
                .collect();
            if here.len() > best.0 {
                best = (here.len(), (order, together));
            }
            went.extend(here);
            if updates
                .as_ref()
                .is_none_or(|u| u.all == 0 || way.all > 0 && way.passed() > u.passed())
            {
                updates = Some(way);
            }
            if went.len() == mine.len() && updates.as_ref().is_some_and(|u| u.failed.is_empty()) {
                break;
            }
            if at == 0 {
                ways.push(([&mine[..], &others].concat(), false));
                if self.now.constraints.deferrable {
                    ways.push(([&others[..], &mine].concat(), true));
                }
            }
            for e in mine.iter().filter_map(|i| refused.get(i)) {
                let (Some(s), Some(t)) = (e.schema(), e.table()) else {
                    continue;
                };
                let on = QualifiedName::new(s, t);
                if on != *table && apart.insert(on.clone()) {
                    let rest = others.iter().filter(|i| rows[**i].table != on);
                    ways.push((rest.chain(&mine).copied().collect(), false));
                }
            }
            at += 1;
        }
        let mut inserts = Way {
            all: mine.len(),
            failed: Vec::new(),
        };
        // One still out may only have met another of the table's rows, which
        // took its key: it goes before them. One that only then goes in, and
        // that a constraint the migration adds keeps out beside them for
        // what a trigger makes of it, is left out all the same.
        let (order, together) = best.1;
        let late: Vec<usize> = mine.iter().filter(|i| !went.contains(i)).copied().collect();
        for i in late {
            let mut ahead: Vec<usize> = order.iter().filter(|o| **o != i).copied().collect();
            let place = ahead
                .iter()
                .position(|o| rows[*o].table == *table)
                .unwrap_or(ahead.len());
            ahead.insert(place, i);
            client.batch_execute("BEGIN").await?;
            let tried = self.put_in(client, rows, &ahead, together).await;
            client.batch_execute("ROLLBACK").await?;
            if tried?.contains_key(&i) {
                continue;
            }
            went.insert(i);
            if !together {
                let rest: Vec<usize> = order.iter().filter(|o| **o != i).copied().collect();
                let beside = self.beside(client, rows, &rest, i).await?;
                inserts.failed.extend(beside);
            }
        }
        if went.len() < mine.len() {
            let first: Vec<usize> = order
                .iter()
                .filter(|i| rows[**i].table != *table)
                .copied()
                .collect();
            client.batch_execute("BEGIN").await?;
            let tried = async {
                proof::place(client, rows, &first, true).await?;
                for i in mine.iter().filter(|i| !went.contains(i)) {
                    let sql = &rows[*i].sql;
                    if let Some(e) = trial(client, sql).await? {
                        let failed = self.failed(client, table, sql, e).await?;
                        inserts.failed.push(failed);
                    }
                }
                Ok::<_, Error>(())
            }
            .await;
            client.batch_execute("ROLLBACK").await?;
            tried?;
        }
        Ok(Outcome {
            inserts,
            updates: updates.unwrap_or_default(),
        })
    }
}

/// The fault of a constraint, when there's one and `added` says whether the
/// migration adds it, that no trigger has a part in.
fn plain(added: Option<bool>) -> Fault {
    added.map_or(Fault::Other, Fault::Itself)
}

impl Ground<'_> {
    /// Writes after the up, on `client`'s database, which holds the rows
    /// that came through it, and on one that held none: the refusals. What's
    /// left out goes to `made`. `schema` is the one the up leaves.
    pub(crate) async fn writes(
        &mut self,
        client: &Client,
        made: &mut MadeUp,
        schema: &Schema,
        fill: &proof::Fill<'_>,
    ) -> Result<Vec<String>> {
        made.writes.clear();
        // Each column's values are checked before a transaction, which a
        // value its type refuses would abort.
        let rows = proof::rows(client, schema, fill, &[]).await;
        proof::past_made_up(client).await?;
        let watched = Ground::watched(client).await?;
        client.batch_execute("BEGIN").await?;
        let first = first(client, schema, &rows).await;
        client.batch_execute("ROLLBACK").await?;
        let (stuck, mut odd) = first?;
        if !watched && stuck.is_empty() && odd.is_empty() {
            return Ok(Vec::new());
        }
        let Some(known) = self.ends().await? else {
            return Ok(vec![
                "the up fails on a database that holds no rows, though it works with the proof's"
                    .to_owned(),
            ]);
        };
        let rules = Rules {
            was: &known.before.constraints,
            now: &known.after,
        };
        let mut found: Vec<(QualifiedName, Kind, Way)> = Vec::new();
        client.batch_execute("BEGIN").await?;
        let tried = async {
            for table in stuck {
                let way = rules.updates(client, schema, &table).await?;
                found.push((table, Kind::Update, way));
            }
            Ok::<_, Error>(())
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        tried?;
        if let Some(ended) = &self.ended {
            let client = ended.session().client();
            proof::past_made_up(client).await?;
            odd.extend(rules.suspects(client, schema, &rows).await?);
            for table in odd {
                let o = rules.outcome(client, schema, &rows, &table).await?;
                found.push((table.clone(), Kind::Insert, o.inserts));
                found.push((table, Kind::Update, o.updates));
            }
        }
        let mut before: BTreeMap<QualifiedName, Option<Outcome>> = BTreeMap::new();
        let mut refusals = Vec::new();
        for (table, kind, way) in found {
            if way.failed.iter().all(|f| skipped(kind, f.fault)) {
                continue;
            }
            if !before.contains_key(&table) {
                let was = self.before(&known, made, &table).await?;
                before.insert(table.clone(), was);
            }
            let was = before.get(&table).and_then(Option::as_ref);
            let refused = judge(&table, kind, &way, was, &known);
            if let Some(refusal) = refused {
                if !refusals.contains(&refusal) {
                    refusals.push(refusal);
                }
                continue;
            }
            // Updates of the rows that came through the up come first, and
            // aren't counted again with those inserted after it.
            let counted: BTreeSet<String> = made
                .writes
                .iter()
                .filter(|l| l.table == table && l.count(kind).is_some())
                .map(|l| l.what.clone())
                .collect();
            for f in way.failed.iter() {
                if skipped(kind, f.fault) || counted.contains(&f.what) {
                    continue;
                }
                let met = was.is_some_and(|was| was.met(f.error.code().code()));
                leave(&mut made.writes, &table, kind, way.all, f, met, &known);
            }
        }
        Ok(refusals)
    }

    /// Whether `client`'s database has a trigger or a rule someone wrote.
    async fn watched(client: &Client) -> Result<bool> {
        Ok(!crate::rows::Triggers::read(client).await?.none())
    }

    /// What came of the same writes before the migration, to the table it
    /// leaves as `table`; `None` for one it makes.
    async fn before(
        &mut self,
        known: &Known,
        made: &MadeUp,
        table: &QualifiedName,
    ) -> Result<Option<Outcome>> {
        let oid = known.after.constraints.tables.get(table);
        let Some(was) = oid.and_then(|o| known.before.constraints.name(*o)) else {
            return Ok(None);
        };
        let client = self.bench(known).await?.session().client();
        let rules = Rules {
            was: &known.before.constraints,
            now: &known.before,
        };
        proof::past_made_up(client).await?;
        let outcome = rules.outcome(client, &known.was, made.rows(), was).await?;
        Ok(Some(outcome))
    }
}

/// A quick look at every table in the transaction `client` is in: those
/// with a row an update of them all fails on, and those an insert into fails
/// on something other than a constraint.
async fn first(
    client: &Client,
    schema: &Schema,
    rows: &[Row],
) -> Result<(Vec<QualifiedName>, BTreeSet<QualifiedName>)> {
    let mut stuck = Vec::new();
    for (name, table) in &schema.tables {
        if let Some(sql) = proof::update(name, table)
            && trial(client, &sql).await?.is_some()
        {
            stuck.push(name.clone());
        }
    }
    let order: Vec<usize> = (0..rows.len()).collect();
    let odd = proof::place(client, rows, &order, true)
        .await?
        .into_iter()
        .filter(|(_, r)| !proof::integrity(Some(r.last.code())))
        .map(|(i, _)| rows[i].table.clone())
        .collect();
    Ok((stuck, odd))
}

/// Whether a refusal says nothing: an insert a constraint refuses itself,
/// such as a second row with one key, or one the up's own run named.
fn skipped(kind: Kind, fault: Fault) -> bool {
    kind == Kind::Insert && matches!(fault, Fault::Itself(_))
}

/// The proof's failure, when what came of the writes to `table` is one:
/// `was` is what came of them before the migration, `None` for a table it
/// makes.
fn judge(
    table: &QualifiedName,
    kind: Kind,
    way: &Way,
    was: Option<&Outcome>,
    known: &Known,
) -> Option<String> {
    let doing = match kind {
        Kind::Insert => format!("inserting a row into {table}"),
        Kind::Update => format!("updating {table}'s rows"),
    };
    let fails = |f: &Failed| format!("{doing} after the up failed: {}", error_text(&f.error));
    let of = |kinds: &[Fault]| way.failed.iter().find(|f| kinds.contains(&f.fault));
    if way.passed() == 0 {
        let (took, could) = match was {
            Some(was) => (
                was.way(kind).passed() > 0,
                "though some could before this migration",
            ),
            // One made to refuse a kind of write raises the error itself.
            None => (
                !way.failed.iter().all(|f| deliberate(&f.error)),
                "which this migration makes",
            ),
        };
        let written = match kind {
            Kind::Insert => "inserted into",
            Kind::Update => "updated in",
        };
        if took && let Some(f) = of(&[Fault::Trigger]) {
            let triggers = known.after.triggers.on(table);
            let (why, or) = if proof::integrity(Some(f.error.code())) && !deliberate(&f.error) {
                (
                    format!(
                        "{} refuses what {triggers} makes of each row or writes for it",
                        f.what
                    ),
                    ", or change the constraint so that it takes that",
                )
            } else {
                (format!("{triggers} fails on each"), "")
            };
            return Some(format!(
                "{}; no row the proof made up can be {written} {table}, {could}: {why}; {}{or}",
                fails(f),
                way_of(kind, &f.error)
            ));
        }
        if took
            && was.is_some()
            && let Some(f) = of(&[Fault::Unknown])
        {
            return Some(format!(
                "{}; no row the proof made up can be {written} {table}, {could}, and whether {} is \
                 why couldn't be told, since the scratch role may not turn it off ({}): give the \
                 role what it lacks, or set one that has it, such as a superuser of a scratch \
                 server of your own, and run makemigrations again",
                fails(f),
                known.after.triggers.on(table),
                f.unable.as_deref().unwrap_or_default()
            ));
        }
        if took && let Some(f) = of(&[Fault::Other]) {
            return Some(fails(f));
        }
    }
    // Nothing explains it: new, unless the same was refused before.
    let own = match kind {
        Kind::Insert => of(&[Fault::Other]),
        Kind::Update => of(&[Fault::Other, Fault::Itself(false)]),
    }?;
    was.is_some_and(|was| !was.met(own.error.code().code()))
        .then(|| fails(own))
}

fn way_of(kind: Kind, e: &DbError) -> String {
    way(deliberate(e), kind == Kind::Update)
}

/// Adds `f`, a write of one of `all` rows to `table`, to what's left out;
/// `met` when its error was there before the migration.
fn leave(
    left: &mut Vec<Left>,
    table: &QualifiedName,
    kind: Kind,
    all: usize,
    f: &Failed,
    met: bool,
    known: &Known,
) {
    let at = left
        .iter()
        .position(|l| l.table == *table && l.what == f.what)
        .unwrap_or_else(|| {
            let constraint = f.what.starts_with("the ");
            left.push(Left {
                table: table.clone(),
                what: f.what.clone(),
                error: (!constraint).then(|| error_text(&f.error)),
                by: None,
                unknown: None,
                inserts: None,
                updates: None,
                same: met
                    && !f.added
                    && known.before.triggers.bodies == known.after.triggers.bodies,
            });
            left.len() - 1
        });
    let l = &mut left[at];
    let triggers = known.after.triggers.on(table);
    match f.fault {
        Fault::Trigger if l.error.is_none() => l.by = Some(triggers),
        Fault::Unknown => {
            l.unknown = Some(match &f.unable {
                Some(e) => format!("{triggers}, which the scratch role may not turn off ({e}),"),
                None => triggers,
            });
        }
        _ => {}
    }
    let count = match kind {
        Kind::Insert => &mut l.inserts,
        Kind::Update => &mut l.updates,
    };
    count.get_or_insert((0, all)).0 += 1;
}
