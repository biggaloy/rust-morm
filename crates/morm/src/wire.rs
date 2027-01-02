//! Follows the driver's messages on a connection behind a pooler, for what
//! the driver has no call for (R-0716, R-1317). It does four things:
//!
//! - **Describing a text with no statement left behind** ([`Wire::unname`],
//!   S15-28, S15-29). The driver's `prepare` is the only call that returns a
//!   statement's result types before a row comes, and it names every
//!   statement. Behind a PgBouncer that keeps prepared statements, a named
//!   one is shared by its text, so it can be one planned before a schema
//!   change, and takes a place in the server session's bounded cache, where
//!   it can push out one of the app's. Behind one that keeps none, it stays
//!   on the server session. So that statement's messages are sent without
//!   its name, as Postgres's unnamed statement, which PgBouncer passes
//!   through untouched: always a fresh parse, and replaced by the session's
//!   next. Only the name is taken out; the text and its positions stay.
//! - **Naming the driver's lookup statements** ([`Wire::record`]), at no
//!   round trip, for a run in one transaction with the caches off.
//! - **Catching a type lookup in the middle of a result** ([`Wire::arm`],
//!   S15-19). When a column of a `query_typed` run comes back as a type the
//!   driver doesn't know, it looks the type up through statements of its own
//!   while the run's rows fill its response channel, and past about 200 rows
//!   it never returns. The run itself is one `Parse` and one `Bind` with no
//!   statement name, and everything else the driver sends by itself, closing
//!   a dropped statement, is neither. So while such a run is armed, a
//!   `Parse` or a `Bind` that names a statement is the driver's lookup. It's
//!   never sent: the write fails, which ends the connection, and the run
//!   returns an error naming the column.
//!
//! - **Having a run describe its own result** ([`Wire::follow`], S15-36).
//!   PgBouncer prepares a cached statement again on each new server session,
//!   after a schema change too, so its columns can be others than the ones
//!   the driver learned when it prepared it, with no error from Postgres.
//!   The driver's `query_typed` reads a result by that run's own
//!   description, but parses a text. So a cached run is a `query_typed` of
//!   no text, whose `Parse` isn't sent, whose `Bind` is given the prepared
//!   statement's name, and whose `Describe` asks for the portal's columns.
//!   The driver skips the `Parse`'s answer and never needs it.
//!
//!   When such a run's columns hold a type the connection has never met, the
//!   driver would look it up in the middle of the result, as above. So the
//!   answer is kept aside ([`Kept`]) and the driver told it has no columns.
//!   Once the types have been looked up, [`Wire::replay`] hands it over as
//!   the answer to one more `query_typed`, which isn't sent: the statement
//!   itself runs once.
//!
//! The messages are followed from the connection's first byte, where the
//! driver hands them over: inside the TLS stream when there is one, else at
//! the socket ([`Reader`], [`Writer`]).

use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::types::Type;

/// A connection's watch.
#[derive(Default)]
pub(crate) struct Wire {
    /// The driver's messages pass inside a TLS stream, so what the socket
    /// carries is encrypted.
    tls: AtomicBool,
    state: Mutex<State>,
}

/// Which of a connection's two streams a byte passes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Socket,
    #[cfg(feature = "tls")]
    Tls,
}

/// The most a result of a type the connection has never met may take while
/// the type is looked up (owner decision, 2027-01-02, choice B).
pub(crate) const KEPT_MAX: usize = 16 << 20;

#[derive(Default)]
struct State {
    /// A run whose lookups must be caught is on.
    armed: bool,
    sent: Sent,
    got: Got,
    /// The armed run's row description, the whole message.
    fields: Option<Vec<u8>>,
    /// The lookup caught: the type it asked for, when the message says.
    caught: Option<Option<u32>>,
    /// The statements prepared by name since [`Wire::record`].
    prepared: Option<Vec<Prepared>>,
    unnamed: Unnamed,
    /// The prepares whose statement's name is wanted ([`Wire::naming`]).
    naming: Vec<Naming>,
    /// The runs followed, in the order the driver sends them.
    runs: Vec<Run>,
    /// What becomes of the run being sent.
    sending: Sending,
    /// How many `ReadyForQuery`s the messages sent ask for, after the
    /// login's, and how many have come, the login's too.
    asked: u64,
    answered: u64,
    /// The last id given to a run or a prepare.
    last: u64,
    /// The types met that aren't built in, which the driver has looked up
    /// and keeps.
    met: Vec<u32>,
    /// Part of a row description, until the rest of it comes.
    held: Vec<u8>,
    pub(crate) log: std::collections::VecDeque<String>,
}

/// A prepare whose statement's name is wanted.
struct Naming {
    id: u64,
    text: Box<str>,
    name: Option<Arc<str>>,
}

/// A run whose answer is read by its own description.
struct Run {
    id: u64,
    stage: Stage,
}

enum Stage {
    /// Not sent yet: to go as a run of the prepared statement of this name,
    /// or as it is.
    Ready(Option<Arc<str>>),
    /// Sent: its answer comes after this many `ReadyForQuery`s.
    Sent(u64),
    /// The same, and its rows are being kept aside.
    Keeping(u64, Kept),
    /// All of its answer is.
    Kept(Kept),
    /// The driver's next run: not to be sent, but answered from this.
    Replay(Kept),
    /// The same, once this many `ReadyForQuery`s have come.
    Answer(u64, Kept),
}

/// What becomes of the messages of the run being sent, from its `Parse` on.
#[derive(Default)]
enum Sending {
    /// They go out.
    #[default]
    AsTheyAre,
    /// They go out as a run of the prepared statement of this name.
    Of(Arc<str>),
    /// None does.
    Nothing,
}

/// The answer of a run whose columns hold a type the connection had never
/// met, kept until the type has been looked up.
#[derive(Default)]
pub(crate) struct Kept {
    /// The messages that answer the driver's `query_typed`, as the server
    /// sent them.
    raw: Vec<u8>,
    /// Those types.
    pub(crate) types: Vec<u32>,
    /// It took more than [`KEPT_MAX`], so its rows are gone.
    pub(crate) over: bool,
}

impl Kept {
    fn keep(&mut self, piece: &[u8]) {
        if !self.over && self.raw.len() + piece.len() > KEPT_MAX {
            (self.over, self.raw) = (true, Vec::new());
        }
        if !self.over {
            self.raw.extend_from_slice(piece);
        }
    }
}

/// `ParseComplete` and `BindComplete`, which come before a row description.
const BOUND: [u8; 10] = [b'1', 0, 0, 0, 4, b'2', 0, 0, 0, 4];
/// `NoData`: the run returns no columns.
const NO_DATA: [u8; 5] = [b'n', 0, 0, 0, 4];

/// Writes one message: its tag, its length, and its body's parts.
fn put(out: &mut Vec<u8>, tag: u8, body: &[&[u8]]) {
    let len = 4 + body.iter().map(|part| part.len()).sum::<usize>();
    out.push(tag);
    out.extend(
        u32::try_from(len)
            .expect("a message's length")
            .to_be_bytes(),
    );
    for part in body {
        out.extend_from_slice(part);
    }
}

impl State {
    /// Whether any message the driver sends now must be read whole.
    fn rewrites(&self) -> bool {
        !self.unnamed.idle()
            || self.prepared.is_some()
            || !self.naming.is_empty()
            || !matches!(self.sending, Sending::AsTheyAre)
            || self.runs.iter().any(Run::unsent)
    }

    /// Takes all of `buf`, and writes what goes out in its place.
    fn rewrite(&mut self, buf: &[u8], out: &mut Vec<u8>) -> Result<(), Cut> {
        let mut at = 0;
        // The rest of a message partly written before.
        while at < buf.len() && !self.sent.between() {
            let n = self.sent.skip.clamp(1, buf.len() - at);
            let asked = &mut self.asked;
            self.sent.follow(&buf[at..at + n], &mut false, |tag, _, _| {
                *asked += u64::from(asks(tag));
            });
            at += n;
        }
        out.extend_from_slice(&buf[..at]);
        while at < buf.len() {
            // The driver offers whole messages, so this is never cut; if it
            // ever were, a name it holds must not reach the server.
            let end = buf
                .get(at + 1..at + 5)
                .map(|len| at + 1 + u32::from_be_bytes(len.try_into().expect("four")) as usize)
                .filter(|&end| end <= buf.len() && end >= at + 5)
                .ok_or(Cut)?;
            self.message(&buf[at..end], out)?;
            at = end;
        }
        Ok(())
    }

    /// Writes what goes out in place of one message of the driver's.
    fn message(&mut self, whole: &[u8], out: &mut Vec<u8>) -> Result<(), Cut> {
        let (tag, body) = (whole[0], &whole[5..]);
        self.log.push_back(format!("> {} {:?} ask{} ans{}", tag as char, String::from_utf8_lossy(&body[..body.len().min(60)]), self.asked, self.answered));
        let named = body.first().is_some_and(|&b| b != 0);
        if tag == b'P' && !named {
            self.start();
        }
        match (&self.sending, tag) {
            (Sending::AsTheyAre, _) => {}
            (Sending::Of(_), b'P') => return Ok(()),
            // To the unnamed portal, of the unnamed statement.
            (Sending::Of(name), b'B') if body.starts_with(&[0, 0]) => {
                put(out, tag, &[&[0], name.as_bytes(), &body[1..]]);
                return Ok(());
            }
            (Sending::Of(_), b'D') if body == b"S\0" => {
                self.sending = Sending::AsTheyAre;
                put(out, tag, &[b"P\0"]);
                return Ok(());
            }
            // Another version of the driver sends something else: an error,
            // never a run of the wrong statement.
            (Sending::Of(_), _) => return Err(Cut),
            (Sending::Nothing, _) => {
                if tag == b'S' {
                    self.sending = Sending::AsTheyAre;
                }
                return Ok(());
            }
        }
        self.asked += u64::from(asks(tag));
        if tag == b'P' && named {
            self.prepares(body);
        }
        if !self.unnamed.message(tag, body, out) {
            out.extend_from_slice(whole);
        }
        Ok(())
    }

    /// The driver sends a `query_typed`: the next run followed, if any.
    fn start(&mut self) {
        let Some(run) = self.runs.iter_mut().find(|run| run.unsent()) else {
            return;
        };
        // The login's comes first.
        let after = self.asked + 1;
        (run.stage, self.sending) = match std::mem::replace(&mut run.stage, Stage::Sent(after)) {
            Stage::Ready(Some(name)) => (Stage::Sent(after), Sending::Of(name)),
            Stage::Replay(kept) => (Stage::Answer(after, kept), Sending::Nothing),
            _ => (Stage::Sent(after), Sending::AsTheyAre),
        };
    }

    /// The driver prepares a statement under a name.
    fn prepares(&mut self, body: &[u8]) {
        let Some(new) = prepared(body) else { return };
        let mut wanted = self.naming.iter_mut();
        if let Some(n) = wanted.find(|n| n.name.is_none() && *n.text == *new.text) {
            n.name = Some(new.name.as_str().into());
        }
        if let Some(all) = &mut self.prepared {
            all.push(new);
        }
    }

    /// Follows `buf`, which was read. `true` when the driver is to get what
    /// `out` holds then, which may be nothing, instead of it.
    fn read(&mut self, buf: &[u8], out: &mut Vec<u8>) -> bool {
        let (mut at, mut differs) = (0, false);
        while at < buf.len() {
            let (n, tag, ends) = self.got.piece(&buf[at..]);
            let piece = &buf[at..at + n];
            if ends || n > 1 { let l = format!("< {} n{n} ends{ends} ans{} ask{} runs{:?}", tag as char, self.answered, self.asked, self.runs.iter().map(|r| match &r.stage { Stage::Ready(_) => "ready".into(), Stage::Sent(a) => format!("sent{a}"), Stage::Keeping(a, _) => format!("keep{a}"), Stage::Kept(_) => "kept".into(), Stage::Replay(_) => "replay".into(), Stage::Answer(a, _) => format!("answer{a}") }).collect::<Vec<String>>()); self.log.push_back(l); if self.log.len() > 120 { self.log.pop_front(); } }
            match self.sift(tag, piece, ends) {
                None if differs => out.extend_from_slice(piece),
                None => {}
                Some(instead) => {
                    if !differs {
                        out.extend_from_slice(&buf[..at]);
                        differs = true;
                    }
                    out.extend_from_slice(&instead);
                }
            }
            at += n;
            if !ends {
                continue;
            }
            match tag {
                b'Z' => {
                    self.answered += 1;
                    while let Some(raw) = self.answer() {
                        if !differs {
                            out.extend_from_slice(&buf[..at]);
                            differs = true;
                        }
                        out.extend_from_slice(&raw);
                    }
                }
                // A `COPY FROM STDIN` has begun. The driver sent a `Sync`
                // with it and sends another at its end, and Postgres ignores
                // the first.
                b'G' => self.asked -= 1,
                _ => {}
            }
        }
        differs
    }

    /// What the driver gets in place of a piece of a message, `None` for the
    /// piece itself.
    fn sift(&mut self, tag: u8, piece: &[u8], ends: bool) -> Option<Vec<u8>> {
        if tag == b'T' && self.armed && self.fields.is_none() {
            self.held.extend_from_slice(piece);
            if ends {
                self.fields = Some(std::mem::take(&mut self.held));
            }
            return None;
        }
        let now = self.answered;
        let i = self.runs.iter().position(
            |run| matches!(run.stage, Stage::Sent(after) | Stage::Keeping(after, _) if after == now),
        )?;
        let stage = &mut self.runs[i].stage;
        match (stage, tag) {
            (Stage::Sent(_), b'T') => {
                // Nothing of it may reach the driver before all of it is
                // read.
                let whole = if ends && self.held.is_empty() {
                    None
                } else {
                    self.held.extend_from_slice(piece);
                    if !ends {
                        return Some(Vec::new());
                    }
                    Some(std::mem::take(&mut self.held))
                };
                let all = whole.as_deref().unwrap_or(piece);
                let unmet = |oid: &u32| Type::from_oid(*oid).is_none() && !self.met.contains(oid);
                let types: Vec<u32> = fields(all).map(|(_, oid)| oid).filter(unmet).collect();
                if types.is_empty() {
                    self.runs.remove(i);
                    return whole;
                }
                let kept = Kept {
                    raw: [&BOUND, all].concat(),
                    types,
                    over: false,
                };
                self.runs[i].stage = Stage::Keeping(now, kept);
                Some(NO_DATA.to_vec())
            }
            (Stage::Keeping(_, kept), b'D') => {
                kept.keep(piece);
                Some(Vec::new())
            }
            (Stage::Keeping(_, kept), b'C') => {
                kept.keep(piece);
                None
            }
            (Stage::Keeping(_, kept), b'Z') => {
                kept.keep(piece);
                if ends {
                    self.runs[i].stage = Stage::Kept(std::mem::take(kept));
                }
                None
            }
            // It failed, or returns no columns.
            (_, b'E' | b'n') if ends => {
                self.runs.remove(i);
                None
            }
            _ => None,
        }
    }

    /// The answer kept for a run that is answered now, if any.
    fn answer(&mut self) -> Option<Vec<u8>> {
        let now = self.answered;
        let due = |run: &Run| matches!(run.stage, Stage::Answer(after, _) if after == now);
        let i = self.runs.iter().position(due)?;
        match self.runs.remove(i).stage {
            Stage::Answer(_, kept) => Some(kept.raw),
            _ => None,
        }
    }
}

impl Run {
    fn unsent(&self) -> bool {
        matches!(self.stage, Stage::Ready(_) | Stage::Replay(_))
    }
}

/// Whether the server answers a message with a `ReadyForQuery`.
fn asks(tag: u8) -> bool {
    matches!(tag, b'S' | b'Q')
}

/// Which statements go out without their names.
#[derive(Default)]
struct Unnamed {
    /// The text [`Wire::unname`] gave, until the `Parse` that holds it.
    text: Option<Box<str>>,
    /// Each such statement's name for the driver, until its `Close` or
    /// [`Wire::forget`], the newest last.
    names: Vec<Vec<u8>>,
}

impl Unnamed {
    fn idle(&self) -> bool {
        self.text.is_none() && self.names.is_empty()
    }

    /// Writes what goes out in place of one of these statements' own
    /// messages; `false` for any other.
    fn message(&mut self, tag: u8, body: &[u8], out: &mut Vec<u8>) -> bool {
        let string = |at: usize| {
            let rest = body.get(at..)?;
            Some(&rest[..rest.iter().position(|&b| b == 0)?])
        };
        // What's before the name, the name, and what takes the former's
        // place.
        let parts = match tag {
            b'P' => string(0).and_then(|name| {
                let text = string(name.len() + 1)?;
                if name.is_empty() || self.text.as_deref().map(str::as_bytes) != Some(text) {
                    return None;
                }
                self.text = None;
                self.names.push(name.to_vec());
                Some((0, name, &[][..]))
            }),
            b'B' => string(0).and_then(|portal| {
                let kept = portal.len() + 1;
                Some((kept, string(kept)?, &body[..kept]))
            }),
            // The unnamed statement may be another run's by the time the
            // driver closes this one, which can be long after, when its last
            // row drops, and its name could be another client's. So the
            // unnamed portal is closed instead, which no run keeps past its
            // own messages, and gives the same answer.
            b'C' if body.first() == Some(&b'S') => string(1).map(|name| (1, name, &b"P"[..])),
            b'D' if body.first() == Some(&b'S') => string(1).map(|name| (1, name, &b"S"[..])),
            _ => None,
        };
        let Some((kept, name, before)) = parts else {
            return false;
        };
        let Some(known) = self.names.iter().position(|n| n == name) else {
            return false;
        };
        if tag == b'C' {
            self.names.remove(known);
        }
        put(out, tag, &[before, &body[kept + name.len()..]]);
        true
    }
}

/// A message cut off where it can't be read, or not one the driver sends
/// there.
struct Cut;

/// A statement the driver prepared under a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prepared {
    pub(crate) name: String,
    pub(crate) text: String,
}

/// A column the driver would have looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unknown {
    pub(crate) column: String,
    pub(crate) oid: u32,
}

/// Where the sent bytes are in their messages.
#[derive(Clone, Copy, Default)]
struct Sent {
    /// The startup packet has been sent: each message after it has a tag.
    started: bool,
    /// The message's first bytes: its tag, its length, and up to two of its
    /// body, or an untagged packet's length and code.
    head: [u8; 8],
    have: usize,
    /// The message's bytes still to pass over.
    skip: usize,
}

/// `SSLRequest`'s code: the server answers it with one byte.
const SSL_REQUEST: u32 = 80_877_103;

impl Sent {
    /// Whether the next byte starts a message.
    fn between(&self) -> bool {
        self.started && self.have == 0 && self.skip == 0
    }

    /// Follows `buf`; `on` gets each message's tag, the two bytes its body
    /// starts with, and its offset in `buf` just past them. `ssl` is set by
    /// an `SSLRequest`.
    fn follow(&mut self, mut buf: &[u8], ssl: &mut bool, mut on: impl FnMut(u8, [u8; 2], usize)) {
        let whole = buf.len();
        while !buf.is_empty() {
            if self.skip > 0 {
                let n = self.skip.min(buf.len());
                self.skip -= n;
                buf = &buf[n..];
                continue;
            }
            self.head[self.have] = buf[0];
            self.have += 1;
            buf = &buf[1..];
            let word = |at: usize| {
                u32::from_be_bytes(self.head[at..at + 4].try_into().expect("four bytes"))
            };
            if !self.started {
                if self.have == 8 {
                    self.have = 0;
                    self.skip = (word(0) as usize).saturating_sub(8);
                    if word(4) == SSL_REQUEST {
                        *ssl = true;
                    } else {
                        self.started = true;
                    }
                }
            } else if self.have >= 5 {
                let body = (word(1) as usize).saturating_sub(4);
                if self.have == 5 + body.min(2) {
                    let mut first = [0; 2];
                    first[..body.min(2)].copy_from_slice(&self.head[5..self.have]);
                    self.skip = body - body.min(2);
                    on(self.head[0], first, whole - buf.len());
                    self.have = 0;
                }
            }
        }
    }
}

/// Whether a message is part of a type lookup: a `Parse` naming its
/// statement, or a `Bind`, to the unnamed portal, of a named one.
fn is_lookup(tag: u8, body: [u8; 2]) -> bool {
    match tag {
        b'P' => body[0] != 0,
        b'B' => body[0] == 0 && body[1] != 0,
        _ => false,
    }
}

/// The statement a `Parse` names, from its body: two strings, each ended by
/// a zero byte, then its parameters' types.
fn prepared(body: &[u8]) -> Option<Prepared> {
    let mut parts = body.split(|&b| b == 0);
    let mut next = || Some(std::str::from_utf8(parts.next()?).ok()?.to_owned());
    Some(Prepared {
        name: next()?,
        text: next()?,
    })
}

/// The type a lookup's `Bind` asks for, its one parameter, read from the
/// statement's name on.
fn asked(after: &[u8]) -> Option<u32> {
    let name = after.iter().position(|&b| b == 0)?;
    let rest = &after[name + 1..];
    let half = |at: usize| Some(u16::from_be_bytes(rest.get(at..at + 2)?.try_into().ok()?));
    let formats = usize::from(half(0)?);
    let at = 2 + 2 * formats;
    if half(at)? != 1 || rest.get(at + 2..at + 6)? != [0, 0, 0, 4] {
        return None;
    }
    Some(u32::from_be_bytes(
        rest.get(at + 6..at + 10)?.try_into().ok()?,
    ))
}

/// Where the received bytes are in their messages.
#[derive(Default)]
struct Got {
    /// The next byte answers an `SSLRequest`.
    answer: bool,
    head: [u8; 5],
    have: usize,
    skip: usize,
}

impl Got {
    /// The next piece of `buf`, which isn't empty: how many bytes, the tag
    /// of the message they're of, and whether they end it. A message that
    /// `buf` holds all of is one piece.
    fn piece(&mut self, buf: &[u8]) -> (usize, u8, bool) {
        if std::mem::take(&mut self.answer) {
            return (1, 0, true);
        }
        let len = |head: &[u8]| u32::from_be_bytes(head.try_into().expect("four bytes")) as usize;
        if self.skip == 0 {
            if self.have == 0
                && let Some(head) = buf.get(1..5)
                && let Some(whole) = buf.get(..1 + len(head).max(4))
            {
                return (whole.len(), buf[0], true);
            }
            let n = (5 - self.have).min(buf.len());
            self.head[self.have..self.have + n].copy_from_slice(&buf[..n]);
            self.have += n;
            if self.have == 5 {
                self.have = 0;
                self.skip = len(&self.head[1..]).saturating_sub(4);
                return (n, self.head[0], self.skip == 0);
            }
            return (n, self.head[0], false);
        }
        let n = self.skip.min(buf.len());
        self.skip -= n;
        (n, self.head[0], self.skip == 0)
    }
}

/// Each column's name and type in a `RowDescription`, the whole message.
fn fields(message: &[u8]) -> impl Iterator<Item = (&[u8], u32)> {
    // Its tag, its length, and how many columns there are.
    let mut rest = message.get(7..).unwrap_or(&[]);
    std::iter::from_fn(move || {
        let end = rest.iter().position(|&b| b == 0)?;
        let name = &rest[..end];
        // The table's oid, the column's number, then the type's oid, its
        // size, its modifier and the format.
        let after = rest.get(end + 1..end + 19)?;
        rest = &rest[end + 19..];
        Some((name, u32::from_be_bytes(after[6..10].try_into().ok()?)))
    })
}

/// The columns of a `RowDescription`, by name and type.
fn columns(message: &[u8]) -> Vec<Unknown> {
    fields(message)
        .map(|(name, oid)| Unknown {
            column: String::from_utf8_lossy(name).into_owned(),
            oid,
        })
        .collect()
}

impl Wire {
    pub(crate) fn dump(&self) { for l in &self.state().log { eprintln!("{l}"); } }
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The driver's messages pass inside a TLS stream from here on.
    #[cfg(feature = "tls")]
    pub(crate) fn encrypted(&self) {
        self.tls.store(true, Ordering::Release);
    }

    fn watches(&self, layer: Layer) -> bool {
        (layer != Layer::Socket) == self.tls.load(Ordering::Acquire)
    }

    /// Sends the next statement the driver prepares with the text `text`
    /// with no name, for as long as the driver holds it.
    pub(crate) fn unname(&self, text: &str) {
        self.state().unnamed.text = Some(text.into());
    }

    /// The prepare [`unname`](Self::unname) was for returned an error. The
    /// driver never closes a statement it didn't get, so its name would stay
    /// for the connection's life, and every later message be searched for it
    /// (S15-39).
    pub(crate) fn forget(&self) {
        let unnamed = &mut self.state().unnamed;
        // The text is still here when the driver sent nothing.
        if unnamed.text.take().is_none() {
            unnamed.names.pop();
        }
    }

    /// How many statements go without their names now.
    #[cfg(test)]
    pub(crate) fn unnamed(&self) -> usize {
        let unnamed = &self.state().unnamed;
        unnamed.names.len() + usize::from(unnamed.text.is_some())
    }

    /// Keeps each statement the driver prepares under a name from here on,
    /// until [`recorded`](Self::recorded).
    pub(crate) fn record(&self) {
        self.state().prepared = Some(Vec::new());
    }

    /// What [`record`](Self::record) kept, in the order it was sent, whether
    /// or not the server took it, an unnamed one under the driver's name.
    pub(crate) fn recorded(&self) -> Vec<Prepared> {
        self.state().prepared.take().unwrap_or_default()
    }

    /// Catches the driver's type lookup from here on, until
    /// [`disarm`](Self::disarm).
    pub(crate) fn arm(&self) {
        let mut state = self.state();
        state.armed = true;
        state.fields = None;
        state.held.clear();
    }

    /// Ends [`arm`](Self::arm): the columns the driver would have looked up,
    /// empty when they can't be told, if a lookup was caught, which closed
    /// the connection.
    pub(crate) fn disarm(&self) -> Option<Vec<Unknown>> {
        let mut state = self.state();
        state.armed = false;
        let fields = state.fields.take();
        let asked = state.caught?;
        let mut columns = fields.as_deref().map(columns).unwrap_or_default();
        columns.retain(|c| match asked {
            Some(oid) => c.oid == oid,
            None => Type::from_oid(c.oid).is_none(),
        });
        Some(columns)
    }

    /// Whether a lookup was caught, so this side ended the connection.
    pub(crate) fn caught(&self) -> bool {
        self.state().caught.is_some()
    }

    /// Keeps the name the driver gives the next statement it prepares with
    /// the text `text`, for [`named`](Self::named).
    pub(crate) fn naming(&self, text: &str) -> u64 {
        let state = &mut *self.state();
        state.last += 1;
        state.naming.push(Naming {
            id: state.last,
            text: text.into(),
            name: None,
        });
        state.last
    }

    /// Ends [`naming`](Self::naming): the name, when the statement was sent.
    pub(crate) fn named(&self, id: u64) -> Option<Arc<str>> {
        let naming = &mut self.state().naming;
        let i = naming.iter().position(|n| n.id == id)?;
        naming.swap_remove(i).name
    }

    /// The driver has looked up every type of these columns.
    pub(crate) fn met(&self, columns: &[tokio_postgres::Column]) {
        let met = &mut self.state().met;
        for column in columns {
            let oid = column.type_().oid();
            if Type::from_oid(oid).is_none() && !met.contains(&oid) {
                met.push(oid);
            }
        }
    }

    /// Follows the driver's next `query_typed`, until
    /// [`finish`](Self::finish): its answer is kept aside when its columns
    /// hold a type the connection has never met. Given a prepared
    /// statement's name, it's sent as a run of that one, and its text, which
    /// is then empty, isn't.
    pub(crate) fn follow(&self, statement: Option<Arc<str>>) -> u64 {
        self.expect(Stage::Ready(statement))
    }

    fn expect(&self, stage: Stage) -> u64 {
        let state = &mut *self.state();
        state.last += 1;
        state.runs.push(Run {
            id: state.last,
            stage,
        });
        state.last
    }

    /// Ends [`follow`](Self::follow), once the run's rows have been read or
    /// it has failed: its answer, when it was kept aside.
    pub(crate) fn finish(&self, id: u64) -> Option<Kept> {
        let runs = &mut self.state().runs;
        let i = runs.iter().position(|run| run.id == id)?;
        match runs.remove(i).stage {
            Stage::Kept(kept) => Some(kept),
            _ => None,
        }
    }

    /// Answers the driver's next `query_typed`, which isn't sent, with a
    /// result that was kept aside, once its types have been looked up.
    pub(crate) fn replay(&self, kept: Kept) {
        self.expect(Stage::Replay(kept));
    }

    /// Before `buf` is written: refuses it when it holds a type lookup, and
    /// when it may hold a message to change, takes all of it and writes what
    /// goes in its place to `out`.
    fn sending(&self, layer: Layer, buf: &[u8], out: &mut Vec<u8>) -> io::Result<Write> {
        if !self.watches(layer) {
            return Ok(Write::AsItIs);
        }
        let state = &mut *self.state();
        if state.armed && state.caught.is_none() {
            // On a copy: the write may take only part of `buf`.
            let mut sent = state.sent;
            let mut caught = None;
            let look = |tag, body, at: usize| {
                if caught.is_none() && is_lookup(tag, body) {
                    // The statement's name starts at the body's second byte.
                    let named = (tag == b'B').then(|| asked(&buf[at.saturating_sub(1)..]));
                    caught = Some(named.flatten());
                }
            };
            sent.follow(buf, &mut false, look);
            state.caught = caught;
        }
        if state.caught.is_some() {
            return Err(io::Error::other(
                "morm closed the connection: the driver was about to look a result type up \
                 in the middle of the result",
            ));
        }
        if !state.rewrites() {
            return Ok(Write::AsItIs);
        }
        state.rewrite(buf, out).map_err(|Cut| {
            io::Error::other("morm closed the connection: the driver sent a message it can't read")
        })?;
        let answers = |run: &Run| matches!(run.stage, Stage::Answer(..));
        Ok(Write::Instead {
            answer: state.runs.iter().any(answers),
        })
    }

    /// `buf` was written as it was.
    fn sent(&self, layer: Layer, buf: &[u8]) {
        if self.watches(layer) {
            let state = &mut *self.state();
            let (mut ssl, mut asked) = (false, 0);
            let mut tags = String::new();
            let on = |tag, _, _| { tags.push(tag as char); asked += u64::from(asks(tag)) };
            state.sent.follow(buf, &mut ssl, on);
            state.asked += asked;
            if !tags.is_empty() { state.log.push_back(format!(">> {tags}")); }
            state.got.answer |= ssl;
        }
    }

    /// `buf` was read: `true` when the driver is to get what `out` holds
    /// then, which may be nothing, instead of it.
    fn got(&self, layer: Layer, buf: &[u8], out: &mut Vec<u8>) -> bool {
        self.watches(layer) && self.state().read(buf, out)
    }

    /// The answer of a run that wasn't sent, when it's the next to come.
    fn answer(&self, layer: Layer) -> Option<Vec<u8>> {
        self.watches(layer).then(|| self.state().answer()).flatten()
    }
}

/// What a write becomes.
#[derive(Debug, PartialEq, Eq)]
enum Write {
    AsItIs,
    /// All of it is replaced. `answer`: a run that isn't sent has an answer
    /// for the driver to read.
    Instead {
        answer: bool,
    },
}

/// Reads the driver's messages from a stream, by way of a [`Wire`] when
/// there is one.
#[derive(Default)]
pub(crate) struct Reader {
    /// What the driver hasn't taken yet of what it gets in place of the
    /// stream's bytes, from `at` on.
    out: Vec<u8>,
    at: usize,
}

impl Reader {
    pub(crate) fn poll_read<S: AsyncRead + Unpin>(
        &mut self,
        wire: Option<&Wire>,
        layer: Layer,
        mut from: Pin<&mut S>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let Some(wire) = wire else {
            return from.poll_read(cx, buf);
        };
        loop {
            if self.at == self.out.len() {
                (self.out, self.at) = (wire.answer(layer).unwrap_or_default(), 0);
            }
            if self.at < self.out.len() {
                let n = buf.remaining().min(self.out.len() - self.at);
                buf.put_slice(&self.out[self.at..self.at + n]);
                self.at += n;
                return Poll::Ready(Ok(()));
            }
            let before = buf.filled().len();
            ready!(from.as_mut().poll_read(cx, buf))?;
            let new = &buf.filled()[before..];
            if new.is_empty() || !wire.got(layer, new, &mut self.out) {
                return Poll::Ready(Ok(()));
            }
            // With nothing for the driver yet, the stream is read again:
            // returning no bytes would say that it ended.
            buf.set_filled(before);
        }
    }
}

/// Writes the driver's messages to a stream, by way of a [`Wire`] when there
/// is one.
#[derive(Default)]
pub(crate) struct Writer {
    /// Rewritten bytes the stream hasn't taken yet, from `at` on.
    out: Vec<u8>,
    at: usize,
}

/// What a [`Writer`] keeps for its next rewritten bytes.
const SMALL: usize = 4096;

impl Writer {
    pub(crate) fn poll_write<S: AsyncWrite + Unpin>(
        &mut self,
        wire: Option<&Wire>,
        layer: Layer,
        mut to: Pin<&mut S>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let Some(wire) = wire else {
            return to.poll_write(cx, buf);
        };
        ready!(self.poll_out(to.as_mut(), cx))?;
        if let Write::Instead { answer } = wire.sending(layer, buf, &mut self.out)? {
            if answer {
                // The driver's task reads before it writes: once more, for
                // the answer, which no stream wakes it for.
                cx.waker().wake_by_ref();
            }
            // All of `buf` is taken: what the stream doesn't take now goes
            // before anything else, at the latest in the flush that the
            // driver ends each batch with.
            if let Poll::Ready(Err(e)) = self.poll_out(to, cx) {
                return Poll::Ready(Err(e));
            }
            return Poll::Ready(Ok(buf.len()));
        }
        let n = ready!(to.poll_write(cx, buf))?;
        wire.sent(layer, &buf[..n]);
        Poll::Ready(Ok(n))
    }

    /// Writes what's left of the rewritten bytes: before a flush or a
    /// shutdown, too.
    pub(crate) fn poll_out<S: AsyncWrite + Unpin>(
        &mut self,
        mut to: Pin<&mut S>,
        cx: &mut Context<'_>,
    ) -> Poll<io::Result<()>> {
        while self.at < self.out.len() {
            match ready!(to.as_mut().poll_write(cx, &self.out[self.at..]))? {
                0 => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                n => self.at += n,
            }
        }
        // A cached run's few bytes need no allocation of their own.
        if self.out.capacity() > SMALL {
            self.out = Vec::new();
        }
        self.out.clear();
        self.at = 0;
        Poll::Ready(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tagged(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend((body.len() as u32 + 4).to_be_bytes());
        out.extend(body);
        out
    }

    /// An `SSLRequest` and a startup packet.
    fn start() -> Vec<u8> {
        let mut out = vec![0, 0, 0, 8];
        out.extend(SSL_REQUEST.to_be_bytes());
        out.extend([0, 0, 0, 17, 0, 3, 0, 0]);
        out.extend(b"user\0x\0\0\0");
        out
    }

    /// The run `query_typed` sends, and a dropped statement's close before.
    fn run() -> Vec<u8> {
        let mut out = tagged(b'C', b"Ss9\0");
        out.extend(tagged(b'S', b""));
        out.extend(tagged(b'P', b"\0SELECT 1\0\0\0"));
        out.extend(tagged(b'B', b"\0\0\0\0\0\0\0\x01\0\x01"));
        out.extend(tagged(b'D', b"S\0"));
        out.extend(tagged(b'E', b"\0\0\0\0\0"));
        out.extend(tagged(b'S', b""));
        out
    }

    fn description() -> Vec<u8> {
        let mut body = vec![0, 2];
        for (name, oid) in [("id", 20_u32), ("tag", 16_412)] {
            body.extend(name.as_bytes());
            body.extend([0, 0, 0, 0, 1, 0, 1]);
            body.extend(oid.to_be_bytes());
            body.extend([0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 1]);
        }
        tagged(b'T', &body)
    }

    fn lookup_bind(oid: u32) -> Vec<u8> {
        let mut body = b"\0s7\0\0\x01\0\x01\0\x01\0\0\0\x04".to_vec();
        body.extend(oid.to_be_bytes());
        body.extend([0, 1, 0, 1]);
        tagged(b'B', &body)
    }

    /// Writes `bytes` in pieces of `n`, none of them changed.
    fn send(w: &Wire, bytes: &[u8], n: usize) -> io::Result<()> {
        let mut rest = bytes;
        while !rest.is_empty() {
            // The whole rest is offered, as the driver does, and `n` taken.
            let mut out = Vec::new();
            if w.sending(Layer::Socket, rest, &mut out)? != Write::AsItIs {
                assert_eq!(out, rest);
                break;
            }
            let (now, later) = rest.split_at(n.min(rest.len()));
            w.sent(Layer::Socket, now);
            rest = later;
        }
        Ok(())
    }

    /// Reads `bytes` in pieces of `n`: what the driver gets.
    fn receive(w: &Wire, bytes: &[u8], n: usize) -> Vec<u8> {
        let mut all = Vec::new();
        for piece in bytes.chunks(n) {
            let mut out = Vec::new();
            let instead = w.got(Layer::Socket, piece, &mut out);
            all.extend(if instead { &out } else { piece });
        }
        all
    }

    // covers: R-0716
    #[test]
    fn a_lookup_is_caught_however_the_bytes_are_cut() {
        for n in [1, 2, 3, 5, 7, 11, 4096] {
            for (lookup, asked) in [
                (tagged(b'P', b"s1\0SELECT t.typname\0\0\0"), None),
                (lookup_bind(16_412), Some(16_412)),
            ] {
                let w = Wire::default();
                send(&w, &start(), n).unwrap();
                receive(&w, b"N", n);
                receive(&w, &tagged(b'R', &[0; 4]), n);
                receive(&w, &tagged(b'Z', b"I"), n);
                // Not armed, a named statement is no one's business.
                send(&w, &lookup, n).unwrap();
                w.arm();
                send(&w, &run(), n).unwrap();
                receive(&w, &tagged(b'1', b""), n);
                receive(&w, &description(), n);
                receive(&w, &tagged(b'D', &[0; 40]), n);
                assert!(send(&w, &lookup, n).is_err(), "{n} {asked:?}");
                assert!(w.caught());
                let want = Unknown {
                    column: "tag".to_owned(),
                    oid: 16_412,
                };
                assert_eq!(w.disarm(), Some(vec![want]), "{n} {asked:?}");
            }
        }
    }

    // covers: R-0716
    #[test]
    fn the_statements_prepared_by_name_are_recorded() {
        for n in [1, 2, 3, 7, 4096] {
            let w = Wire::default();
            send(&w, &start()[8..], n).unwrap();
            send(&w, &tagged(b'P', b"s1\0SELECT 1\0\0\0"), n).unwrap();
            w.record();
            send(&w, &run(), n).unwrap();
            send(&w, &tagged(b'P', b"s2\0SELECT 2\0\0\0"), n).unwrap();
            send(&w, &lookup_bind(1), n).unwrap();
            send(&w, &tagged(b'P', b"s3\0SELECT $1\0\0\x01\0\0\0\x1a"), n).unwrap();
            let statement = |name: &str, text: &str| Prepared {
                name: name.to_owned(),
                text: text.to_owned(),
            };
            let want = [statement("s2", "SELECT 2"), statement("s3", "SELECT $1")];
            assert_eq!(w.recorded(), want, "{n}");
            assert!(!w.state().rewrites());
            send(&w, &tagged(b'P', b"s4\0SELECT 4\0\0\0"), n).unwrap();
            assert_eq!(w.recorded(), []);
        }
    }

    /// A stream that takes at most `n` bytes at a time, and none every other
    /// time.
    struct Slow {
        got: Vec<u8>,
        n: usize,
        full: bool,
    }

    impl AsyncWrite for Slow {
        fn poll_write(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            self.full = !self.full;
            if self.full {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            let n = self.n.min(buf.len());
            self.got.extend(&buf[..n]);
            Poll::Ready(Ok(n))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    /// Writes `bytes` as the driver does, offering all that's left each
    /// time, then flushes.
    async fn write(w: &Wire, writer: &mut Writer, to: &mut Slow, bytes: &[u8]) -> io::Result<()> {
        let mut rest = bytes;
        while !rest.is_empty() {
            let n = std::future::poll_fn(|cx| {
                writer.poll_write(Some(w), Layer::Socket, Pin::new(&mut *to), cx, rest)
            })
            .await?;
            rest = &rest[n..];
        }
        std::future::poll_fn(|cx| writer.poll_out(Pin::new(&mut *to), cx)).await
    }

    // A statement described with no name: its messages go out as the unnamed
    // statement's, whatever is before and after them and however few bytes
    // the stream takes, and every other message as it was.
    // covers: R-0716
    #[tokio::test]
    async fn a_statement_is_sent_without_its_name() {
        let prepare = |name: &str, text: &str| {
            let mut out = tagged(b'P', format!("{name}\0{text}\0\0\x01\0\0\0\x14").as_bytes());
            out.extend(tagged(b'D', format!("S{name}\0").as_bytes()));
            out.extend(tagged(b'S', b""));
            out
        };
        let bind = |name: &str, value: &str| {
            let len = value.len() as u32;
            let mut body = format!("\0{name}\0\0\x01\0\x01\0\x01").into_bytes();
            body.extend(len.to_be_bytes());
            body.extend(value.as_bytes());
            body.extend([0, 1, 0, 1]);
            tagged(b'B', &body)
        };
        let close = |name: &str| tagged(b'C', format!("S{name}\0").as_bytes());
        let big = "v".repeat(40_000);
        for n in [1, 2, 3, 7, 4096, usize::MAX] {
            let w = Wire::default();
            let mut writer = Writer::default();
            let mut to = Slow {
                got: Vec::new(),
                n,
                full: false,
            };
            let mut want = Vec::new();
            let mut step = async |sent: Vec<u8>, out: Vec<u8>| {
                write(&w, &mut writer, &mut to, &sent).await.unwrap();
                want.extend(out);
                assert!(to.got == want, "{n}: {:?}", String::from_utf8_lossy(&sent));
            };
            step(start()[8..].to_vec(), start()[8..].to_vec()).await;
            step(prepare("s1", "SELECT 1"), prepare("s1", "SELECT 1")).await;
            w.unname("SELECT $1");
            w.record();
            // In one write: another statement's bind, big enough to be cut,
            // then this one's prepare, then another's.
            step(
                [
                    bind("s1", &big),
                    prepare("s22", "SELECT $1"),
                    prepare("s3", "SELECT $1 "),
                ]
                .concat(),
                [
                    bind("s1", &big),
                    prepare("", "SELECT $1"),
                    prepare("s3", "SELECT $1 "),
                ]
                .concat(),
            )
            .await;
            let names: Vec<_> = w.recorded().into_iter().map(|p| p.name).collect();
            assert_eq!(names, ["s22", "s3"]);
            step(bind("s22", &big), bind("", &big)).await;
            // Only the first with that text, until the next call.
            step(prepare("s4", "SELECT $1"), prepare("s4", "SELECT $1")).await;
            // Its close touches no statement.
            let closed = [close("s1"), close("s22"), tagged(b'S', b"")].concat();
            let out = [close("s1"), tagged(b'C', b"P\0"), tagged(b'S', b"")].concat();
            step(closed, out).await;
            assert!(w.state().unnamed.idle());
            step(bind("s22", "x"), bind("s22", "x")).await;
            // Part of one is never sent under its name.
            w.unname("SELECT 5");
            let cut = &prepare("s5", "SELECT 5")[..12];
            assert!(write(&w, &mut writer, &mut to, cut).await.is_err());
        }
    }

    // covers: R-0716
    #[test]
    fn a_run_with_no_lookup_passes() {
        for n in [1, 3, 4096] {
            let w = Wire::default();
            send(&w, &start()[8..], n).unwrap();
            for _ in 0..2 {
                w.arm();
                send(&w, &run(), n).unwrap();
                receive(&w, &description(), n);
                assert_eq!(w.disarm(), None);
            }
            assert!(!w.caught());
        }
    }

    // covers: R-0716
    #[cfg(feature = "tls")]
    #[test]
    fn inside_tls_the_sockets_bytes_are_passed_over() {
        let w = Wire::default();
        send(&w, &start()[..8], 8).unwrap();
        receive(&w, b"S", 1);
        w.encrypted();
        w.arm();
        // Whatever the socket carries now isn't a message.
        send(&w, &tagged(b'P', b"s1\0"), 4096).unwrap();
        w.sent(Layer::Tls, &start()[8..]);
        let out = &mut Vec::new();
        w.sending(Layer::Tls, &run(), out).unwrap();
        w.sent(Layer::Tls, &run());
        w.got(Layer::Tls, &description(), out);
        assert!(w.sending(Layer::Tls, &lookup_bind(16_412), out).is_err());
        assert_eq!(w.disarm().unwrap()[0].column, "tag");
    }

    /// The login, whose answer is the first `ReadyForQuery`.
    fn login(w: &Wire) {
        send(w, &start()[8..], 4096).unwrap();
        receive(w, &tagged(b'Z', b"I"), 4096);
    }

    /// The driver's `query_typed` of `text`, with one value.
    fn typed(text: &str, value: &[u8]) -> Vec<u8> {
        let mut bind = b"\0\0\0\x01\0\x01\0\x01".to_vec();
        bind.extend((value.len() as u32).to_be_bytes());
        bind.extend(value);
        bind.extend([0, 1, 0, 1]);
        [
            tagged(b'P', format!("\0{text}\0\0\x01\0\0\0\x19").as_bytes()),
            tagged(b'B', &bind),
            tagged(b'D', b"S\0"),
            tagged(b'E', b"\0\0\0\0\0"),
            tagged(b'S', b""),
        ]
        .concat()
    }

    /// What goes out for it as a run of the statement `name`.
    fn of(name: &str, value: &[u8]) -> Vec<u8> {
        let mut bind = format!("\0{name}\0\0\x01\0\x01\0\x01").into_bytes();
        bind.extend((value.len() as u32).to_be_bytes());
        bind.extend(value);
        bind.extend([0, 1, 0, 1]);
        [
            tagged(b'B', &bind),
            tagged(b'D', b"P\0"),
            tagged(b'E', b"\0\0\0\0\0"),
            tagged(b'S', b""),
        ]
        .concat()
    }

    fn rows(n: usize) -> Vec<u8> {
        (0..n)
            .flat_map(|i| tagged(b'D', &vec![b'D'; 11 * i]))
            .collect()
    }

    fn done() -> Vec<u8> {
        [tagged(b'C', b"SELECT 3\0"), tagged(b'Z', b"I")].concat()
    }

    /// Writes `bytes`: what goes out.
    fn rewritten(w: &Wire, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let write = w.sending(Layer::Socket, bytes, &mut out).unwrap();
        assert_ne!(write, Write::AsItIs);
        out
    }

    // A cached run goes out as a run of its prepared statement that asks for
    // its own columns, whatever is before and after it, and the name it's
    // given is the one the driver gave the statement with its text.
    // covers: R-1317, T-0353
    #[tokio::test]
    async fn a_cached_run_describes_its_own_result() {
        let big = vec![b'v'; 40_000];
        for n in [1, 2, 3, 7, 4096, usize::MAX] {
            let w = Wire::default();
            let mut writer = Writer::default();
            let mut to = Slow {
                got: Vec::new(),
                n,
                full: false,
            };
            let prepare = |name: &str, text: &str| {
                [
                    tagged(b'P', format!("{name}\0{text}\0\0\0").as_bytes()),
                    tagged(b'D', format!("S{name}\0").as_bytes()),
                    tagged(b'S', b""),
                ]
                .concat()
            };
            let close = tagged(b'C', b"Ss1\0");
            write(&w, &mut writer, &mut to, &start()[8..])
                .await
                .unwrap();
            let (first, second) = (w.naming("SELECT 1"), w.naming("SELECT 1"));
            let sent = [
                prepare("s7", "SELECT t.typname"),
                prepare("s8", "SELECT 1"),
                prepare("s9", "SELECT 1"),
            ]
            .concat();
            write(&w, &mut writer, &mut to, &sent).await.unwrap();
            assert!(to.got.ends_with(&sent));
            assert_eq!(w.named(second).as_deref(), Some("s9"));
            let name = w.named(first).unwrap();
            assert_eq!(&*name, "s8");
            assert!(w.named(first).is_none() && !w.state().rewrites());

            to.got.clear();
            w.follow(Some(name));
            w.follow(Some("s9".into()));
            let all = [
                close.clone(),
                tagged(b'S', b""),
                typed("", &big),
                typed("", b"x"),
                typed("", b"y"),
            ]
            .concat();
            write(&w, &mut writer, &mut to, &all).await.unwrap();
            let want = [
                close,
                tagged(b'S', b""),
                of("s8", &big),
                of("s9", b"x"),
                typed("", b"y"),
            ]
            .concat();
            assert!(to.got == want, "{n}");
            assert!(writer.out.capacity() <= SMALL);

            // What the driver doesn't send today is never sent as a run of
            // a statement.
            for odd in [tagged(b'B', b"\0s1\0\0\0\0\0\0\0"), tagged(b'D', b"P\0")] {
                let w = Wire::default();
                login(&w);
                w.follow(Some("s8".into()));
                let sent = [typed("", b"")[..13].to_vec(), odd].concat();
                assert!(w.sending(Layer::Socket, &sent, &mut Vec::new()).is_err());
            }
        }
    }

    // However the server's bytes are cut: a result of types the connection
    // has met reaches the driver as it is, and one of another is kept, with
    // the driver told it has no columns, until it's the answer of a run that
    // isn't sent.
    // covers: R-1317, T-0353
    #[test]
    fn a_result_of_a_type_never_met_is_kept_until_its_looked_up() {
        // Another statement's close is answered before it.
        let before = [tagged(b'3', b""), tagged(b'Z', b"I")].concat();
        let notice = tagged(b'N', b"SNOTICE\0\0");
        let answer = |n| {
            [
                tagged(b'2', b""),
                description(),
                rows(n),
                notice.clone(),
                done(),
            ]
            .concat()
        };
        let close = [tagged(b'C', b"Ss1\0"), tagged(b'S', b"")].concat();
        for n in (1..140).chain([4096]) {
            for statement in [Some("s8"), None] {
                let w = Wire::default();
                login(&w);
                let text = if statement.is_some() { "" } else { "SELECT 1" };
                let start = |w: &Wire| {
                    let id = w.follow(statement.map(Arc::from));
                    let out = rewritten(w, &[close.clone(), typed(text, b"x")].concat());
                    let run = statement.map_or_else(|| typed(text, b"x"), |s| of(s, b"x"));
                    assert_eq!(out, [close.clone(), run].concat());
                    id
                };
                let id = start(&w);
                let got = receive(&w, &[before.clone(), answer(3)].concat(), n);
                let want = [
                    before.clone(),
                    tagged(b'2', b""),
                    NO_DATA.to_vec(),
                    notice.clone(),
                    done(),
                ]
                .concat();
                assert_eq!(got, want, "{n}");
                let kept = w.finish(id).unwrap();
                assert!(!kept.over);
                assert_eq!(kept.types, [16_412]);
                // Two more statements are closed: the first's answer comes
                // before the kept one's, and the second's after it.
                w.replay(kept);
                let sent = [close.clone(), typed("", b"x"), close.clone()].concat();
                assert_eq!(
                    rewritten(&w, &sent),
                    [close.clone(), close.clone()].concat()
                );
                assert!(w.answer(Layer::Socket).is_none());
                let got = receive(&w, &[before.clone(), before.clone()].concat(), n);
                let replayed = [BOUND.to_vec(), description(), rows(3), done()].concat();
                let want = [before.clone(), replayed, before.clone()].concat();
                assert_eq!(got, want, "{n}");

                // With nothing due before it, the answer waits for no byte.
                let id = start(&w);
                receive(&w, &[before.clone(), answer(1)].concat(), n);
                w.replay(w.finish(id).unwrap());
                assert!(rewritten(&w, &typed("", b"x")).is_empty());
                let want = [BOUND.to_vec(), description(), rows(1), done()].concat();
                assert_eq!(w.answer(Layer::Socket), Some(want));
                assert!(w.state().runs.is_empty());

                // Once it has been looked up, nothing is kept.
                w.state().met.push(16_412);
                let id = start(&w);
                let all = [before.clone(), answer(3)].concat();
                assert_eq!(receive(&w, &all, n), all, "{n}");
                assert!(w.finish(id).is_none() && w.state().held.is_empty());
            }
        }
    }

    // covers: R-1317, T-0353
    #[test]
    fn a_kept_result_that_fails_or_is_too_big_keeps_no_rows() {
        for n in [1, 7, 4096, usize::MAX] {
            let w = Wire::default();
            login(&w);
            let id = w.follow(Some("s8".into()));
            rewritten(&w, &typed("", b"x"));
            let failed = [tagged(b'E', b"SERROR\0\0"), tagged(b'Z', b"I")].concat();
            let all = [tagged(b'2', b""), description(), rows(3), failed.clone()].concat();
            let want = [tagged(b'2', b""), NO_DATA.to_vec(), failed].concat();
            assert_eq!(receive(&w, &all, n), want);
            assert!(w.state().runs.is_empty());
            assert!(w.finish(id).is_none());
        }
        // Just under the limit, and just over it.
        let fixed = BOUND.len() + description().len() + 5 + done().len();
        for (row, over) in [(KEPT_MAX - fixed, false), (KEPT_MAX - fixed + 1, true)] {
            let w = Wire::default();
            login(&w);
            let id = w.follow(Some("s8".into()));
            rewritten(&w, &typed("", b"x"));
            let all = [description(), tagged(b'D', &vec![0; row]), done()].concat();
            let want = [NO_DATA.to_vec(), done()].concat();
            assert_eq!(receive(&w, &all, 65_536), want);
            let kept = w.finish(id).unwrap();
            assert_eq!(kept.over, over);
            assert_eq!(kept.raw.len(), if over { 0 } else { KEPT_MAX });
        }
    }

    // Runs sent one after the other before either answer comes, as queries
    // joined in a transaction are: each is matched with its own.
    // covers: R-1317, T-0353
    #[test]
    fn runs_that_overlap_are_told_apart() {
        for n in [1, 7, 4096] {
            let w = Wire::default();
            login(&w);
            let ids = ["s1", "s2", "s3"].map(|s| w.follow(Some(s.into())));
            let all = [typed("", b"1"), typed("", b"2"), typed("", b"3")].concat();
            let want = [of("s1", b"1"), of("s2", b"2"), of("s3", b"3")].concat();
            assert_eq!(rewritten(&w, &all), want);
            let plain = tagged(b'T', b"\0\0");
            let answer = |t: &[u8], n| [tagged(b'2', b""), t.to_vec(), rows(n), done()].concat();
            let all = [
                answer(&description(), 2),
                answer(&plain, 2),
                answer(&description(), 1),
            ]
            .concat();
            let none = [tagged(b'2', b""), NO_DATA.to_vec(), done()].concat();
            let want = [none.clone(), answer(&plain, 2), none].concat();
            assert_eq!(receive(&w, &all, n), want);
            let kept = ids.map(|id| w.finish(id).map(|k| k.raw));
            let whole = |n| [BOUND.to_vec(), description(), rows(n), done()].concat();
            assert_eq!(kept, [Some(whole(2)), None, Some(whole(1))]);
        }
    }

    // Postgres ignores the `Sync` the driver sends with a `COPY FROM STDIN`,
    // so the runs after it are still matched with their own answers.
    // covers: R-1317, T-0353
    #[test]
    fn a_copy_leaves_the_count_right() {
        let w = Wire::default();
        login(&w);
        let copy = [
            tagged(b'B', b"\0s1\0\0\0\0\0\0\0"),
            tagged(b'E', b"\0\0\0\0\0"),
            tagged(b'S', b""),
        ]
        .concat();
        send(&w, &copy, 4096).unwrap();
        receive(
            &w,
            &[tagged(b'2', b""), tagged(b'G', b"\0\0\0")].concat(),
            3,
        );
        let data = [tagged(b'd', b"1\n"), tagged(b'c', b""), tagged(b'S', b"")].concat();
        send(&w, &data, 4096).unwrap();
        receive(&w, &done(), 4096);
        let id = w.follow(Some("s8".into()));
        rewritten(&w, &typed("", b"x"));
        receive(&w, &[description(), done()].concat(), 4096);
        assert!(w.finish(id).is_some());
    }

    /// A stream that gives what's left of its bytes `n` at a time, none
    /// every other time, and then ends.
    struct Trickle {
        left: Vec<u8>,
        n: usize,
        empty: bool,
    }

    impl AsyncRead for Trickle {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            self.empty = !self.empty;
            if self.empty {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            let n = self.n.min(buf.remaining()).min(self.left.len());
            buf.put_slice(&self.left.drain(..n).collect::<Vec<_>>());
            Poll::Ready(Ok(()))
        }
    }

    // While a result is kept the driver is given nothing, which isn't taken
    // for the stream's end, and then the answer, however few bytes it takes.
    // covers: R-1317, T-0353
    #[tokio::test]
    async fn a_reader_gives_the_answer_and_never_an_early_end() {
        async fn read(r: &mut Reader, w: &Wire, from: &mut Trickle, room: usize) -> Vec<u8> {
            let mut all = Vec::new();
            loop {
                let mut space = vec![0; room];
                let mut buf = ReadBuf::new(&mut space);
                std::future::poll_fn(|cx| {
                    r.poll_read(Some(w), Layer::Socket, Pin::new(&mut *from), cx, &mut buf)
                })
                .await
                .unwrap();
                if buf.filled().is_empty() {
                    return all;
                }
                all.extend(buf.filled());
            }
        }
        for n in [1, 5, 64, 4096] {
            for room in [1, 13, 8192] {
                let w = Wire::default();
                let mut reader = Reader::default();
                login(&w);
                let id = w.follow(Some("s8".into()));
                rewritten(&w, &typed("", b"x"));
                let mut from = Trickle {
                    left: [tagged(b'2', b""), description(), rows(9), done()].concat(),
                    n,
                    empty: false,
                };
                let want = [tagged(b'2', b""), NO_DATA.to_vec(), done()].concat();
                assert_eq!(read(&mut reader, &w, &mut from, room).await, want);
                w.replay(w.finish(id).unwrap());
                rewritten(&w, &typed("", b"x"));
                let want = [BOUND.to_vec(), description(), rows(9), done()].concat();
                assert_eq!(read(&mut reader, &w, &mut from, room).await, want);
            }
        }
    }
}
