//! A proxy between morm and the test server that reads the protocol as it
//! passes: it counts the round trips a call takes, and can stop a statement
//! between its prepare and its run.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

use crate::endpoints;

/// What a proxy has seen, and where it stops.
#[derive(Default)]
struct Seen {
    /// The requests the server has answered, a statement's close aside,
    /// which nothing waits for.
    answered: AtomicUsize,
    /// The next statement is held back between its prepare and its run.
    hold: AtomicBool,
    /// The server's answer to the next prepare is held back.
    stall: AtomicBool,
    held: Notify,
    go: Notify,
    /// Each message goes on in pieces of this many bytes, when it isn't 0.
    cut: AtomicUsize,
    /// The tag of each message sent to the server, and the bytes each way.
    sent: Mutex<Vec<u8>>,
    bytes: [AtomicUsize; 2],
}

impl Seen {
    async fn pass(&self, to: &mut (impl AsyncWrite + Unpin), m: &[u8]) -> bool {
        let cut = self.cut.load(Ordering::SeqCst);
        if cut == 0 {
            return to.write_all(m).await.is_ok();
        }
        for piece in m.chunks(cut) {
            if to.write_all(piece).await.is_err() {
                return false;
            }
            tokio::task::yield_now().await;
        }
        true
    }
}

/// A proxy to a server, over TCP with no TLS, until it drops.
pub struct Proxy {
    /// Where morm connects, on 127.0.0.1.
    pub port: u16,
    seen: Arc<Seen>,
    task: tokio::task::JoinHandle<()>,
}

/// Reads one message: its tag, unless it's the startup packet, its length
/// and its body.
async fn message(from: &mut (impl AsyncRead + Unpin), tagged: bool) -> Option<Vec<u8>> {
    let head = if tagged { 5 } else { 4 };
    let mut out = vec![0; head];
    from.read_exact(&mut out).await.ok()?;
    let len = u32::from_be_bytes(out[head - 4..].try_into().unwrap()) as usize;
    out.resize(head + len - 4, 0);
    from.read_exact(&mut out[head..]).await.ok()?;
    Some(out)
}

async fn to_server(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    seen: Arc<Seen>,
) {
    let mut tagged = false;
    let mut prepared = false;
    while let Some(m) = message(&mut from, tagged).await {
        if tagged {
            seen.sent.lock().unwrap().push(m[0]);
        }
        seen.bytes[0].fetch_add(m.len(), Ordering::SeqCst);
        tagged = true;
        // Its prepare is one `Parse` with nothing bound; its run is the next
        // `Bind`, or the next `Parse` when the run parses the text again.
        if seen.hold.load(Ordering::SeqCst) && matches!(m[0], b'P' | b'B') {
            if prepared {
                prepared = false;
                seen.hold.store(false, Ordering::SeqCst);
                seen.held.notify_one();
                seen.go.notified().await;
            } else {
                prepared = true;
            }
        }
        if !seen.pass(&mut to, &m).await {
            break;
        }
    }
    let _ = to.shutdown().await;
}

async fn to_client(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    seen: Arc<Seen>,
) {
    let mut before = 0;
    while let Some(m) = message(&mut from, true).await {
        if m[0] == b'Z' && before != b'3' {
            seen.answered.fetch_add(1, Ordering::SeqCst);
        }
        // A `ParameterDescription`, which answers only a prepare.
        if m[0] == b't' && seen.stall.swap(false, Ordering::SeqCst) {
            seen.held.notify_one();
            seen.go.notified().await;
        }
        before = m[0];
        seen.bytes[1].fetch_add(m.len(), Ordering::SeqCst);
        if !seen.pass(&mut to, &m).await {
            break;
        }
    }
    let _ = to.shutdown().await;
}

impl Proxy {
    /// Starts one to the target server.
    pub async fn start() -> Proxy {
        let (host, port) = &endpoints().tcp;
        Proxy::to(host, *port).await
    }

    /// Starts one to the server, or the pooler, at `host` and `port`.
    pub async fn to(host: &str, port: u16) -> Proxy {
        let host = host.to_owned();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let here = listener.local_addr().unwrap().port();
        let seen = Arc::new(Seen::default());
        let task = tokio::spawn({
            let seen = Arc::clone(&seen);
            async move {
                while let Ok((client, _)) = listener.accept().await {
                    let server = TcpStream::connect((host.as_str(), port)).await.unwrap();
                    let _ = (client.set_nodelay(true), server.set_nodelay(true));
                    let (cr, cw) = client.into_split();
                    let (sr, sw) = server.into_split();
                    tokio::spawn(to_server(cr, sw, Arc::clone(&seen)));
                    tokio::spawn(to_client(sr, cw, Arc::clone(&seen)));
                }
            }
        });
        Proxy {
            port: here,
            seen,
            task,
        }
    }

    /// Hands each message on in pieces of `bytes` from now on, both ways, or
    /// whole with 0.
    pub fn cut(&self, bytes: usize) {
        self.seen.cut.store(bytes, Ordering::SeqCst);
    }

    /// The tags of the messages `call` has morm send, and the bytes sent and
    /// received, with its result.
    pub async fn messages<T>(&self, call: impl Future<Output = T>) -> (T, String, [usize; 2]) {
        let bytes = || [0, 1].map(|i| self.seen.bytes[i].load(Ordering::SeqCst));
        let before = bytes();
        self.seen.sent.lock().unwrap().clear();
        let out = call.await;
        let tags = String::from_utf8(self.seen.sent.lock().unwrap().clone()).unwrap();
        let now = bytes();
        (out, tags, [now[0] - before[0], now[1] - before[1]])
    }

    /// The round trips `call` takes, with its result.
    pub async fn trips<T>(&self, call: impl Future<Output = T>) -> (T, usize) {
        let before = self.seen.answered.load(Ordering::SeqCst);
        let out = call.await;
        (out, self.seen.answered.load(Ordering::SeqCst) - before)
    }

    /// Runs `call`, and `meanwhile` once `call`'s next statement has been
    /// prepared and is about to run. Its result types must be ones the
    /// driver knows.
    pub async fn between<T, U>(
        &self,
        call: impl Future<Output = T>,
        meanwhile: impl Future<Output = U>,
    ) -> (T, U) {
        self.at(&self.seen.hold, call, meanwhile).await
    }

    /// Runs `call`, and `meanwhile` once the server has prepared `call`'s
    /// next statement but morm doesn't know it yet, so what morm sends in
    /// the meantime comes before the run.
    pub async fn preparing<T, U>(
        &self,
        call: impl Future<Output = T>,
        meanwhile: impl Future<Output = U>,
    ) -> (T, U) {
        self.at(&self.seen.stall, call, meanwhile).await
    }

    async fn at<T, U>(
        &self,
        stop: &AtomicBool,
        call: impl Future<Output = T>,
        meanwhile: impl Future<Output = U>,
    ) -> (T, U) {
        stop.store(true, Ordering::SeqCst);
        tokio::join!(call, async {
            self.seen.held.notified().await;
            let out = meanwhile.await;
            self.seen.go.notify_one();
            out
        })
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.task.abort();
    }
}
