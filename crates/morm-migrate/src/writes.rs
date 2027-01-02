//! What writes after the up come to (R-0593): every row the proof holds is
//! updated, and rows made up for the schema the up leaves are inserted,
//! updated and changed, so a trigger the migration breaks fails on scratch
//! and not in production.
//!
//! The rule is `rows`': a row that can't be written is left out and named,
//! and the proof fails only when a trigger leaves a table no row to write,
//! or when something no new constraint and no trigger explains stops a write
//! that worked before the up. What's tried, and no more:
//!
//! - a [`Rules::round`]: the rows of every table are put in together, and
//!   then, for each table with a trigger, each row is updated to what it
//!   holds and changed to what the next one holds. A change that's refused
//!   is named and never fails the proof, since its value is made up;
//! - another round for a table whose trigger writes what another table's
//!   made-up rows hold already, without those; and one with only the tables
//!   its rows reference, when none of them went in or none was updated.
//!
//! A trigger is told from the row by trying the row with every trigger and
//! rule off ([`Fault`]). A write no trigger refuses but that wrote nothing
//! is named too.

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::Client;
use tokio_postgres::error::{DbError, SqlState};

use crate::error::Result;
use crate::proof::{self, Row, trial};
use crate::rows::{
    Constraints, Ground, Guards, Known, MadeUp, Progress, as_owner, deliberate, error_text,
    none_left, refusal,
};
use crate::schema::{QualifiedName, Schema};

/// Whether a trigger that raises an error of its own for every row the proof
/// made up fails the proof, on a table that took some before. With the owner
/// (step 32's check 6, S32-57): `false` names it instead, as on a table the
/// migration makes.
const OWN_ERROR_FAILS: bool = true;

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
    /// How many wrote no row, with no error.
    dropped: usize,
}

impl Way {
    fn passed(&self) -> usize {
        self.all - self.failed.len()
    }

    /// How many a trigger refused, or an error no constraint gave.
    fn refused(&self) -> usize {
        let itself = |f: &&Failed| !matches!(f.fault, Fault::Itself(_));
        self.failed.iter().filter(itself).count()
    }
}

/// A kind of write: a row put in, one updated to what it holds, and one
/// changed to what the next one holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Insert,
    Update,
    Change,
}

const KINDS: [Kind; 3] = [Kind::Insert, Kind::Update, Kind::Change];

impl Kind {
    fn done(self) -> &'static str {
        match self {
            Kind::Insert => "inserted",
            Kind::Update => "updated",
            Kind::Change => "changed",
        }
    }

    /// Whether a refusal says nothing of it: an insert a constraint refuses
    /// itself, such as a second row with one key, or one the up's own run
    /// named; and a change that a made-up value is why of, such as one that
    /// gives two rows one slug.
    fn skips(self, f: &Failed) -> bool {
        match self {
            Kind::Insert => matches!(f.fault, Fault::Itself(_)),
            Kind::Update => false,
            Kind::Change => f.fault != Fault::Trigger || clash(&f.error),
        }
    }
}

/// What came of writing a table's rows, by [`Kind`].
#[derive(Clone, Debug, Default)]
struct Outcome([Way; 3]);

impl Outcome {
    fn way(&self, kind: Kind) -> &Way {
        &self.0[kind as usize]
    }

    /// Whether a write was refused with `code`.
    fn met(&self, code: &str) -> bool {
        let mut all = self.0.iter().flat_map(|w| &w.failed);
        all.any(|f| f.error.code().code() == code)
    }

    /// The tables but `table` whose rows hold already what a trigger writes
    /// there.
    fn taken(&self, table: &QualifiedName) -> BTreeSet<QualifiedName> {
        self.0
            .iter()
            .flat_map(|w| &w.failed)
            .filter(|f| f.fault == Fault::Trigger && clash(&f.error))
            .filter_map(|f| Some(QualifiedName::new(f.error.schema()?, f.error.table()?)))
            .filter(|t| t != table)
            .collect()
    }
}

/// Whether `e` is that another row holds the key already.
fn clash(e: &DbError) -> bool {
    [SqlState::UNIQUE_VIOLATION, SqlState::EXCLUSION_VIOLATION].contains(e.code())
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
    /// How many, of how many, by [`Kind`].
    counts: [Option<(usize, usize)>; 3],
    /// The same of every row a trigger or an error refused before the
    /// migration, when the table was there.
    before: Option<[(usize, usize); 3]>,
}

impl Left {
    /// The line the run prints, with what a hand-written migration's adds.
    pub(crate) fn note(&self, own: &str) -> String {
        let table = &self.table;
        let some = || {
            KINDS
                .into_iter()
                .filter(|k| self.counts[*k as usize].is_some())
        };
        let of = |k: Kind, (n, all): (usize, usize)| format!("{n} of {all} when {}", k.done());
        let counts: Vec<String> = some()
            .map(|k| of(k, self.counts[k as usize].unwrap_or_default()))
            .collect();
        let mut out = format!(
            "rows made up for {table} left out after the up, {}, refused by {}",
            counts.join(" and "),
            self.what
        );
        if let Some(e) = &self.error {
            out.push_str(&format!(" ({e})"));
        }
        if let Some(by) = &self.by {
            out.push_str(&format!(", of what {by} makes of them or writes for them"));
        }
        if self.by.is_some() || self.error.is_some() {
            out.push_str(
                ": once this migration has run, a write like theirs fails, so check that it should",
            );
        } else {
            out.push_str(&format!(
                ": on a database where {table} holds such rows, a later write to one of them \
                 fails, so look for them first{own}"
            ));
        }
        if let Some(before) = &self.before {
            let was: Vec<String> = some().map(|k| of(k, before[k as usize])).collect();
            out.push_str(&format!(
                "; before this migration, its triggers or an error refused {}",
                was.join(" and ")
            ));
        }
        if let Some(triggers) = &self.unknown {
            out.push_str(&format!(
                "; whether {triggers} or the row itself is why couldn't be told"
            ));
        }
        if self.counts[0].is_some_and(|(n, all)| n == all) {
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
            "; if it's there to refuse every update, give the update a trigger of its own, AFTER \
             UPDATE, FOR EACH ROW WHEN (OLD::text IS DISTINCT FROM NEW::text), so that one that \
             changes nothing goes through, and leave any other event to the one it has"
        } else {
            "; if it's there to refuse every insert, revoke INSERT from the roles that write, in \
             place of the trigger"
        });
    }
    out
}

/// What a database's tables refuse and fire, `now`, and the constraints it
/// had before the migration, `was`.
struct Rules<'k> {
    was: &'k Constraints,
    now: &'k Guards,
}

/// A write that was refused, before what refused it is known.
struct Refused {
    table: QualifiedName,
    kind: Kind,
    sql: String,
    error: Box<DbError>,
}

impl Rules<'_> {
    /// What refused each of `refused`, in the transaction `client` is in,
    /// whose rows are in.
    async fn blame(
        &self,
        client: &Client,
        refused: Vec<Refused>,
    ) -> Result<Vec<(Refused, Failed)>> {
        if refused.is_empty() {
            return Ok(Vec::new());
        }
        client.batch_execute("SAVEPOINT morm_blame").await?;
        let found = async {
            let unable = self.now.triggers.silence(client).await?;
            let mut out = Vec::new();
            for r in refused {
                let failed = self.failed(client, &r, unable.as_ref()).await?;
                out.push((r, failed));
            }
            Ok(out)
        }
        .await;
        client
            .batch_execute("ROLLBACK TO SAVEPOINT morm_blame; RELEASE SAVEPOINT morm_blame")
            .await?;
        found
    }

    /// What refused `r`, with every trigger off, or `unable` saying why
    /// they aren't.
    async fn failed(
        &self,
        client: &Client,
        r: &Refused,
        unable: Option<&String>,
    ) -> Result<Failed> {
        let why = refusal(&r.error, self.was, &self.now.constraints);
        let raised = self.now.triggers.raised(&r.error);
        let added = why.as_ref().is_some_and(|w| w.added);
        let otherwise = match (&why, raised) {
            (_, Some(_)) => Fault::Trigger,
            (Some(_), None) => Fault::Itself(added),
            (None, None) => Fault::Other,
        };
        let watched = raised.is_some() || self.now.triggers.tables.contains_key(&r.table);
        let fault = match (watched, unable, otherwise) {
            (false, ..) | (_, Some(_), Fault::Trigger) => otherwise,
            (_, Some(_), _) => Fault::Unknown,
            (_, None, _) => {
                client.batch_execute("SAVEPOINT morm_fault").await?;
                let fault = self.alone(client, r, otherwise).await;
                client
                    .batch_execute("ROLLBACK TO SAVEPOINT morm_fault; RELEASE SAVEPOINT morm_fault")
                    .await?;
                fault?
            }
        };
        Ok(Failed {
            what: match (&why, raised) {
                (Some(why), _) => why.what.clone(),
                (None, Some(f)) => format!("an error in the trigger function {f}"),
                (None, None) => "an error".to_owned(),
            },
            added,
            error: r.error.clone(),
            unable: unable.filter(|_| fault == Fault::Unknown).cloned(),
            fault,
        })
    }

    /// [`Rules::failed`]'s fault, with every trigger off. A row that goes in
    /// only with a trigger's help is refused by another constraint without
    /// it: those are dropped one by one, until the row goes in or the same
    /// one refuses it.
    async fn alone(&self, client: &Client, r: &Refused, otherwise: Fault) -> Result<Fault> {
        let constraints = &self.now.constraints;
        let why = refusal(&r.error, self.was, constraints);
        for _ in 0..50 {
            let Err(e) = trial(client, &r.sql).await? else {
                return Ok(Fault::Trigger);
            };
            let Some(alone) = refusal(&e, self.was, constraints) else {
                break;
            };
            if alone.added || why.as_ref() == Some(&alone) {
                return Ok(Fault::Itself(alone.added));
            }
            let Some((table, drop)) = constraints.unbind(&e) else {
                break;
            };
            let owner = constraints.owners.get(&table).map_or("", String::as_str);
            if as_owner(client, owner, &drop).await?.is_some() {
                break;
            }
        }
        Ok(otherwise)
    }

    /// Updates each row `table` holds, to what it holds or, for
    /// [`Kind::Change`], to what the next one that differs holds, and takes
    /// each back. Those refused go to `refused`.
    async fn update(
        &self,
        client: &Client,
        schema: &Schema,
        table: &QualifiedName,
        kind: Kind,
        refused: &mut Vec<Refused>,
    ) -> Result<Way> {
        let Some(t) = schema.tables.get(table) else {
            return Ok(Way::default());
        };
        let on = proof::qualified(table);
        let keys = self.now.constraints.keys(table);
        let free: Vec<String> = t
            .columns
            .iter()
            .filter(|(n, c)| c.generated.is_none() && c.identity.is_none() && !keys.contains(*n))
            .map(|(n, _)| proof::quote(n))
            .collect();
        let free = free.join(", ");
        // An up may have written any number of its own.
        let rows: Vec<(u32, String, String)> = client
            .query(
                &format!(
                    "SELECT tableoid, ctid::text, pg_catalog.md5(ROW({free})::text) FROM {on} \
                     ORDER BY tableoid, ctid LIMIT 1000"
                ),
                &[],
            )
            .await?
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2)))
            .collect();
        let at = |(part, at, _): &(u32, String, String)| {
            format!("tableoid = {part}::pg_catalog.oid AND ctid = '{at}'")
        };
        let each: Vec<String> = if kind == Kind::Change {
            let next = |i: usize| {
                let later = rows[i + 1..].iter().chain(&rows[..i]);
                later.into_iter().find(|n| n.2 != rows[i].2)
            };
            (0..rows.len())
                .filter_map(|i| {
                    let (this, next) = (at(&rows[i]), at(next(i)?));
                    Some(format!(
                        "UPDATE {on} SET ({free}) = (SELECT {free} FROM {on} WHERE {next}) \
                         WHERE {this}"
                    ))
                })
                .collect()
        } else {
            let Some(sql) = proof::update(table, t) else {
                return Ok(Way::default());
            };
            let each = rows.iter().map(|r| format!("{sql} WHERE {}", at(r)));
            each.collect()
        };
        let mut way = Way {
            all: each.len(),
            ..Way::default()
        };
        // A trigger may drop an update that changes nothing.
        let dropped = |n: u64| usize::from(n == 0 && kind == Kind::Change);
        if let Some(wrote) = proof::trials(client, &each).await? {
            way.dropped = wrote.into_iter().map(dropped).sum();
            return Ok(way);
        }
        for sql in each {
            match trial(client, &sql).await? {
                Ok(n) => way.dropped += dropped(n),
                Err(error) => refused.push(Refused {
                    table: table.clone(),
                    kind,
                    sql,
                    error,
                }),
            }
        }
        Ok(way)
    }

    /// Puts the rows `order` names in, then updates and changes those of
    /// each table in `tables`, and takes everything back: what came of each
    /// of those tables, and of any other that refuses a row for no
    /// constraint.
    async fn round(
        &self,
        client: &Client,
        schema: &Schema,
        rows: &[Row],
        order: &[usize],
        tables: &BTreeSet<QualifiedName>,
    ) -> Result<BTreeMap<QualifiedName, Outcome>> {
        client.batch_execute("BEGIN").await?;
        let tried = async {
            let placed = proof::place(client, rows, order).await?;
            let odd = placed
                .refused
                .iter()
                .filter(|(_, e)| !proof::integrity(Some(e.code())))
                .map(|(i, _)| &rows[*i].table);
            let mut out: BTreeMap<QualifiedName, Outcome> = tables
                .iter()
                .chain(odd)
                .map(|t| (t.clone(), Outcome::default()))
                .collect();
            let mut refused = Vec::new();
            for i in order {
                let Some(o) = out.get_mut(&rows[*i].table) else {
                    continue;
                };
                o.0[0].all += 1;
                o.0[0].dropped += usize::from(placed.dropped.contains(i));
                refused.extend(placed.refused.get(i).map(|error| Refused {
                    table: rows[*i].table.clone(),
                    kind: Kind::Insert,
                    sql: rows[*i].sql.clone(),
                    error: error.clone(),
                }));
            }
            for (table, o) in &mut out {
                for kind in [Kind::Update, Kind::Change] {
                    o.0[kind as usize] = self
                        .update(client, schema, table, kind, &mut refused)
                        .await?;
                }
            }
            for (r, f) in self.blame(client, refused).await? {
                if let Some(o) = out.get_mut(&r.table) {
                    o.0[r.kind as usize].failed.push(f);
                }
            }
            Ok(out)
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        tried
    }

    /// What came of writing the rows of `tables`, each in the rounds the
    /// module's description gives. `say` is told of each round past the
    /// first.
    async fn outcomes(
        &self,
        client: &Client,
        schema: &Schema,
        rows: &[Row],
        tables: &BTreeSet<QualifiedName>,
        say: Option<&Progress>,
    ) -> Result<BTreeMap<QualifiedName, Outcome>> {
        let all: Vec<usize> = (0..rows.len()).collect();
        let mut out = self.round(client, schema, rows, &all, tables).await?;
        for (table, best) in &mut out {
            let only = BTreeSet::from([table.clone()]);
            let again = async |order: Vec<usize>| -> Result<Outcome> {
                if let Some(say) = say {
                    say(&format!(
                        "trying the rows made up for {table} again, apart from other tables' \
                         rows that may be why its triggers refuse them"
                    ));
                }
                let mut o = self.round(client, schema, rows, &order, &only).await?;
                Ok(o.remove(table).unwrap_or_default())
            };
            let passed = |o: &Outcome| o.0.iter().map(Way::passed).sum::<usize>();
            let mut apart = BTreeSet::new();
            loop {
                let more = best.taken(table);
                if more.is_subset(&apart) {
                    break;
                }
                apart.extend(more);
                let order = all.iter().filter(|i| !apart.contains(&rows[**i].table));
                let o = again(order.copied().collect()).await?;
                if passed(&o) <= passed(best) {
                    break;
                }
                *best = o;
            }
            let none = |w: &Way| w.passed() == 0 && w.refused() > 0;
            if none(best.way(Kind::Insert)) || none(best.way(Kind::Update)) {
                let needs = self.now.constraints.needs(table);
                let order = all.iter().filter(|i| needs.contains(&rows[**i].table));
                let o = again(order.copied().collect()).await?;
                if passed(&o) > passed(best) {
                    *best = o;
                }
            }
        }
        Ok(out)
    }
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
        made.unseen.clear();
        // Each column's values are checked before a transaction, which a
        // value its type refuses would abort.
        let rows = proof::rows(client, schema, fill, &[]).await;
        proof::past_made_up(client).await?;
        let watched = !crate::rows::Triggers::read(client).await?.none();
        client.batch_execute("BEGIN").await?;
        let first = first(client, schema, &rows, watched).await;
        client.batch_execute("ROLLBACK").await?;
        let (stuck, odd) = first?;
        if !watched && stuck.is_empty() && !odd {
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
        // Updates of the rows that came through the up come first, and
        // aren't counted again with those inserted after it. They never say
        // alone that a trigger refuses every row: they're beside every other
        // table's, which the rounds after them set apart.
        let mut found: Vec<(QualifiedName, Kind, Way)> = Vec::new();
        client.batch_execute("BEGIN").await?;
        let tried = async {
            for table in stuck {
                let mut refused = Vec::new();
                let mut way = rules
                    .update(client, schema, &table, Kind::Update, &mut refused)
                    .await?;
                let blamed = rules.blame(client, refused).await?;
                way.failed = blamed.into_iter().map(|(_, f)| f).collect();
                let taken = |f: &Failed| f.fault == Fault::Trigger && clash(&f.error);
                way.failed.retain(|f| !taken(f));
                found.push((table, Kind::Update, way));
            }
            Ok::<_, crate::error::Error>(())
        }
        .await;
        client.batch_execute("ROLLBACK").await?;
        tried?;
        let say = self.progress.clone();
        let say = say.as_ref();
        if let Some(ended) = &self.ended {
            let client = ended.session().client();
            proof::past_made_up(client).await?;
            let on = known.after.triggers.tables.keys();
            let tables = on.filter(|t| schema.tables.contains_key(*t)).cloned();
            let outcomes = rules
                .outcomes(client, schema, &rows, &tables.collect(), say)
                .await?;
            for (table, Outcome(ways)) in outcomes {
                found.extend(
                    KINDS
                        .into_iter()
                        .zip(ways)
                        .map(|(k, w)| (table.clone(), k, w)),
                );
            }
        }
        // The same writes before the migration, to the tables it had.
        let asked: BTreeMap<QualifiedName, QualifiedName> = found
            .iter()
            .filter(|(_, kind, way)| way.dropped > 0 || !way.failed.iter().all(|f| kind.skips(f)))
            .filter_map(|(table, ..)| {
                let oid = known.after.constraints.tables.get(table)?;
                let was = known.before.constraints.name(*oid)?;
                Some((table.clone(), was.clone()))
            })
            .collect();
        let mut before = BTreeMap::new();
        if !asked.is_empty() {
            let client = self.bench(&known).await?.session().client();
            let rules = Rules {
                was: &known.before.constraints,
                now: &known.before,
            };
            proof::past_made_up(client).await?;
            let tables = asked.values().cloned().collect();
            before = rules
                .outcomes(client, &known.was, made.rows(), &tables, say)
                .await?;
        }
        let was = |table: &QualifiedName| asked.get(table).and_then(|t| before.get(t));
        let mut refusals = Vec::new();
        for (at, (table, kind, way)) in found.iter().enumerate() {
            let again = found[at + 1..]
                .iter()
                .any(|(t, k, _)| t == table && k == kind);
            let refused = judge(table, *kind, way, was(table), &known, !again);
            if let Some(refusal) = refused {
                if !refusals.contains(&refusal) {
                    refusals.push(refusal);
                }
                continue;
            }
            made.leave(table, *kind, way, was(table), &known);
        }
        Ok(refusals)
    }
}

/// A quick look at every table in the transaction `client` is in: those
/// with a row an update of them all fails on, and, when nothing is
/// `watched`, whether an insert fails on something other than a constraint.
async fn first(
    client: &Client,
    schema: &Schema,
    rows: &[Row],
    watched: bool,
) -> Result<(Vec<QualifiedName>, bool)> {
    let mut stuck = Vec::new();
    for (name, table) in &schema.tables {
        if let Some(sql) = proof::update(name, table)
            && trial(client, &sql).await?.is_err()
        {
            stuck.push(name.clone());
        }
    }
    if watched {
        return Ok((stuck, false));
    }
    // The rows that came through the up hold the same keys, and would be why
    // each of these is refused.
    let tables: Vec<String> = schema.tables.keys().map(proof::qualified).collect();
    if !tables.is_empty() {
        let sql = format!("TRUNCATE {} CASCADE", tables.join(", "));
        proof::in_savepoint(client, &sql).await?;
    }
    let order: Vec<usize> = (0..rows.len()).collect();
    let refused = proof::place(client, rows, &order).await?.refused;
    let odd = refused.values().any(|e| !proof::integrity(Some(e.code())));
    Ok((stuck, odd))
}

/// The proof's failure, when what came of the writes to `table` is one:
/// `was` is what came of them before the migration, `None` for a table it
/// makes, and `all` whether that none went through fails it.
fn judge(
    table: &QualifiedName,
    kind: Kind,
    way: &Way,
    was: Option<&Outcome>,
    known: &Known,
    all: bool,
) -> Option<String> {
    let (doing, written) = match kind {
        Kind::Insert => (format!("inserting a row into {table}"), "inserted into"),
        Kind::Update => (format!("updating {table}'s rows"), "updated in"),
        Kind::Change => return None,
    };
    let fails = |f: &Failed| format!("{doing} after the up failed: {}", error_text(&f.error));
    let of = |kinds: &[Fault]| way.failed.iter().find(|f| kinds.contains(&f.fault));
    if all && way.passed() == 0 {
        // One made to refuse a kind of write raises the error itself.
        let own = way.failed.iter().all(|f| deliberate(&f.error));
        let (took, could) = match was {
            Some(was) => (
                was.way(kind).passed() > 0 && (OWN_ERROR_FAILS || !own),
                "though some could before this migration",
            ),
            None => (!own, "which this migration makes"),
        };
        let triggers = known.after.triggers.on(table);
        if took && let Some(f) = of(&[Fault::Trigger]) {
            let on_purpose = deliberate(&f.error);
            let held = proof::integrity(Some(f.error.code())) && !on_purpose;
            let (why, or) = if held {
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
            let mut out = format!(
                "{}; no row the proof made up can be {written} {table}, {could}: {why}; {}{or}",
                fails(f),
                way_of(kind, &f.error)
            );
            if known.after.triggers.settings {
                out.push_str(
                    "; the proof sets no setting of yours, so a function that reads one needs \
                     current_setting('...', true) and a value for when that's NULL or empty",
                );
            }
            if on_purpose {
                out.push_str(
                    "; those are the rows the proof made up, and not every row there is: a \
                     trigger that's right to refuse them all is refused too, since nothing shows \
                     that it takes any",
                );
            }
            return Some(out);
        }
        if took
            && was.is_some()
            && let Some(f) = of(&[Fault::Unknown])
        {
            return Some(format!(
                "{}; no row the proof made up can be {written} {table}, {could}, and whether \
                 {triggers} is why couldn't be told, since the scratch role may not turn it off \
                 ({}): give the role what it lacks, or set one that has it, such as a superuser \
                 of a scratch server of your own, and run makemigrations again",
                fails(f),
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
        _ => of(&[Fault::Other, Fault::Itself(false)]),
    }?;
    was.is_some_and(|was| !was.met(own.error.code().code()))
        .then(|| fails(own))
}

fn way_of(kind: Kind, e: &DbError) -> String {
    way(deliberate(e), kind == Kind::Update)
}

impl MadeUp {
    /// Adds what of `way`, writes to `table`, was left out, and what of them
    /// shows nothing.
    fn leave(
        &mut self,
        table: &QualifiedName,
        kind: Kind,
        way: &Way,
        was: Option<&Outcome>,
        known: &Known,
    ) {
        let triggers = known.after.triggers.on(table);
        let at = kind as usize;
        let counted: BTreeSet<String> = self
            .writes
            .iter()
            .filter(|l| l.table == *table && l.counts[at].is_some())
            .map(|l| l.what.clone())
            .collect();
        for f in &way.failed {
            if kind.skips(f) || counted.contains(&f.what) {
                continue;
            }
            let place = self
                .writes
                .iter()
                .position(|l| l.table == *table && l.what == f.what)
                .unwrap_or_else(|| {
                    let constraint = f.what.starts_with("the ");
                    self.writes.push(Left {
                        table: table.clone(),
                        what: f.what.clone(),
                        error: (!constraint).then(|| error_text(&f.error)),
                        by: None,
                        unknown: None,
                        counts: [None; 3],
                        before: was
                            .filter(|_| !f.added)
                            .map(|o| KINDS.map(|k| (o.way(k).refused(), o.way(k).all))),
                    });
                    self.writes.len() - 1
                });
            let l = &mut self.writes[place];
            match &f.unable {
                _ if f.fault == Fault::Trigger && l.error.is_none() => {
                    l.by = Some(triggers.clone());
                }
                Some(e) => {
                    l.unknown = Some(format!(
                        "{triggers}, which the scratch role may not turn off ({e}),"
                    ));
                }
                None => {}
            }
            l.counts[at].get_or_insert((0, way.all)).0 += 1;
        }
        if way.dropped > 0 {
            let before = was.map_or(String::new(), |o| {
                let w = o.way(kind);
                format!(" (before this migration, {} of {})", w.dropped, w.all)
            });
            self.unseen.push((
                table.clone(),
                format!(
                    "{} of the {} rows made up for {table} weren't written when {} after the \
                     up{before}, and nothing said so: {triggers} drops such a write, as one that \
                     returns NULL before it does, so check that it should",
                    way.dropped,
                    way.all,
                    kind.done()
                ),
            ));
        }
        // One whose key is taken says that another went in, such as a
        // partitioned table's into its partition.
        let quiet = way.failed.iter().all(|f| kind.skips(f) && !clash(&f.error));
        if kind == Kind::Insert && way.passed() == 0 && quiet {
            self.unseen.push((
                table.clone(),
                format!(
                    "no row made up for {table} could be inserted after the up, since its columns' \
                     types or its constraints take none, so nothing about what {triggers} does \
                     then was proven"
                ),
            ));
        }
    }
}
