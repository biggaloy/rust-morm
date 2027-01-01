//! Prototype (S15-36): each cached run behind a pooler describes its own
//! result. See plans/reviews/cached-types-design.md.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use bytes::{Buf, BufMut, BytesMut};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::Statement;

/// The most a run whose types changed keeps in memory.
pub(crate) const CAP: usize = 16 << 20;

/// Follows one direction's messages by their headers.
#[derive(Default)]
struct Track {
    started: bool,
    head: [u8; 8],
    have: usize,
    left: usize,
    tag: u8,
}

enum Step {
    /// A header was completed by these bytes: the message's tag.
    Head(u8),
    /// Body bytes, and whether they end the message.
    Body(bool),
    /// Part of a header.
    More,
}

const SSL_REQUEST: u32 = 80_877_103;

impl Track {
    /// Takes the next piece of `buf`: how much, and what it is. A message
    /// with no body ends at its header: `left` is then 0.
    fn step(&mut self, buf: &[u8]) -> (usize, Step) {
        if self.left > 0 {
            let n = self.left.min(buf.len());
            self.left -= n;
            return (n, Step::Body(self.left == 0));
        }
        let need = if self.started { 5 } else { 8 };
        let n = (need - self.have).min(buf.len());
        self.head[self.have..self.have + n].copy_from_slice(&buf[..n]);
        self.have += n;
        if self.have < need {
            return (n, Step::More);
        }
        self.have = 0;
        let word = |at: usize| u32::from_be_bytes(self.head[at..at + 4].try_into().expect("four"));
        if self.started {
            self.tag = self.head[0];
            self.left = (word(1) as usize).saturating_sub(4);
        } else {
            self.tag = 0;
            self.left = (word(0) as usize).saturating_sub(8);
            self.started = word(4) != SSL_REQUEST;
        }
        (n, Step::Head(self.tag))
    }
}

/// A result whose columns weren't the ones its statement was prepared with.
pub(crate) struct Changed {
    /// The run's `RowDescription`, `DataRow`s, `CommandComplete` and
    /// `ReadyForQuery`, as the server sent them.
    raw: BytesMut,
    /// Each column's type.
    pub(crate) oids: Vec<u32>,
    /// The rows didn't fit [`CAP`], and were dropped.
    pub(crate) over: bool,
}

#[derive(Default)]
enum Run {
    #[default]
    Off,
    /// The next `Bind` is the run's.
    Armed(Statement),
    /// Its `Bind` is being sent; a portal `Describe` follows it.
    Binding(Statement, u32),
    /// Sent: its answers come after this many `ReadyForQuery`s.
    Sent(Statement, u32),
    Capture(Changed),
    Done(Changed),
    /// The driver's next `query_typed` is answered from this.
    Replay(Changed),
    Swallow(Changed),
    Answer(Changed, u32),
}

impl Run { fn name(&self) -> &str { match self { Run::Off=>"off",Run::Armed(_)=>"armed",Run::Binding(..)=>"binding",Run::Sent(..)=>"sent",Run::Capture(_)=>"capture",Run::Done(_)=>"done",Run::Replay(_)=>"replay",Run::Swallow(_)=>"swallow",Run::Answer(..)=>"answer" } } }

#[derive(Default)]
struct State {
    out: Track,
    inn: Track,
    /// The server answers an `SSLRequest` with a byte.
    /// Answers still due: `ReadyForQuery`s.
    due: u32,
    run: Run,
    /// The message being read, from its header on, while its tag or body
    /// decides what becomes of it.
    hold: BytesMut,
}

pub(crate) struct Hook(Mutex<State>);

impl Default for Hook {
    fn default() -> Self {
        let mut state = State::default();
        // The server's messages have a tag from the first on.
        state.inn.started = true;
        Hook(Mutex::new(state))
    }
}

/// Counters for the prototype's tests.
pub(crate) static DESCRIBED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static REPLAYED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Hook {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The next run is `statement`'s, and describes its result.
    pub(crate) fn arm(&self, statement: &Statement) {
        self.state().run = Run::Armed(statement.clone());
    }

    /// Ends [`arm`](Self::arm), once the run's rows have been read.
    pub(crate) fn take(&self) -> Option<Changed> {
        match std::mem::take(&mut self.state().run) {
            Run::Done(c) => Some(c),
            _ => None,
        }
    }

    /// Answers the driver's next `query_typed`, which isn't sent, with `c`.
    pub(crate) fn replay(&self, c: Changed) {
        REPLAYED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.state().run = Run::Replay(c);
    }
}

/// Each column's name and type in a `RowDescription`'s body.
fn fields(body: &[u8]) -> impl Iterator<Item = (&[u8], u32)> {
    let mut rest = body.get(2..).unwrap_or(&[]);
    std::iter::from_fn(move || {
        let end = rest.iter().position(|&b| b == 0)?;
        let oid = u32::from_be_bytes(rest.get(end + 7..end + 11)?.try_into().ok()?);
        let name = &rest[..end];
        rest = rest.get(end + 19..)?;
        Some((name, oid))
    })
}

/// Whether the result is the one the statement was prepared with: each
/// column's name and type, in order.
fn same(body: &[u8], s: &Statement) -> bool {
    let n = body.get(..2).map_or(0, |b| usize::from(u16::from_be_bytes([b[0], b[1]])));
    n == s.columns().len()
        && fields(body)
            .zip(s.columns())
            .all(|((name, oid), c)| oid == c.type_().oid() && name == c.name().as_bytes())
}

/// The portal `Describe` put before each run's `Execute`.
const DESCRIBE: [u8; 7] = [b'D', 0, 0, 0, 6, b'P', 0];

/// What the driver reads and writes through: inside TLS when there is any.
pub(crate) struct Tapped<S> {
    pub(crate) inner: S,
    hook: Option<Arc<Hook>>,
    wbuf: BytesMut,
    rbuf: BytesMut,
}

impl<S> Tapped<S> {
    pub(crate) fn new(inner: S, hook: Option<Arc<Hook>>) -> Self {
        Tapped {
            inner,
            hook,
            wbuf: BytesMut::new(),
            rbuf: BytesMut::new(),
        }
    }
}

impl State {
    /// Follows `buf` as it is sent unchanged.
    fn pass(&mut self, mut buf: &[u8]) {
        while !buf.is_empty() {
            let (n, step) = self.out.step(buf);
            buf = &buf[n..];
            self.sent(&step);
        }
    }

    fn sent(&mut self, step: &Step) {
        if let Step::Head(b'S' | b'Q' | 0) = step
            && self.out.started
        {
            self.due += 1;
        }
    }

    /// Puts the describe in, or takes a replayed request out.
    fn rewrite(&mut self, mut buf: &[u8], to: &mut BytesMut) {
        while !buf.is_empty() {
            let (n, step) = self.out.step(buf);
            let (now, rest) = buf.split_at(n);
            buf = rest;
            if let Step::Head(tag) = step {
                if std::env::var_os("HOOKLOG").is_some() { eprintln!("  send {} due {} run {}", tag as char, self.due, self.run.name()); }
                self.run = match std::mem::take(&mut self.run) {
                    Run::Armed(s) if tag == b'B' => Run::Binding(s, self.due),
                    Run::Replay(c) if tag == b'P' => Run::Swallow(c),
                    Run::Swallow(c) if tag == b'S' => {
                        self.run = Run::Answer(c, self.due);
                        continue;
                    }
                    other => other,
                };
            }
            if matches!(self.run, Run::Swallow(_)) {
                continue;
            }
            self.sent(&step);
            to.extend_from_slice(now);
            if self.out.left == 0 && !matches!(step, Step::More) {
                self.run = match std::mem::take(&mut self.run) {
                    Run::Binding(s, skip) => {
                        to.extend_from_slice(&DESCRIBE);
                        DESCRIBED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        Run::Sent(s, skip)
                    }
                    other => other,
                };
            }
        }
    }

    /// Follows `buf` as it is handed over unchanged.
    fn got(&mut self, mut buf: &[u8]) {
        while !buf.is_empty() {
            let (n, step) = self.inn.step(buf);
            buf = &buf[n..];
            if let Step::Head(b'Z') = step {
                self.due = self.due.saturating_sub(1);
            }
        }
    }

    /// Takes the run's description out, and a changed result's rows.
    fn sift(&mut self, mut buf: &[u8], to: &mut BytesMut) {
        while !buf.is_empty() {
            if matches!(self.run, Run::Off | Run::Done(_)) {
                self.got(buf);
                to.extend_from_slice(buf);
                return;
            }
            let (n, step) = self.inn.step(buf);
            let (now, rest) = buf.split_at(n);
            buf = rest;
            self.hold.extend_from_slice(now);
            if matches!(step, Step::More) || self.inn.left > 0 {
                continue;
            }
            // A whole message.
            let tag = self.inn.tag;
            if std::env::var_os("HOOKLOG").is_some() { eprintln!("  got {} due {} run {}", tag as char, self.due, self.run.name()); }
            let mut pass = true;
            if tag == b'Z' {
                self.due = self.due.saturating_sub(1);
            }
            self.run = match std::mem::take(&mut self.run) {
                Run::Sent(s, skip) if skip > 0 => {
                    Run::Sent(s, skip - u32::from(tag == b'Z'))
                }
                Run::Sent(s, _) => match tag {
                    b'T' => {
                        pass = false;
                        let body = &self.hold[5..];
                        if same(body, &s) {
                            Run::Off
                        } else {
                            Run::Capture(Changed {
                                oids: fields(body).map(|(_, t)| t).collect(),
                                raw: self.hold.clone(),
                                over: false,
                            })
                        }
                    }
                    b'E' | b'Z' => Run::Off,
                    _ => Run::Sent(s, 0),
                },
                Run::Capture(mut c) => match tag {
                    b'D' => {
                        pass = false;
                        if c.over || c.raw.len() + self.hold.len() > CAP {
                            c.over = true;
                            c.raw = BytesMut::new();
                        } else {
                            c.raw.extend_from_slice(&self.hold);
                        }
                        Run::Capture(c)
                    }
                    b'C' => {
                        c.raw.extend_from_slice(&self.hold);
                        Run::Capture(c)
                    }
                    b'Z' => {
                        c.raw.extend_from_slice(&self.hold);
                        Run::Done(c)
                    }
                    b'E' => Run::Off,
                    _ => Run::Capture(c),
                },
                other => other,
            };
            if pass {
                to.extend_from_slice(&self.hold);
            }
            self.hold.clear();
        }
    }

    /// A replayed run's answer, once nothing before it is due.
    fn answer(&mut self, to: &mut BytesMut) -> bool {
        match std::mem::take(&mut self.run) {
            Run::Answer(c, _) if self.due == 0 => {
                // `ParseComplete` and `BindComplete`, then what was kept.
                to.extend_from_slice(&[b'1', 0, 0, 0, 4, b'2', 0, 0, 0, 4]);
                to.unsplit(c.raw);
                true
            }
            other => {
                self.run = other;
                false
            }
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Tapped<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let Some(hook) = &this.hook else {
            return Pin::new(&mut this.inner).poll_read(cx, buf);
        };
        loop {
            if this.rbuf.is_empty() {
                hook.state().answer(&mut this.rbuf);
            }
            if !this.rbuf.is_empty() {
                let n = this.rbuf.len().min(buf.remaining());
                buf.put_slice(&this.rbuf[..n]);
                this.rbuf.advance(n);
                return Poll::Ready(Ok(()));
            }
            let before = buf.filled().len();
            match Pin::new(&mut this.inner).poll_read(cx, buf) {
                Poll::Ready(Ok(())) => {}
                other => return other,
            }
            let new = &buf.filled()[before..];
            if new.is_empty() {
                return Poll::Ready(Ok(()));
            }
            let mut state = hook.state();
            if matches!(state.run, Run::Off) {
                state.got(new);
                return Poll::Ready(Ok(()));
            }
            state.sift(new, &mut this.rbuf);
            drop(state);
            buf.set_filled(before);
            // Nothing for the driver yet: read on.
        }
    }
}

impl<S: AsyncWrite + Unpin> Tapped<S> {
    fn flush_own(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while !self.wbuf.is_empty() {
            let n = std::task::ready!(Pin::new(&mut self.inner).poll_write(cx, &self.wbuf))?;
            if n == 0 {
                return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
            }
            self.wbuf.advance(n);
        }
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Tapped<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        std::task::ready!(this.flush_own(cx))?;
        let Some(hook) = &this.hook else {
            return Pin::new(&mut this.inner).poll_write(cx, buf);
        };
        let mut state = hook.state();
        if matches!(
            state.run,
            Run::Armed(_) | Run::Binding(..) | Run::Replay(_) | Run::Swallow(_)
        ) {
            state.rewrite(buf, &mut this.wbuf);
            if matches!(state.run, Run::Answer(..)) {
                // The reader, in this same task, has an answer to give.
                cx.waker().wake_by_ref();
            }
            drop(state);
            if let Poll::Ready(Err(e)) = this.flush_own(cx) {
                return Poll::Ready(Err(e));
            }
            return Poll::Ready(Ok(buf.len()));
        }
        drop(state);
        let n = std::task::ready!(Pin::new(&mut this.inner).poll_write(cx, buf))?;
        hook.state().pass(&buf[..n]);
        Poll::Ready(Ok(n))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        std::task::ready!(this.flush_own(cx))?;
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        std::task::ready!(this.flush_own(cx))?;
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

#[allow(unused)]
fn _unused(b: &mut BytesMut) {
    b.put_u8(0);
}
