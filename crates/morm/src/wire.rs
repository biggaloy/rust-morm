//! Watches what the driver sends on a connection behind a pooler with the
//! caches off, to spot its own type lookups (S15-19, R-0716).
//!
//! Two runs need it there. Raw SQL is prepared, and the driver's lookup
//! statements, prepared on the same server session, are then known by name
//! ([`Wire::record`]), at no round trip. And a read through morm's select lists runs unnamed and isn't
//! described first, which would cost round trips on every read. When one of
//! its columns comes back as a type the driver doesn't know, `query_typed`
//! looks the type up through statements of its own while the run's rows fill
//! its response channel, and past about 200 rows it never returns. So while
//! such a run is armed, morm follows the protocol's messages on their way to
//! the server: the run itself is one `Parse` and one `Bind` with no statement
//! name, and everything else the driver sends by itself, closing a dropped
//! statement, is neither. A `Parse` or a `Bind` that names a statement is
//! then the driver's lookup. It's never sent: the write fails, which ends
//! the connection, and the run returns an error naming the column.
//!
//! The messages are followed from the connection's first byte, where the
//! driver hands them over: inside the TLS stream when there is one, else at
//! the socket.

use std::io;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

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

#[derive(Default)]
struct State {
    /// A run whose lookups must be caught is on.
    armed: bool,
    sent: Sent,
    got: Got,
    /// The armed run's row description.
    fields: Option<Vec<u8>>,
    /// The lookup caught: the type it asked for, when the message says.
    caught: Option<Option<u32>>,
    /// The statements prepared by name since [`Wire::record`].
    prepared: Option<Vec<Prepared>>,
    /// A `Parse` being kept for it, as far as it has been sent.
    parse: Option<Vec<u8>>,
}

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
    /// Follows `buf`; `on` gets each message's tag, the two bytes its body
    /// starts with, and its offset in `buf` just past them, and `rest` what
    /// follows, with whether that ends the message. `ssl` is set by an
    /// `SSLRequest`.
    fn follow(
        &mut self,
        mut buf: &[u8],
        ssl: &mut bool,
        mut on: impl FnMut(u8, [u8; 2], usize),
        mut rest: impl FnMut(&[u8], bool),
    ) {
        let whole = buf.len();
        while !buf.is_empty() {
            if self.skip > 0 {
                let n = self.skip.min(buf.len());
                self.skip -= n;
                rest(&buf[..n], self.skip == 0);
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
    /// A row description being kept.
    keep: Option<Vec<u8>>,
}

impl Got {
    /// Follows `buf`, and returns the first row description that ends in it
    /// when `armed`.
    fn follow(&mut self, mut buf: &[u8], armed: bool) -> Option<Vec<u8>> {
        let mut found = None;
        if self.answer && !buf.is_empty() {
            self.answer = false;
            buf = &buf[1..];
        }
        while !buf.is_empty() {
            if self.skip > 0 {
                let n = self.skip.min(buf.len());
                self.skip -= n;
                if let Some(keep) = &mut self.keep {
                    keep.extend_from_slice(&buf[..n]);
                    if self.skip == 0 {
                        let kept = self.keep.take();
                        found = found.or(kept);
                    }
                }
                buf = &buf[n..];
                continue;
            }
            self.head[self.have] = buf[0];
            self.have += 1;
            buf = &buf[1..];
            if self.have == 5 {
                self.have = 0;
                let len = u32::from_be_bytes(self.head[1..5].try_into().expect("four bytes"));
                self.skip = (len as usize).saturating_sub(4);
                self.keep = (armed && self.head[0] == b'T').then(Vec::new);
            }
        }
        found
    }
}

/// The columns of a `RowDescription`'s body, by name and type.
fn columns(body: &[u8]) -> Option<Vec<Unknown>> {
    let mut rest = body.get(2..)?;
    let count = u16::from_be_bytes(body.get(..2)?.try_into().ok()?);
    let mut out = Vec::new();
    for _ in 0..count {
        let end = rest.iter().position(|&b| b == 0)?;
        let column = String::from_utf8_lossy(&rest[..end]).into_owned();
        // The table's oid, the column's number, then the type's oid, its
        // size, its modifier and the format.
        let after = rest.get(end + 1..end + 19)?;
        let oid = u32::from_be_bytes(after[6..10].try_into().ok()?);
        out.push(Unknown { column, oid });
        rest = &rest[end + 19..];
    }
    Some(out)
}

impl Wire {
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

    /// Keeps each statement the driver prepares under a name from here on,
    /// until [`recorded`](Self::recorded).
    pub(crate) fn record(&self) {
        self.state().prepared = Some(Vec::new());
    }

    /// What [`record`](Self::record) kept, in the order it was sent, whether
    /// or not the server took it.
    pub(crate) fn recorded(&self) -> Vec<Prepared> {
        self.state().prepared.take().unwrap_or_default()
    }

    /// Catches the driver's type lookup from here on, until
    /// [`disarm`](Self::disarm).
    pub(crate) fn arm(&self) {
        let mut state = self.state();
        state.armed = true;
        state.fields = None;
    }

    /// Ends [`arm`](Self::arm): the columns the driver would have looked up,
    /// empty when they can't be told, if a lookup was caught, which closed
    /// the connection.
    pub(crate) fn disarm(&self) -> Option<Vec<Unknown>> {
        let mut state = self.state();
        state.armed = false;
        let fields = state.fields.take();
        let asked = state.caught?;
        let mut columns = fields.as_deref().and_then(columns).unwrap_or_default();
        columns.retain(|c| match asked {
            Some(oid) => c.oid == oid,
            None => tokio_postgres::types::Type::from_oid(c.oid).is_none(),
        });
        Some(columns)
    }

    /// Whether a lookup was caught, so this side ended the connection.
    pub(crate) fn caught(&self) -> bool {
        self.state().caught.is_some()
    }

    /// Before `buf` is written: refuses it when it holds a type lookup.
    pub(crate) fn sending(&self, layer: Layer, buf: &[u8]) -> io::Result<()> {
        if !self.watches(layer) {
            return Ok(());
        }
        let mut state = self.state();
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
            sent.follow(buf, &mut false, look, |_, _| {});
            state.caught = caught;
        }
        if state.caught.is_some() {
            return Err(io::Error::other(
                "morm closed the connection: the driver was about to look a result type up \
                 in the middle of the result",
            ));
        }
        Ok(())
    }

    /// `buf` was written.
    pub(crate) fn sent(&self, layer: Layer, buf: &[u8]) {
        if self.watches(layer) {
            let state = &mut *self.state();
            let mut ssl = false;
            let recording = state.prepared.is_some();
            let parse = std::cell::RefCell::new(state.parse.take());
            let on = |tag, body: [u8; 2], _| {
                if recording && tag == b'P' && body[0] != 0 {
                    *parse.borrow_mut() = Some(body.to_vec());
                }
            };
            let rest = |bytes: &[u8], ends| {
                let mut parse = parse.borrow_mut();
                if let Some(kept) = parse.as_mut() {
                    kept.extend_from_slice(bytes);
                    if ends {
                        let statement = parse.take().as_deref().and_then(prepared);
                        if let (Some(all), Some(new)) = (&mut state.prepared, statement) {
                            all.push(new);
                        }
                    }
                }
            };
            state.sent.follow(buf, &mut ssl, on, rest);
            state.parse = parse.into_inner();
            state.got.answer |= ssl;
        }
    }

    /// `buf` was read.
    pub(crate) fn got(&self, layer: Layer, buf: &[u8]) {
        if self.watches(layer) {
            let state = &mut *self.state();
            let found = state.got.follow(buf, state.armed);
            if state.fields.is_none() {
                state.fields = found;
            }
        }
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

    /// Writes `bytes` in pieces of `n`.
    fn send(w: &Wire, bytes: &[u8], n: usize) -> io::Result<()> {
        let mut rest = bytes;
        while !rest.is_empty() {
            // The whole rest is offered, as the driver does, and `n` taken.
            w.sending(Layer::Socket, rest)?;
            let (now, later) = rest.split_at(n.min(rest.len()));
            w.sent(Layer::Socket, now);
            rest = later;
        }
        Ok(())
    }

    fn receive(w: &Wire, bytes: &[u8], n: usize) {
        for piece in bytes.chunks(n) {
            w.got(Layer::Socket, piece);
        }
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
            send(&w, &tagged(b'P', b"s4\0SELECT 4\0\0\0"), n).unwrap();
            assert_eq!(w.recorded(), []);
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
        w.sending(Layer::Tls, &run()).unwrap();
        w.sent(Layer::Tls, &run());
        w.got(Layer::Tls, &description());
        assert!(w.sending(Layer::Tls, &lookup_bind(16_412)).is_err());
        assert_eq!(w.disarm().unwrap()[0].column, "tag");
    }
}
