//! How a statement runs: the two statement caches on each connection, the
//! shape table, prepare on second use, unnamed runs, each described first
//! ([`fresh_run`]), and the stale-session machine's decisions carried out (R-0703 to R-0709,
//! R-0716, R-1220, R-0718, R-0981, R-1246).
//!
//! The decisions are [`crate::stale`]'s; this module does the I/O between
//! its steps.

use std::collections::HashMap;
use std::pin::pin;
use std::sync::Arc;

use bytes::BytesMut;
use deadpool::managed::{self, Object};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Column, SimpleQueryMessage, Statement};

use crate::conn::{Cache, Query, RowSink};
use crate::param::Params;
use crate::pool::{Manager, Slot};
use crate::reads::Choice;
use crate::stale::{
    self, Action, AfterFresh, Ctx, First, FreshRequest, Machine, Opened, Outcome, Read,
    Replacement, Req, SessionDecision, Signal,
};
use crate::{Error, Result};

/// One connection's statement caches (R-0703): two bounded LRUs, keyed by
/// the statement text's hash, and the shape table (R-0707).
pub(crate) struct Caches {
    statements: Lru,
    shapes: Lru,
    /// The shapes seen once: a fixed table of 32-bit fingerprints, so a
    /// collision only prepares a shape one use early.
    seen: Box<[u32]>,
}

/// How many shape fingerprints a connection remembers.
const SEEN: usize = 256;

impl Caches {
    pub(crate) fn new(statement_cache: u32, shape_cache: u32) -> Caches {
        Caches {
            statements: Lru::new(statement_cache as usize),
            shapes: Lru::new(shape_cache as usize),
            seen: vec![0; if shape_cache == 0 { 0 } else { SEEN }].into_boxed_slice(),
        }
    }

    fn lru(&mut self, cache: Cache) -> Option<&mut Lru> {
        let lru = match cache {
            Cache::Statement => &mut self.statements,
            Cache::Shape => &mut self.shapes,
            Cache::None => return None,
        };
        (lru.cap > 0).then_some(lru)
    }

    /// Whether either is on.
    fn any(&self) -> bool {
        self.statements.cap > 0 || self.shapes.cap > 0
    }

    /// Clears both caches: each statement is closed as it drops, which frees
    /// its Postgres memory too.
    pub(crate) fn clear(&mut self) {
        self.statements.clear();
        self.shapes.clear();
    }

    /// Records a shape's use: whether it was seen before.
    fn seen_before(&mut self, hash: u64) -> bool {
        if self.seen.is_empty() {
            return false;
        }
        let i = (hash as usize) % self.seen.len();
        let print = ((hash >> 32) as u32).max(1);
        let before = self.seen[i] == print;
        self.seen[i] = print;
        before
    }
}

/// A bounded LRU of prepared statements.
struct Lru {
    cap: usize,
    map: HashMap<u64, Cached>,
    tick: u64,
}

struct Cached {
    text: Box<str>,
    statement: Statement,
    /// The name the driver gave it, behind a pooler, where each run is sent
    /// by way of [`crate::wire::Wire::follow`].
    name: Option<Arc<str>>,
    /// The statement's choice of decoders, made once when it was prepared
    /// (R-1309).
    choice: Choice,
    used: u64,
}

impl Lru {
    fn new(cap: usize) -> Lru {
        Lru {
            cap,
            map: HashMap::new(),
            tick: 0,
        }
    }

    fn get(&mut self, hash: u64, text: &str) -> Option<&Cached> {
        self.tick += 1;
        let tick = self.tick;
        let c = self.map.get_mut(&hash).filter(|c| &*c.text == text)?;
        c.used = tick;
        Some(c)
    }

    /// Keeps another choice with a statement, when a sink of another model
    /// ran the same text.
    fn set_choice(&mut self, hash: u64, choice: Choice) {
        if let Some(c) = self.map.get_mut(&hash) {
            c.choice = choice;
        }
    }

    /// Inserts a statement, evicting the least recently used at the cap;
    /// the evicted one closes when it drops (R-0703).
    fn insert(
        &mut self,
        hash: u64,
        text: &str,
        statement: Statement,
        name: Option<Arc<str>>,
        choice: Choice,
    ) {
        if self.map.len() >= self.cap && !self.map.contains_key(&hash) {
            let oldest = self
                .map
                .iter()
                .min_by_key(|(_, c)| c.used)
                .map(|(h, _)| *h)
                .expect("full");
            self.map.remove(&oldest);
        }
        self.tick += 1;
        self.map.insert(
            hash,
            Cached {
                text: text.into(),
                statement,
                name,
                choice,
                used: self.tick,
            },
        );
    }

    fn remove(&mut self, hash: u64) {
        self.map.remove(&hash);
    }

    fn clear(&mut self) {
        self.map.clear();
    }
}

/// Reads `<n>` on a connection: R-0981's one statement, over the simple
/// protocol, which PgBouncer in transaction mode accepts. `None` when it
/// failed.
pub(crate) async fn read_n(client: &Client) -> Option<Read> {
    let messages = client.simple_query(stale::READ_N).await.ok()?;
    messages.iter().find_map(|m| match m {
        SimpleQueryMessage::Row(row) => {
            Some(Read::parse(row.get(0), row.get(1), row.get(2), row.get(3)))
        }
        _ => None,
    })
}

/// A connection a statement runs on: a pooled checkout or a held connection.
pub(crate) trait Hand: Send {
    /// The connection's slot.
    fn slot(&mut self) -> &mut Slot;
    /// Whether it still has a connection: a pooled checkout whose row C2
    /// second checkout failed has none.
    fn has_slot(&self) -> bool {
        true
    }
    /// The connection's object, to swap a replacement in.
    fn object(&mut self) -> &mut Object<Manager>;
    /// The pool's core.
    fn core(&self) -> &managed::Pool<Manager>;
    /// A `db.hold()` connection.
    fn held(&self) -> bool;
    /// Takes the momentary extra against the process's connection budget,
    /// shared by every pool on the server, when there is room: given back
    /// when what it returns drops.
    fn take_extra(&self) -> Option<crate::pool::ExtraBudget>;
    /// Marks a statement as sent, or as answered.
    fn in_flight(&mut self, on: bool);
    /// Counts a statement, and marks the connection to close on an error that
    /// means it must not be reused (R-0642).
    fn finished(&mut self, error: Option<&tokio_postgres::Error>);
    /// Row C2's second checkout: gives this connection back, then checks
    /// out as any call does, another connection if one is idle.
    fn checkout_again(&mut self) -> impl Future<Output = Result<()>> + Send;
    /// A statement's error as the caller gets it: mapped through
    /// `__private::pg_error`, and on a held connection a lost session is
    /// `ConnectionLost`, freeing its slot.
    fn error(&mut self, e: tokio_postgres::Error) -> impl Future<Output = Error> + Send {
        std::future::ready(crate::__private::pg_error(e))
    }
}

/// Why a run stopped.
pub(crate) enum Fail {
    /// A driver error, with whether it came from a cached statement and how
    /// many rows had reached the caller.
    Pg {
        error: tokio_postgres::Error,
        cached: bool,
        delivered: u64,
    },
    Sink(Error),
}

/// How one run goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Through the caches, as the query says.
    Cached,
    /// Through no cache ([`fresh_run`]).
    Unnamed,
    /// R-0718's fresh run: straight to Postgres the statement evicted and
    /// prepared again; behind PgBouncer unnamed.
    Fresh,
}

/// Each value with its carrier, as a cached run's `prepare_typed` declares
/// them.
fn carriers<P: Params + ?Sized>(params: &P) -> Vec<Type> {
    params.bind().map(|(_, t)| t).collect()
}

/// The parameters' bytes, encoded as they're sent, each with its length: for
/// the pending entries' confirming bytes and R-0981's parameter test. Only on
/// the stale paths.
fn encoded<P: Params + ?Sized>(params: &P) -> Vec<u8> {
    let mut out = BytesMut::new();
    for (value, ty) in params.bind() {
        let start = out.len();
        out.extend_from_slice(&[0; 4]);
        let null = matches!(
            value.to_sql_checked(&ty, &mut out),
            Ok(tokio_postgres::types::IsNull::Yes)
        );
        let len = if null {
            u32::MAX
        } else {
            u32::try_from(out.len() - start - 4).unwrap_or(u32::MAX - 1)
        };
        out[start..start + 4].copy_from_slice(&len.to_be_bytes());
    }
    out.to_vec()
}

fn holds_retired(bytes: &[u8]) -> bool {
    bytes
        .windows(stale::RETIRED.len())
        .any(|w| w == stale::RETIRED.as_bytes())
}

/// R-0981's parameter test: whether a bound parameter's text holds
/// `_morm_retired_`. Only a parameter sent as text, `text`, `varchar`,
/// `bpchar` or `name` or a list of one, is read, as an enum's label is bound:
/// a `jsonb` or other value holding those bytes is the function's input to
/// convert, as stored text is. Only on the stale paths.
fn text_holds_retired<P: Params + ?Sized>(params: &P) -> bool {
    params.bind().any(|(value, ty)| {
        let text = matches!(
            ty,
            Type::TEXT
                | Type::VARCHAR
                | Type::BPCHAR
                | Type::NAME
                | Type::TEXT_ARRAY
                | Type::VARCHAR_ARRAY
                | Type::BPCHAR_ARRAY
                | Type::NAME_ARRAY
        );
        let mut out = BytesMut::new();
        text && value.to_sql_checked(&ty, &mut out).is_ok() && holds_retired(&out)
    })
}

/// Whether `text` casts a parameter, written `($n::cast)`, to a type that
/// isn't built in: an enum, a domain, a composite, `citext` or another
/// extension's type. Only on the stale paths.
pub(crate) fn casts_custom(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    while let Some(p) = text[i..].find("($") {
        let mut j = i + p + 2;
        let digits = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > digits && text[j..].starts_with("::") {
            let start = j + 2;
            let mut k = start;
            let mut quoted = false;
            while k < b.len() && (quoted || b[k] != b')') {
                if b[k] == b'"' {
                    quoted = !quoted;
                }
                k += 1;
            }
            let cast = &text[start..k];
            let key = morm_core::cast::type_key(cast);
            if !morm_core::cast::is_built_in(&key) {
                return true;
            }
            i = k;
        } else {
            i = j;
        }
    }
    false
}

/// A sink that counts the rows it has taken, and whether it has its
/// statement's choice of decoders for this run.
struct Counted<S> {
    sink: S,
    delivered: u64,
    chosen: bool,
    /// The run's result hadn't the columns its cached statement was prepared
    /// with.
    changed: bool,
}

/// One run of `q` on `h`, rows to `sink`: the rows it affected or returned.
async fn exec<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    mode: Mode,
    hash: u64,
) -> std::result::Result<u64, Fail> {
    let pooled = machine.cfg.pooled;
    let slot = h.slot();
    let lookups = sink.sink.lookups();
    let cached_in = slot.caches.lru(q.cache).is_some()
        // morm's own reads never do.
        && (lookups.is_some() || !crate::lookup::borrows(q.text));
    let prepared = match mode {
        Mode::Unnamed => false,
        Mode::Fresh => cached_in && !pooled,
        Mode::Cached => {
            cached_in
                && (q.cache != Cache::Shape
                    || slot.caches.shapes.map.contains_key(&hash)
                    || slot.caches.seen_before(hash))
        }
    };
    if mode == Mode::Fresh && cached_in {
        slot.caches.lru(q.cache).expect("on").remove(hash);
    }
    // S15-14: behind a pooler with the caches off, a model with a type the
    // driver would have to look up is refused before anything is sent.
    let pinned = pooled && !machine.cfg.marker;
    if !prepared
        && pinned
        && let Some(list) = lookups
    {
        crate::lookup::refuse(list).map_err(Fail::Sink)?;
    }
    if h.core().manager().runs.get().is_some() {
        let id = h.slot().watch.id;
        if let Some(runs) = h.core().manager().runs.get() {
            runs.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        }
    }
    h.in_flight(true);
    (sink.chosen, sink.changed) = (false, false);
    let result = if prepared {
        prepared_run(h, machine, q, sink, hash).await
    } else {
        fresh_run(h.slot(), machine, q, sink, lookups.is_some()).await
    };
    h.in_flight(false);
    match result {
        Ok(n) => {
            h.finished(None);
            Ok(n)
        }
        Err(Fail::Pg { error, cached, .. }) => {
            h.finished(Some(&error));
            // Judged as a cached statement only from a run through the
            // caches: a fresh run never is.
            Err(Fail::Pg {
                error,
                cached: cached && mode == Mode::Cached,
                delivered: sink.delivered,
            })
        }
        Err(e) => Err(e),
    }
}

async fn prepared_run<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    hash: u64,
) -> std::result::Result<u64, Fail> {
    let pg = |error| Fail::Pg {
        error,
        cached: true,
        delivered: 0,
    };
    // A failed prepare straight to Postgres is a fresh parse, so its error
    // can't come from a stale plan: it's judged as a statement that isn't
    // cached (R-0983, R-0718). Behind PgBouncer a prepare can be handed a
    // stale server statement, so it's judged as a cached one (T-0306).
    let pooled = machine.cfg.pooled;
    let prepare_failed = |error| Fail::Pg {
        error,
        cached: pooled,
        delivered: 0,
    };
    let slot = h.slot();
    let found = slot.caches.lru(q.cache).expect("on").get(hash, q.text);
    let found = found.map(|c| (c.statement.clone(), c.name.clone(), c.choice.clone()));
    let (statement, name) = match found {
        Some((s, name, choice)) => {
            if !sink.sink.chosen(&choice) {
                let choice = sink.sink.choose(s.columns());
                sink.sink.chosen(&choice);
                slot.caches
                    .lru(q.cache)
                    .expect("on")
                    .set_choice(hash, choice);
            }
            sink.chosen = true;
            (s, name)
        }
        None => {
            // Behind PgBouncer the text starts with the marker, read after
            // the generation word (R-1246).
            let text = match machine.marker_text() {
                Some(marker) => {
                    let mut t = String::with_capacity(marker.len() + q.text.len());
                    t.push_str(&marker);
                    t.push_str(q.text);
                    std::borrow::Cow::Owned(t)
                }
                None => std::borrow::Cow::Borrowed(q.text),
            };
            let mut tries = crate::lookup::TRIES;
            let (prepared, name) = loop {
                let naming = slot.wire.as_ref().map(|wire| (wire, wire.naming(&text)));
                let prepared = slot
                    .client()
                    .prepare_typed(&text, &carriers(q.params))
                    .await;
                let name = naming.and_then(|(wire, id)| wire.named(id));
                match &prepared {
                    Err(e) if tries > 0 && crate::lookup::gone(slot.client(), e) => tries -= 1,
                    _ => break (prepared, name),
                }
            };
            let s = prepared.map_err(prepare_failed)?;
            if let Some(wire) = &slot.wire {
                wire.met(s.columns());
            }
            // R-1309: the choice is made once, from the description the
            // prepare returned, and kept with the statement.
            let choice = sink.sink.choose(s.columns());
            sink.sink.chosen(&choice);
            sink.chosen = true;
            slot.caches.lru(q.cache).expect("on").insert(
                hash,
                q.text,
                s.clone(),
                name.clone(),
                choice,
            );
            (s, name)
        }
    };
    if pooled {
        let name = name.expect("the driver sent its `Parse`");
        let rows = described_run(slot, q, sink, Some((name, &statement))).await;
        if sink.changed {
            // Its next use prepares it again.
            slot.caches.lru(q.cache).expect("on").remove(hash);
        }
        return rows;
    }
    let stream = slot
        .client()
        .query_raw(&statement, q.params.bind().map(|(v, _)| v))
        .await
        .map_err(pg)?;
    drain(stream, sink, true, None).await
}

/// An unnamed run (R-0716): a fresh parse, kept in no cache, on which the
/// driver knows every result type before a row comes, so it never looks one
/// up in the middle of a result, where the run would never return (S15-14,
/// S15-19). `own` is a read through morm's select lists.
///
/// - Straight to Postgres, the text is prepared through the driver and that
///   same statement is run, then closed: one more round trip.
/// - Behind a pooler with the caches on, the text is described, then run
///   through `query_typed`, for the same round trips. The two can reach two
///   server sessions, so the rows are decoded by what the run's own answer
///   describes (S15-30), a type changed in between included
///   ([`described_run`]).
/// - Behind a pooler with the caches off, raw SQL is described and run in a
///   transaction of its own, and morm's own reads run through `query_typed`
///   in one round trip, watched for a lookup.
///
/// Behind a pooler nothing it describes or runs has a name there
/// ([`crate::wire::Wire::unname`]), so no PgBouncer answers from a shared
/// statement or keeps one for it (S15-28, S15-29).
///
/// Its errors are the run's own, each position counted in the caller's text.
///
/// A result type changed between the prepare and the run of one statement,
/// as by a migration whose lock the run waited for, is `0A000` with nothing
/// run, so it's all done once more, unless the statement may have committed
/// before its error (S15-31). In the caller's own transaction the second try
/// can't run, and the first error is the one to return.
async fn fresh_run<P: Params + ?Sized, S: RowSink>(
    slot: &mut Slot,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    own: bool,
) -> std::result::Result<u64, Fail> {
    let delivered = sink.delivered;
    let first = fresh_once(slot, machine, q, sink, own).await;
    let changed = match &first {
        Err(Fail::Pg { error, .. }) => error
            .as_db_error()
            .is_some_and(|db| Signal::from_db(db).stale_0a000()),
        _ => false,
    };
    if !changed || sink.delivered > delivered || !crate::lookup::rerunnable(q.text) {
        return first;
    }
    sink.chosen = false;
    let second = fresh_once(slot, machine, q, sink, own).await;
    if outcome(&second).is_25p02() {
        first
    } else {
        second
    }
}

async fn fresh_once<P: Params + ?Sized, S: RowSink>(
    slot: &mut Slot,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    own: bool,
) -> std::result::Result<u64, Fail> {
    use crate::lookup::{Raw, raw};
    if !machine.cfg.pooled {
        let client = slot.client();
        let mut tries = crate::lookup::TRIES;
        let statement = loop {
            match client.prepare_typed(q.text, &carriers(q.params)).await {
                Err(e) if tries > 0 && crate::lookup::gone(client, &e) => tries -= 1,
                statement => break statement.map_err(fresh_failed)?,
            }
        };
        return statement_run(client, &statement, q, sink).await;
    }
    if machine.cfg.marker {
        let wire = slot.wire.as_ref().expect("behind a pooler");
        // Held to the run's end, so its close is sent after the run.
        let client = slot.client();
        let mut tries = crate::lookup::TRIES;
        let _described = loop {
            let params = carriers(q.params);
            match crate::lookup::describe(client, wire, q.text, &params).await {
                Err(e) if tries > 0 && crate::lookup::gone(client, &e) => tries -= 1,
                described => break described.map_err(fresh_failed)?,
            }
        };
        return described_run(slot, q, sink, None).await;
    }
    match raw(q.text) {
        _ if own => watched_run(slot, q, sink).await,
        Raw::InTransaction => transaction_run(slot, q, sink).await,
        Raw::Alone => {
            // For its `INOUT` parameters' types only.
            let begun = begin(slot, q).await?;
            crate::lookup::end(slot.client(), begun, true)
                .await
                .map_err(fresh_failed)?;
            described_run(slot, q, sink, None).await
        }
        Raw::Utility => watched_run(slot, q, sink).await,
    }
}

fn fresh_failed(error: tokio_postgres::Error) -> Fail {
    Fail::Pg {
        error,
        cached: false,
        delivered: 0,
    }
}

/// Runs a statement prepared for this run alone, on the session that
/// prepared it. It's closed once it and
/// its rows have dropped.
async fn statement_run<P: Params + ?Sized, S: RowSink>(
    client: &Client,
    statement: &Statement,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
) -> std::result::Result<u64, Fail> {
    let choice = sink.sink.choose(statement.columns());
    sink.sink.chosen(&choice);
    sink.chosen = true;
    let stream = client
        .query_raw(statement, q.params.bind().map(|(v, _)| v))
        .await
        .map_err(fresh_failed)?;
    drain(stream, sink, false, None).await
}

/// Starts a transaction behind a pooler with the caches off and describes
/// the run's text in it.
async fn begin<P: Params + ?Sized>(
    slot: &mut Slot,
    q: &Query<'_, P>,
) -> std::result::Result<crate::lookup::Begun, Fail> {
    use crate::lookup::Failed;
    let client = slot.client.as_ref().expect("open until it retires");
    let wire = slot.wire.as_ref().expect("behind a pooler");
    slot.types
        .begin(client, wire, q.text, &carriers(q.params))
        .await
        .map_err(|e| match e {
            Failed::Pg(error) => fresh_failed(error),
            Failed::Refused(e) => Fail::Sink(e),
        })
}

/// Raw SQL behind a pooler with the caches off: described and run in one
/// transaction, so both reach one server session, and the lock the prepare
/// takes has an `ALTER` of a table it reads wait for the rows.
async fn transaction_run<P: Params + ?Sized, S: RowSink>(
    slot: &mut Slot,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
) -> std::result::Result<u64, Fail> {
    let begun = begin(slot, q).await?;
    let client = slot.client();
    let result = statement_run(client, &begun.statement, q, sink).await;
    // A sink's own error ends the run's rows, not what it did, as when the
    // statement is its own transaction.
    let commit = !matches!(result, Err(Fail::Pg { .. }));
    let ended = crate::lookup::end(client, begun, commit).await;
    match (result, ended) {
        // Such as a deferred constraint, checked at the commit.
        (Ok(_), Err(error)) => Err(Fail::Pg {
            error,
            cached: false,
            delivered: sink.delivered,
        }),
        (result, _) => result,
    }
}

/// An unnamed run behind a pooler in one round trip, decoded by what its own
/// answer describes, and watched for the driver's type lookup, which ends
/// the connection and becomes an error naming the column (S15-19).
async fn watched_run<P: Params + ?Sized, S: RowSink>(
    slot: &mut Slot,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
) -> std::result::Result<u64, Fail> {
    let wire = slot.wire.clone().expect("behind a pooler");
    wire.arm();
    // The driver looks types up before it returns the stream, never after.
    let stream = slot.client().query_typed_raw(q.text, q.params.bind()).await;
    if let Some(columns) = wire.disarm() {
        slot.discard = true;
        return Err(Fail::Sink(crate::lookup::mismatch(
            sink.sink.table(),
            columns,
        )));
    }
    drain(stream.map_err(fresh_failed)?, sink, false, None).await
}

/// A run behind a pooler in one round trip, decoded by what its own answer
/// describes (R-1317): one of a prepared statement, whose server session can
/// have prepared it after a schema change, so its columns aren't always the
/// ones in `cached`, or an unnamed one described just before, on another
/// session maybe. A result of a type the connection has never met is kept
/// aside while the driver looks the type up, then read: the statement runs
/// once.
///
/// A dropped call's run stays in `wire`, and its connection is closed.
async fn described_run<P: Params + ?Sized, S: RowSink>(
    slot: &mut Slot,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    cached: Option<(Arc<str>, &Statement)>,
) -> std::result::Result<u64, Fail> {
    let wire = slot.wire.clone().expect("behind a pooler");
    let (name, prepared) = cached.unzip();
    let (client, params) = (slot.client(), q.params.bind());
    if let Some(s) = prepared
        && s.params().len() != params.len()
    {
        // Refused by the driver, in its own words, before anything is sent.
        let refused = client.query_raw(s, params.map(|(v, _)| v)).await;
        let error = refused.err().expect("the driver counts the values");
        return Err(Fail::Pg {
            error,
            cached: true,
            delivered: 0,
        });
    }
    let run = wire.follow(name);
    let started = match prepared {
        // The server reads each value by the type the statement was prepared
        // with, whatever this call's Rust types are, so it's written by that
        // one, or refused (P50-1).
        Some(s) => {
            let params = params.zip(s.params()).map(|((v, _), ty)| (v, ty.clone()));
            client.query_typed_raw("", params).await
        }
        None => client.query_typed_raw(q.text, params).await,
    };
    let rows = match started {
        Ok(stream) => drain(stream, sink, prepared.is_some(), prepared).await,
        Err(error) => Err(Fail::Pg {
            error,
            cached: prepared.is_some(),
            delivered: 0,
        }),
    };
    let Some(kept) = wire.finish(run) else {
        return rows;
    };
    // An error, such as a lost connection, leaves nothing to read.
    rows?;
    sink.changed = true;
    if kept.over {
        return Err(Fail::Sink(Error::SchemaChanged));
    }
    let client = slot.client.as_ref().expect("open until it retires");
    let cached = slot.caches.any();
    match crate::lookup::learn(&mut slot.types, client, &wire, &kept.types, cached).await {
        Ok(()) => {}
        // The statement has run, so this is no error of its own, which
        // would have it run again: the types are gone already, or a lookup
        // failed.
        Err(crate::lookup::Failed::Pg(error))
            if error.as_db_error().is_none() && !crate::lookup::gone(client, &error) =>
        {
            return Err(fresh_failed(error));
        }
        Err(_) => return Err(Fail::Sink(Error::SchemaChanged)),
    }
    wire.replay(kept);
    let none: [(&(dyn ToSql + Sync), Type); 0] = [];
    let stream = client
        .query_typed_raw("", none)
        .await
        .map_err(fresh_failed)?;
    sink.chosen = false;
    drain(stream, sink, false, None).await
}

/// Whether a run's columns are the ones its statement was prepared with, so
/// its choice of decoders holds. The names count: in a `SELECT *` a column
/// can have taken another's place, and a choice may go by name, as
/// `#[derive(Row)]`'s does.
fn same(now: &[Column], then: &[Column]) -> bool {
    now.len() == then.len()
        && now
            .iter()
            .zip(then)
            .all(|(a, b)| a.type_().oid() == b.type_().oid() && a.name() == b.name())
}

/// Takes a run's rows; an error among them is from a cached statement when
/// `cached`. `prepared` is that statement when the rows come with columns of
/// their own, which decide how they're read (R-1317).
async fn drain<S: RowSink>(
    stream: tokio_postgres::RowStream,
    sink: &mut Counted<S>,
    cached: bool,
    mut prepared: Option<&Statement>,
) -> std::result::Result<u64, Fail> {
    let mut stream = pin!(stream);
    let mut count = 0_u64;
    while let Some(row) =
        std::future::poll_fn(|cx| futures_core::Stream::poll_next(stream.as_mut(), cx)).await
    {
        let row = row.map_err(|error| Fail::Pg {
            error,
            cached,
            delivered: sink.delivered,
        })?;
        if let Some(s) = prepared.take()
            && !same(row.columns(), s.columns())
        {
            (sink.chosen, sink.changed) = (false, true);
        }
        // An unnamed run, and one whose result changed, chooses once, from
        // its own result's description, before its first row (R-1309).
        if !sink.chosen {
            let choice = sink.sink.choose(row.columns());
            sink.sink.chosen(&choice);
            sink.chosen = true;
        }
        sink.sink.row(row).map_err(Fail::Sink)?;
        sink.delivered += 1;
        count += 1;
    }
    Ok(stream.rows_affected().unwrap_or(count))
}

/// What a run ended in, as the machine judges it.
fn outcome(r: &std::result::Result<u64, Fail>) -> Outcome {
    match r {
        Ok(_) | Err(Fail::Sink(_)) => Outcome::Ok,
        Err(Fail::Pg { error, .. }) => match error.as_db_error() {
            Some(db) => Outcome::Error(Signal::from_db(db)),
            None => Outcome::Lost,
        },
    }
}

/// The internal query entry point's body (`Conn::run`): one statement
/// through the caches on `h`, outside a transaction, with the stale rows
/// A1 to A4, C1 and C2 carried out on an error.
pub(crate) async fn run<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    q: Query<'_, P>,
    sink: S,
) -> Result<S::Output> {
    let machine = Arc::clone(&h.core().manager().machine);
    let mut sink = Counted {
        sink,
        delivered: 0,
        chosen: false,
        changed: false,
    };
    let hash = stale::hash(q.text.as_bytes());
    let r = cached_run(h, &machine, &q, &mut sink, hash).await;
    let r = match r {
        Err(Fail::Pg {
            error,
            cached,
            delivered,
        }) if delivered == 0 && error.as_db_error().is_some() => {
            on_error(h, &machine, &q, &mut sink, hash, error, cached).await
        }
        other => other,
    };
    // A row C2 call whose second checkout failed has no connection left,
    // and nothing to end.
    let at_end = h.has_slot() && h.slot().stale.end_read;
    if at_end {
        end_read(h).await;
    }
    match r {
        Ok(rows) => sink.sink.finish(rows),
        Err(Fail::Pg { error, .. }) => Err(h.error(error).await),
        Err(Fail::Sink(e)) => Err(e),
    }
}

/// A run of a cached statement: the pending check first, R-1270's
/// `before_run`, and while the statement has a pending entry, an unnamed run,
/// judged as a confirming run when its bytes are the entry's.
async fn cached_run<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    hash: u64,
) -> std::result::Result<u64, Fail> {
    let slot = h.slot();
    let before = machine.before_run(&mut slot.stale, hash);
    if before.cleared {
        slot.caches.clear();
    }
    let Some(entry) = before.entry else {
        return exec(h, machine, q, sink, Mode::Cached, hash).await;
    };
    stale::Counters::add(if machine.cfg.pooled {
        &machine.counters.pending_unnamed_pooler
    } else {
        &machine.counters.pending_unnamed_direct
    });
    let r = exec(h, machine, q, sink, Mode::Unnamed, hash).await;
    let bytes = entry.bytes.filter(|_| !matches!(r, Err(Fail::Sink(_))));
    let Some(bytes) = bytes else { return r };
    let call = stale::hash(&encoded(q.params));
    if call != bytes {
        return r;
    }
    // The confirming run, judged against the entry as its run found it.
    let o = outcome(&r);
    let first = entry.first_code();
    if o.confirms(first) {
        if !entry.marked {
            let action = if entry.replace {
                Action::Replace
            } else if machine.cfg.pooled {
                Action::Salt
            } else {
                Action::Clear
            };
            request(h, machine, action, !h.held()).await;
        }
    } else if o.same(first) || o.on_no_confirm() {
        machine.end_confirm(hash, bytes);
    }
    r
}

/// A request, with the gate's own read when it asks for one.
async fn request<H: Hand>(h: &mut H, machine: &Machine, action: Action, unread: bool) {
    if machine.request(action, unread) == Req::Read {
        let t = machine.ticket();
        let r = read_n(h.slot().client()).await;
        machine.request_read(action, t, r.as_ref());
    }
}

/// R-0718, R-0981 and R-1246 outside a transaction.
async fn on_error<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    hash: u64,
    error: tokio_postgres::Error,
    cached: bool,
) -> std::result::Result<u64, Fail> {
    let sig = Signal::from_db(error.as_db_error().expect("a server error"));
    let ctx = Ctx {
        cached,
        casts_custom: cached && casts_custom(q.text),
        param_retired: sig.code == "22P02"
            && sig.message.contains(stale::RETIRED)
            && text_holds_retired(q.params),
        held: h.held(),
    };
    let original = Err(Fail::Pg {
        error,
        cached,
        delivered: 0,
    });
    // Never run again when it may have committed before its error (S15-31).
    let rerunnable = crate::lookup::rerunnable(q.text);
    match stale::first(&sig, &ctx) {
        First::AsIs => original,
        First::RetrySame if !rerunnable => original,
        First::Fresh if !rerunnable => {
            // The next call prepares it again.
            stale::Counters::add(&machine.counters.stale_statements);
            if let Some(lru) = h.slot().caches.lru(q.cache) {
                lru.remove(hash);
            }
            let (req, _) = stale::after_fresh(&machine.cfg, &sig, &outcome(&original), &ctx);
            fresh_request(h, machine, req).await;
            original
        }
        First::RetrySame => {
            let r = exec(h, machine, q, sink, Mode::Unnamed, hash).await;
            if outcome(&r).is_25p02() { original } else { r }
        }
        First::Fresh => {
            stale::Counters::add(&machine.counters.stale_statements);
            let r = exec(h, machine, q, sink, Mode::Fresh, hash).await;
            if matches!(r, Err(Fail::Pg { delivered, .. }) if delivered > 0) {
                return r;
            }
            let o = outcome(&r);
            let (req, after) = stale::after_fresh(&machine.cfg, &sig, &o, &ctx);
            fresh_request(h, machine, req).await;
            match after {
                AfterFresh::Fresh => r,
                AfterFresh::Original => original,
                AfterFresh::Session => {
                    let Outcome::Error(fresh_sig) = o else {
                        unreachable!("a session signal is an error")
                    };
                    session(h, machine, q, sink, hash, &fresh_sig, &ctx, r).await
                }
            }
        }
        First::Session => session(h, machine, q, sink, hash, &sig, &ctx, original).await,
    }
}

/// What a fresh run's outcome asks for, rows A1 and C1.
async fn fresh_request<H: Hand>(h: &mut H, machine: &Machine, req: FreshRequest) {
    match req {
        FreshRequest::None => {}
        FreshRequest::Clear { unread } => request(h, machine, Action::Clear, unread).await,
        FreshRequest::ReadThenSalt => {
            let t = machine.ticket();
            let read = read_n(h.slot().client()).await;
            if !machine.arrive(t, read.as_ref()) {
                request(h, machine, Action::Salt, false).await;
            }
        }
    }
}

/// A stale session outside a transaction: rows A2 to A4 straight to
/// Postgres, C2 behind PgBouncer. `err` is the failure as it is.
#[expect(clippy::too_many_arguments, reason = "one call's state")]
async fn session<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    hash: u64,
    sig: &Signal,
    ctx: &Ctx,
    err: std::result::Result<u64, Fail>,
) -> std::result::Result<u64, Fail> {
    let rerunnable = crate::lookup::rerunnable(q.text);
    if machine.cfg.pooled {
        // C2.
        machine.remove_entry(hash);
        if !rerunnable {
            return err;
        }
        if machine.in_cooldown(hash) {
            return err;
        }
        if h.checkout_again().await.is_err() {
            return err;
        }
        let r = exec(h, machine, q, sink, Mode::Unnamed, hash).await;
        if outcome(&r).same(&sig.code) {
            machine.cooldown(hash);
        }
        return r;
    }
    // R-0981's read, then its test in the step that applies it.
    let t = machine.ticket();
    let read = read_n(h.slot().client()).await;
    let (old, epoch) = machine.old(&h.slot().stale, Some(t), read.as_ref());
    match stale::session_decision(machine, sig, ctx, old, read.is_some()) {
        SessionDecision::AsIs { end_read } => {
            h.slot().stale.end_read |= end_read;
            err
        }
        SessionDecision::Held { request_replace } => {
            if request_replace {
                request(h, machine, Action::Replace, false).await;
            }
            machine.replace_on_release();
            Err(Fail::Sink(Error::SchemaChanged))
        }
        SessionDecision::Replace { sure } => {
            if sure {
                request(h, machine, Action::Replace, false).await;
            }
            if !rerunnable {
                // The next call gets the new connection.
                h.slot().discard = true;
                return err;
            }
            let Some(r) = replace(h, machine, q, sink, hash, epoch).await else {
                return err;
            };
            if !sure && outcome(&r).confirms(&sig.code) {
                request(h, machine, Action::Replace, false).await;
            }
            r
        }
    }
}

/// Row A2's replacement: a new connection, beside the old one as the pool's
/// momentary extra when the step finds room, otherwise in its slot after
/// closing it and waiting for the server to end it; the call runs there, and the new connection takes the old
/// one's slot. `None` when it couldn't be opened: the caller gets the
/// original error.
async fn replace<H: Hand, P: Params + ?Sized, S: RowSink>(
    h: &mut H,
    machine: &Machine,
    q: &Query<'_, P>,
    sink: &mut Counted<S>,
    hash: u64,
    epoch: u64,
) -> Option<std::result::Result<u64, Fail>> {
    // The pool's extra bit, then the process's budget, in the machine's
    // step; both are given back together after the open, in the step that
    // follows, or by the guard when the call is dropped during the open
    // (review 2's S14-16).
    let mut budget = None;
    let how = machine.replacement(epoch, || {
        budget = h.take_extra();
        budget.is_some()
    });
    let core = h.core().clone();
    let manager_open = |retry: bool| core.manager().open_slot(retry);
    let fresh = match how {
        Replacement::Extra => {
            let extra = ExtraHeld {
                machine,
                budget: Some(budget.take().expect("taken with the bit")),
            };
            if let Some(pause) = core.manager().extra_pause.get() {
                pause.wait().await;
            }
            let opened = manager_open(false).await;
            let (result, slot) = match opened {
                Ok(slot) => (Opened::Ok, Some(slot)),
                Err(e) if crate::pool::too_many_clients(&e) => (Opened::TooMany, None),
                Err(_) => (Opened::Failed, None),
            };
            extra.replaced(epoch, result);
            if result == Opened::Failed {
                return None;
            }
            slot
        }
        Replacement::InSlot => None,
    };
    let fresh = match fresh {
        Some(slot) => slot,
        None => {
            // Close the old connection first, wait for the server to end
            // it, at most `wait_timeout`, then open in its slot: so the
            // process never holds a connection over its budget, and a
            // connection limit never refuses the open for the old one
            // (review 3's S14-22).
            let slot = h.slot();
            slot.discard = true;
            drop(slot.client.take());
            core.manager().closed(&mut slot.task).await;
            match manager_open(true).await {
                Ok(slot) => {
                    machine.replaced(epoch, Replacement::InSlot, Opened::Ok);
                    slot
                }
                Err(_) => {
                    machine.replaced(epoch, Replacement::InSlot, Opened::Failed);
                    return None;
                }
            }
        }
    };
    let old = std::mem::replace(&mut **h.object(), fresh);
    drop(old);
    Some(exec(h, machine, q, sink, Mode::Cached, hash).await)
}

/// A replacement's momentary extra while it opens: the pool's bit and the
/// process's budget. [`replaced`](Self::replaced) gives both back in the
/// step after the open; dropped first, with its call (a timeout, a cancel or
/// a panic), it gives both back in a step of its own (review 2's S14-16).
struct ExtraHeld<'m> {
    machine: &'m Machine,
    budget: Option<crate::pool::ExtraBudget>,
}

impl ExtraHeld<'_> {
    fn replaced(mut self, epoch: u64, opened: Opened) {
        let budget = self.budget.take();
        self.machine
            .replaced_giving(epoch, Replacement::Extra, opened, || drop(budget));
    }
}

impl Drop for ExtraHeld<'_> {
    fn drop(&mut self) {
        if let Some(budget) = self.budget.take() {
            self.machine.extra_dropped(|| drop(budget));
        }
    }
}

/// R-0981's read at a call's end, on a connection `session` marked: closes
/// it when the read fails or finds its server changed since it opened.
async fn end_read<H: Hand>(h: &mut H) {
    let slot = h.slot();
    slot.stale.end_read = false;
    let read = read_n(slot.client()).await;
    let changed = match (&read, slot.stale.under) {
        (Some(r), Some(u)) => u.changed(r),
        _ => true,
    };
    if changed {
        slot.discard = true;
    }
}

/// `$n` parameters as `&dyn Param`, borrowed, not boxed (R-0723): runtime
/// fragments' values.
impl ToSql for &(dyn crate::Param + '_) {
    fn to_sql(
        &self,
        ty: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<tokio_postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>>
    {
        self.encode(ty, out)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    tokio_postgres::types::to_sql_checked!();
}

impl std::fmt::Debug for dyn crate::Param + '_ {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // No value: parameters are never printed.
        f.write_str("Param")
    }
}

impl Params for [&(dyn crate::Param + '_)] {
    fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn ToSql + Sync), Type)> + Send {
        self.iter().map(|p| (p as &(dyn ToSql + Sync), p.carrier()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-1220, R-0718
    #[test]
    fn a_cast_to_a_type_that_isnt_built_in_is_spotted() {
        assert!(!casts_custom("SELECT ($1::int8), ($2::text[]) FROM t"));
        assert!(!casts_custom("SELECT $1 FROM t"));
        assert!(casts_custom(
            "SELECT (($1::text)::st), ($2::\"app\".\"st\")"
        ));
        assert!(casts_custom("x = ($1::citext)"));
        assert!(casts_custom("x = ANY(($3::\"p13\".\"order_state\"[]))"));
        assert!(!casts_custom("x = ($1::numeric) AND y = ($2::bpchar)"));
    }

    // covers: R-0707
    #[test]
    fn a_shape_is_seen_once_before_its_second_use_prepares_it() {
        let mut c = Caches::new(4, 4);
        let h = stale::hash(b"SELECT 1");
        assert!(!c.seen_before(h));
        assert!(c.seen_before(h));
        // A table that's off sees nothing.
        let mut off = Caches::new(4, 0);
        assert!(!off.seen_before(h));
        assert!(!off.seen_before(h));
    }
}
