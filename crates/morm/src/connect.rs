//! Opening a connection from a resolved [`Connection`]: over a Unix socket,
//! TCP or TLS, one host at a time, each with its own driver config, so each
//! host gets its own `sslmode` (R-1277).

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use morm_core::config::{Connection, Host, HostKind, Pooler, SslMode, TargetSessionAttrs};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_postgres::{AsyncMessage, CancelToken, Client, NoTls};

use crate::places::{Place, SocketPlace};
use crate::wire::{Layer, Wire, Writer};
use crate::{Error, Result};

/// The README notice every TLS refusal names.
const NOTICE: &str = "the README notice on sslmode";

/// What opening needs, checked once before the first connection: the
/// connection's settings and, for a TCP host whose `sslmode` asks for TLS, the
/// TLS connector, built only then (R-0048).
pub(crate) struct Connector {
    connection: Connection,
    /// How long a connection's task waits for the server to close its
    /// socket once the session has ended ([`CLOSE_LIMIT`]).
    close_limit: Duration,
    /// Whether each connection's messages go by way of a [`Wire`].
    watched: bool,
    #[cfg(feature = "tls")]
    tls: Option<crate::tls::Tls>,
}

impl Connector {
    /// Checks `connection` before any connection opens: its required values,
    /// and, for each TCP host, that its `sslmode` can be met with the features
    /// compiled in (R-0111).
    pub(crate) fn new(connection: Connection) -> Result<Connector> {
        connection.check_required()?;
        let tcp: Vec<&Host> = connection.hosts.iter().filter(|h| !h.is_socket()).collect();
        let mode = connection.sslmode;
        #[cfg(not(feature = "tls"))]
        {
            if let Some(host) = tcp.first() {
                if mode.needs_tls() {
                    return Err(Error::Config {
                        message: format!(
                            "sslmode is \"{}\" for the TCP host {host}, which needs morm's `tls` \
                             feature: turn it on, as morm = {{ features = [\"tls\"] }} in \
                             Cargo.toml, or set sslmode = \"disable\" for a server reached \
                             over a network you trust that offers no TLS ({NOTICE}). A Unix \
                             socket needs neither",
                            mode.as_str()
                        )
                        .into(),
                    });
                }
                if mode == SslMode::Prefer {
                    morm_core::warn::warn(format_args!(
                        "sslmode is \"prefer\" for the TCP host {host}, but morm's `tls` \
                         feature is off, so this connection can only be unencrypted; turn \
                         the feature on, or set sslmode = \"disable\" to say so ({NOTICE})"
                    ));
                }
            }
            Ok(Connector {
                connection,
                close_limit: CLOSE_LIMIT,
                watched: false,
            })
        }
        #[cfg(feature = "tls")]
        {
            let tls = if tcp.is_empty() || mode == SslMode::Disable {
                None
            } else {
                Some(crate::tls::Tls::new(&connection)?)
            };
            Ok(Connector {
                connection,
                close_limit: CLOSE_LIMIT,
                watched: false,
                tls,
            })
        }
    }

    /// Has each connection's task wait for the server's close for as long
    /// as `wait_timeout` too, when that is longer than [`CLOSE_LIMIT`]: a
    /// pool's, whose replacements wait on that close (R-0981).
    pub(crate) fn waiting_up_to(mut self, wait_timeout: Duration) -> Connector {
        self.close_limit = wait_timeout.max(CLOSE_LIMIT);
        self
    }

    /// [`open_in`](Self::open_in) with no pool, for the unit tests.
    #[cfg(test)]
    pub(crate) async fn open(&self) -> Result<Link> {
        self.open_in(None).await
    }

    /// Follows each connection's messages (`wire.rs`): for a pool behind a
    /// pooler, whether its caches are on or off, to send a described text
    /// without a name and catch the driver's own type lookups (R-0716).
    pub(crate) fn watching(mut self, watched: bool) -> Connector {
        self.watched = watched;
        self
    }

    /// Opens one connection, trying each host in order, and returns the first
    /// that answers and meets `target_session_attrs`, or the last host's
    /// error. Each connection whose socket opened keeps `place` until its
    /// server process has ended, one whose login failed or was cut off too.
    /// In a closed pool none opens: `PoolClosed`.
    pub(crate) async fn open_in(&self, place: Option<&Arc<Place>>) -> Result<Link> {
        let mut last = None;
        for host in &self.connection.hosts {
            match self.open_host(host, place).await {
                Ok(client) => return Ok(client),
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("a connection has at least one host"))
    }

    async fn open_host(&self, host: &Host, place: Option<&Arc<Place>>) -> Result<Link> {
        let c = &self.connection;
        let mode = c.sslmode_for(host);
        let config = driver_config(c, host, mode);
        let open = async {
            // Each address a TCP host's name resolves to, in turn, as the
            // driver's own connect does: the socket, the login and the
            // target_session_attrs check on one, then the next if any of
            // those fails (check 4's S14-25).
            let addrs = match addresses(host).await {
                Ok(addrs) => addrs,
                Err(e) => return Err(connect_error(e).await),
            };
            let mut failed = Vec::new();
            for addr in addrs {
                match self.open_at(host, mode, &config, &addr, place).await {
                    Ok(opened) => return Ok(opened),
                    Err(e) => failed.push((addr, e)),
                }
            }
            Err(each_failed(host, failed).await)
        };
        match tokio::time::timeout(c.connect_timeout, open).await {
            Ok(Ok(opened)) => opened,
            Ok(Err(e)) if no_tls_offered(&e) => Err(Error::Connect(Box::new(
                driver_error(format!(
                    "the server at {host} doesn't offer TLS, and sslmode is \"{}\" (\"require\" \
                     is the default when sslmode is set nowhere), so morm refused to connect \
                     without it. A server reached over TCP without TLS needs sslmode = \
                     \"disable\" set explicitly, in morm.toml, MORM_DB_SSLMODE or the URL; read \
                     {NOTICE} first",
                    c.sslmode.as_str()
                ))
                .await,
            ))),
            Ok(Err(e)) => match old_pgbouncer(&e) {
                Some(message) => Err(Error::Config {
                    message: options_refused(message, c.pooler).into(),
                }),
                None => Err(Error::Connect(Box::new(e))),
            },
            Err(_) => Err(Error::Connect(Box::new(
                driver_error(format!(
                    "opening a connection to {host} took longer than connect_timeout, {:?}",
                    c.connect_timeout
                ))
                .await,
            ))),
        }
    }

    /// Opens a connection to one of `host`'s addresses: the socket, the
    /// login and the `target_session_attrs` check. A server that is too old
    /// is the inner error, which fails the host.
    async fn open_at(
        &self,
        host: &Host,
        mode: SslMode,
        config: &tokio_postgres::Config,
        addr: &PeerAddr,
        place: Option<&Arc<Place>>,
    ) -> std::result::Result<Result<Link>, tokio_postgres::Error> {
        let c = &self.connection;
        let place = match place.map(SocketPlace::new).transpose() {
            Ok(place) => place,
            Err(e) => return Ok(Err(e)),
        };
        let connect_timeout = config
            .get_connect_timeout()
            .copied()
            .unwrap_or(Duration::MAX);
        // The server's version comes with the login, in its server_version
        // parameter, so checking it costs no round trip. morm opens the
        // socket itself, so the connection's task can read it to the
        // server's end-of-file once the client drops (review 3's S14-22).
        let watch = Arc::new(Watch::new());
        let kept = Arc::clone(&watch);
        let opened = match addr {
            PeerAddr::Tcp(addr) => connect_tcp(*addr, config, connect_timeout).await,
            PeerAddr::Unix(path) => connect_unix(path, connect_timeout).await,
        };
        let sock = match opened {
            Ok(sock) => sock,
            Err(e) => return Err(connect_error(e).await),
        };
        let limit = self.close_limit;
        let wire = self.watched.then(Arc::<Wire>::default);
        let (stream, back) = Tracked::new(sock, wire.clone());
        let ending = wire.clone();
        let mut login = Login {
            back: Some(back),
            place,
        };
        let (stop, stopped) = oneshot::channel();
        let (client, version, task, tls) = async {
            #[cfg(feature = "tls")]
            if mode != SslMode::Disable
                && let Some(tls) = &self.tls
                && let HostKind::Tcp(name) = &host.kind
            {
                let connect = match tls.connect_for(name, wire.clone()) {
                    Ok(connect) => connect,
                    Err(e) => return Err(io_error(e).await),
                };
                let (client, connection) = config.connect_raw(stream, connect).await?;
                let version = connection.parameter("server_version").and_then(version_num);
                let (back, place) = login.done();
                let task =
                    tokio::spawn(drive(connection, kept, back, stopped, limit, place, ending));
                return Ok::<_, tokio_postgres::Error>((client, version, task, true));
            }
            #[cfg(not(feature = "tls"))]
            let _ = mode;
            let (client, connection) = config.connect_raw(stream, NoTls).await?;
            let version = connection.parameter("server_version").and_then(version_num);
            let (back, place) = login.done();
            let task = tokio::spawn(drive(connection, kept, back, stopped, limit, place, ending));
            Ok((client, version, task, false))
        }
        .await?;
        // R-0603: refused before anything runs on it. Dropping the client
        // closes the connection.
        if let Some(version_num) = version
            && version_num < MIN_VERSION_NUM
        {
            return Ok(Err(Error::ServerTooOld { version_num }));
        }
        // What the driver's own connect checks after its login, here since
        // morm opened the socket.
        check_session_attrs(&client, c.target_session_attrs).await?;
        if let Some(path) = search_path_after_login(c) {
            // Before anything else runs on the connection. The value is a
            // bound parameter, so it never becomes SQL, and set_config reads
            // it as the startup parameter would have, as one list (R-0109).
            // Qualified, so no schema on the role's own path can stand in for
            // the function.
            client
                .query_typed(
                    "SELECT pg_catalog.set_config('search_path', $1, false)",
                    &[(&path, tokio_postgres::types::Type::TEXT)],
                )
                .await?;
        }
        let peer = Peer {
            addr: addr.clone(),
            name: match &host.kind {
                HostKind::Tcp(name) => Some(name.clone()),
                HostKind::Socket(_) => None,
            },
            connect_timeout,
        };
        Ok(Ok(Link {
            client,
            task,
            stop,
            tls,
            tcp: !host.is_socket(),
            peer: Arc::new(peer),
            watch,
            wire,
        }))
    }
}

/// The error once every address of a host has failed. With one address,
/// its error. With several, the last one's, as the driver's connect returns
/// it, when that came from the server, so it keeps its SQLSTATE, such as
/// "too many clients", which the pool reads, or says the server offers no
/// TLS; otherwise one that says what each address failed with.
async fn each_failed(
    host: &Host,
    mut failed: Vec<(PeerAddr, tokio_postgres::Error)>,
) -> tokio_postgres::Error {
    let keep_last = failed.last().is_some_and(|(_, last)| {
        failed.len() == 1 || last.as_db_error().is_some() || no_tls_offered(last)
    });
    if keep_last {
        return failed.pop().expect("checked above").1;
    }
    let each: Vec<String> = failed
        .iter()
        .map(|(addr, e)| {
            // As `Error::Connect` shows it alone: the driver's kind, such as
            // "error performing TLS handshake", then its cause; a failure
            // morm found itself, its cause.
            let why = match std::error::Error::source(e) {
                Some(cause) if is_connecting(e) => cause.to_string(),
                Some(cause) => format!("{e}: {cause}"),
                None => e.to_string(),
            };
            format!("{addr}: {why}")
        })
        .collect();
    connect_error(io::Error::other(format!(
        "each address {host} resolves to failed: {}",
        each.join("; ")
    )))
    .await
}

/// The driver's config for one host.
fn driver_config(c: &Connection, host: &Host, mode: SslMode) -> tokio_postgres::Config {
    let mut config = tokio_postgres::Config::new();
    match &host.kind {
        HostKind::Socket(dir) => config.host_path(dir),
        HostKind::Tcp(name) => config.host(name),
    };
    config
        .port(host.port)
        .user(c.user.as_deref().expect("checked by Connector::new"))
        .dbname(c.name.as_deref().expect("checked by Connector::new"))
        .application_name(&c.application_name)
        .options(options(c))
        .connect_timeout(c.connect_timeout);
    tcp_settings(&mut config)
        .target_session_attrs(match c.target_session_attrs {
            TargetSessionAttrs::Any => tokio_postgres::config::TargetSessionAttrs::Any,
            TargetSessionAttrs::ReadWrite => tokio_postgres::config::TargetSessionAttrs::ReadWrite,
            TargetSessionAttrs::ReadOnly => tokio_postgres::config::TargetSessionAttrs::ReadOnly,
        })
        .ssl_mode(match mode {
            SslMode::Disable => tokio_postgres::config::SslMode::Disable,
            SslMode::Prefer => tokio_postgres::config::SslMode::Prefer,
            SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => {
                tokio_postgres::config::SslMode::Require
            }
        });
    if let Some(password) = &c.password {
        config.password(password.expose());
    }
    config
}

/// The TCP settings every socket morm opens to a server gets, a cancel
/// request's too, as the driver's own cancel used the connection's: the
/// keepalives and user timeout of R-0696.
fn tcp_settings(config: &mut tokio_postgres::Config) -> &mut tokio_postgres::Config {
    config
        .keepalives(true)
        .keepalives_idle(KEEPALIVE_IDLE)
        .keepalives_interval(KEEPALIVE_INTERVAL)
        .keepalives_retries(KEEPALIVE_RETRIES)
        .tcp_user_timeout(TCP_USER_TIMEOUT)
}

/// An open connection: its client, and the task that drives its socket.
pub(crate) struct Link {
    pub(crate) client: Client,
    /// Ends once the server has answered everything sent on the connection
    /// and closed its socket, which happens only after the client drops or
    /// the server ends the session: the task reads the socket to the
    /// server's end-of-file, so its end means the server process has left
    /// (review 3's S14-22).
    pub(crate) task: JoinHandle<()>,
    /// Has the task close the connection now, whatever runs on it: the
    /// client sees it closed at once. Dropped unsent, it does nothing.
    pub(crate) stop: oneshot::Sender<()>,
    /// Whether it was opened with the TLS connector, which a cancel request
    /// for it then uses too.
    pub(crate) tls: bool,
    /// Whether it reaches its server over TCP, not a Unix socket.
    pub(crate) tcp: bool,
    /// Where its socket reached the server: where a cancel request for it
    /// goes.
    pub(crate) peer: Arc<Peer>,
    /// What its socket task shares with the client's side: the error that
    /// closed it, and where a hold's notifications go.
    pub(crate) watch: Arc<Watch>,
    /// What its messages go by way of, behind a pooler.
    pub(crate) wire: Option<Arc<Wire>>,
}

/// What a connection's socket task shares with the client's side.
pub(crate) struct Watch {
    /// The error that closed the connection, kept by its task once it has
    /// ended: a `FATAL` the server sent, such as a recovery conflict's
    /// `40001` or an admin shutdown's `57P01`, or a broken socket. Empty
    /// while it's open, and when it closed cleanly (R-0697).
    pub(crate) closed_by: OnceLock<tokio_postgres::Error>,
    /// Where the task sends the notifications the connection receives: the
    /// channel of the hold that took it, set when the hold does, before it
    /// sends anything. Unset on a pooled connection, which never listens, so
    /// a notification there is dropped (R-1303).
    pub(crate) notify: OnceLock<UnboundedSender<Event>>,
    /// [`SETTING_UP`], [`ADOPTED`] once a hold has stored it fully set up,
    /// or [`ENDED`] once the task has ended.
    state: AtomicU8,
    /// Tells this connection's [`Event::Closed`] from another's.
    pub(crate) id: u64,
}

const SETTING_UP: u8 = 0;
const ADOPTED: u8 = 1;
const ENDED: u8 = 2;

/// What a socket task sends a hold.
pub(crate) enum Event {
    /// A notification on a channel the hold listens on.
    Notification(crate::Notification),
    /// The connection the hold had stored has closed: notifications sent
    /// meanwhile are lost.
    Closed {
        /// Its [`Watch::id`].
        id: u64,
        /// Whether a recovery conflict on a hot standby ended it.
        recovery_conflict: bool,
    },
}

impl Watch {
    fn new() -> Watch {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Watch {
            closed_by: OnceLock::new(),
            notify: OnceLock::new(),
            state: AtomicU8::new(SETTING_UP),
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Marks the connection as its hold's, fully set up: from now on its
    /// task tells the hold when it closes. `false` when it has closed
    /// already, so it's lost before it was ever used.
    pub(crate) fn adopt(&self) -> bool {
        self.state
            .compare_exchange(SETTING_UP, ADOPTED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Whether the task has ended, or was told to stop: it has then kept the
    /// error that closed the connection, if any.
    pub(crate) fn has_ended(&self) -> bool {
        self.state.load(Ordering::Acquire) == ENDED
    }

    /// The task has ended, or was told to stop: tells the hold, if one has
    /// adopted the connection.
    fn ended(&self) {
        if self.state.swap(ENDED, Ordering::AcqRel) == ADOPTED
            && let Some(notify) = self.notify.get()
        {
            let recovery_conflict = self
                .closed_by
                .get()
                .and_then(tokio_postgres::Error::as_db_error)
                .is_some_and(crate::hold::is_recovery_conflict);
            let _ = notify.send(Event::Closed {
                id: self.id,
                recovery_conflict,
            });
        }
    }
}

/// Calls [`Watch::ended`] when a socket task ends, however it ends: also
/// when the runtime shuts down; and as soon as `db.close()` stops it.
struct Ending(Arc<Watch>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.ended();
    }
}

/// Drives a connection's socket until it closes, then keeps the error that
/// closed it, if any, where the client's side can read it (R-0697): the
/// driver reports a `FATAL` sent while no statement was running only here,
/// and the next statement sees just "connection closed". A notification is
/// sent to the hold that took the connection, if any (R-1303); a notice,
/// such as a `RAISE WARNING`, is logged through `log` at `info`, as the
/// driver's own task logs it.
///
/// Once the driver is done, after sending `Terminate` and shutting the
/// socket's write side when the client dropped, the task reads the socket
/// to the server's end-of-file, so it ends only once the server has closed
/// the connection. A backend closes its socket only after it has left the
/// server's process array, so from then on it counts against neither
/// `max_connections` nor its role's `CONNECTION LIMIT` (review 3's S14-22).
/// Until then it keeps the connection's `place` in its pool, and with it a
/// replaced connection's momentary extra, which both end at the pool's
/// `wait_timeout` by themselves (R-0981).
///
/// `stop` ends it with the client still there, as `db.close()` does to one
/// still busy: the client sees the connection closed at once, and the task
/// reads on to the server's end-of-file, for at most the pool's
/// `wait_timeout`.
async fn drive<T>(
    mut connection: tokio_postgres::Connection<Tracked, T>,
    watch: Arc<Watch>,
    back: oneshot::Receiver<Sock>,
    stop: oneshot::Receiver<()>,
    limit: Duration,
    place: Option<SocketPlace>,
    wire: Option<Arc<Wire>>,
) where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let ending = Ending(watch);
    let watch = &ending.0;
    let mut stop = Some(stop);
    let stopped = loop {
        let next = std::future::poll_fn(|cx| {
            if let Some(Poll::Ready(told)) = stop.as_mut().map(|stop| Pin::new(stop).poll(cx)) {
                stop = None;
                if told.is_ok() {
                    return Poll::Ready(Err(Stopped));
                }
            }
            connection.poll_message(cx).map(Ok)
        });
        let Ok(next) = next.await else { break true };
        match next {
            Some(Ok(AsyncMessage::Notification(n))) => {
                if let Some(notify) = watch.notify.get() {
                    let _ = notify.send(Event::Notification(crate::Notification {
                        channel: n.channel().to_owned(),
                        payload: n.payload().to_owned(),
                        process_id: n.process_id(),
                    }));
                }
            }
            Some(Ok(AsyncMessage::Notice(notice))) => {
                log::info!("{}: {}", notice.severity(), notice.message());
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => {
                let _ = watch.closed_by.set(e);
                break false;
            }
            None => break false,
        }
    };
    // Dropping the driver's side hands the socket back.
    drop(connection);
    if stopped {
        drop(ending);
        if let Ok(sock) = back.await {
            cut_off(sock, place).await;
        }
    } else if let Ok(mut sock) = back.await {
        // A connection morm ended itself over a type lookup sent no
        // `Terminate`: closing the write side has the server end it, once
        // it has sent the run's rows, which the read below takes.
        if wire.is_some_and(|w| w.caught()) {
            use tokio::io::AsyncWriteExt;
            let _ = sock.shutdown().await;
        }
        drain(sock, limit, place).await;
    }
}

/// [`drive`] was told to stop.
struct Stopped;

/// How long a connection's task waits at least for the server to close a
/// socket whose session has ended on morm's side: a server that never does
/// is let go after as long as TCP's keepalives take to give up on one, or
/// after the pool's `wait_timeout` when that is longer, so a replacement
/// waiting on the close waits its whole `wait_timeout` (check 4's S14-26).
const CLOSE_LIMIT: Duration = TCP_USER_TIMEOUT;

/// Reads `sock` until the server closes it, or it fails, discarding what
/// comes, for at most `limit`, and keeps `place` until then.
async fn drain(mut sock: Sock, limit: Duration, place: Option<SocketPlace>) {
    use tokio::io::AsyncReadExt;
    let mut buf = [0_u8; 512];
    let end = async { while let Ok(1..) = sock.read(&mut buf).await {} };
    let _ = tokio::time::timeout(limit, end).await;
    drop(place);
}

/// Ends a connection from morm's side, whatever its server process is at:
/// closes the socket's write side, which ends the process once it reads on,
/// then waits for that for at most the pool's `wait_timeout`. Past it the
/// place isn't counted, and the socket closes.
async fn cut_off(mut sock: Sock, place: Option<SocketPlace>) {
    use tokio::io::AsyncWriteExt;
    let _ = sock.shutdown().await;
    let limit = place.as_ref().map_or(CLOSE_LIMIT, SocketPlace::limit);
    drain(sock, limit, place).await;
}

/// A connection that is logging in. When its login fails or is cut off, by
/// `connect_timeout` or as its call is dropped, no task drives its socket
/// yet, and its server process may still be in the login: dropping this has
/// a task close the socket's write side, so the server ends the process
/// once it reads on, and keep the place until it has (R-0650).
struct Login {
    /// Unset once the login is done.
    back: Option<oneshot::Receiver<Sock>>,
    place: Option<SocketPlace>,
}

impl Login {
    /// It has logged in: its socket, once the driver is done with it, and
    /// its place are now [`drive`]'s.
    fn done(&mut self) -> (oneshot::Receiver<Sock>, Option<SocketPlace>) {
        (self.back.take().expect("done once"), self.place.take())
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        // The driver has dropped its side, so the socket is back.
        if let Some(mut back) = self.back.take()
            && let Some(place) = self.place.take()
            && let Ok(sock) = back.try_recv()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(cut_off(sock, Some(place)));
        }
    }
}

/// A connection's socket, which morm opens itself (review 3's S14-22).
pub(crate) enum Sock {
    Tcp(tokio::net::TcpStream),
    Unix(tokio::net::UnixStream),
}

impl AsyncRead for Sock {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Sock::Tcp(s) => Pin::new(s).poll_read(cx, buf),
            Sock::Unix(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Sock {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Sock::Tcp(s) => Pin::new(s).poll_write(cx, buf),
            Sock::Unix(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Sock::Tcp(s) => Pin::new(s).poll_flush(cx),
            Sock::Unix(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Sock::Tcp(s) => Pin::new(s).poll_shutdown(cx),
            Sock::Unix(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

/// The socket as the driver holds it: when the driver drops it, it goes back
/// to the connection's task, which reads it to the server's end-of-file
/// ([`drive`]).
pub(crate) struct Tracked {
    sock: Option<Sock>,
    back: Option<oneshot::Sender<Sock>>,
    wire: Option<Arc<Wire>>,
    writer: Writer,
}

impl Tracked {
    fn new(sock: Sock, wire: Option<Arc<Wire>>) -> (Tracked, oneshot::Receiver<Sock>) {
        let (tx, rx) = oneshot::channel();
        (
            Tracked {
                sock: Some(sock),
                back: Some(tx),
                wire,
                writer: Writer::default(),
            },
            rx,
        )
    }

    fn sock(&mut self) -> Pin<&mut Sock> {
        self.parts().0
    }

    fn parts(&mut self) -> (Pin<&mut Sock>, &mut Writer, Option<&Wire>) {
        let sock = Pin::new(self.sock.as_mut().expect("held until it drops"));
        (sock, &mut self.writer, self.wire.as_deref())
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        if let (Some(sock), Some(back)) = (self.sock.take(), self.back.take()) {
            // With none to take it, as when the runtime shuts down, the
            // socket closes.
            let _ = back.send(sock);
        }
    }
}

impl AsyncRead for Tracked {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let read = this.sock().poll_read(cx, buf);
        if let (Some(wire), Poll::Ready(Ok(()))) = (&this.wire, &read) {
            wire.got(Layer::Socket, &buf.filled()[before..]);
        }
        read
    }
}

impl AsyncWrite for Tracked {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let (sock, writer, wire) = self.get_mut().parts();
        writer.poll_write(wire, Layer::Socket, sock, cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let (mut sock, writer, _) = self.get_mut().parts();
        ready!(writer.poll_out(sock.as_mut(), cx))?;
        sock.poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let (mut sock, writer, _) = self.get_mut().parts();
        ready!(writer.poll_out(sock.as_mut(), cx))?;
        sock.poll_shutdown(cx)
    }
}

/// Where a connection's socket reached its server, so a cancel request for
/// it reaches the same server: the address, and for TCP the host's name,
/// which TLS checks the certificate against.
#[derive(Debug)]
pub(crate) struct Peer {
    addr: PeerAddr,
    #[cfg_attr(not(feature = "tls"), allow(dead_code))]
    name: Option<String>,
    connect_timeout: Duration,
}

#[derive(Debug, Clone)]
enum PeerAddr {
    Tcp(std::net::SocketAddr),
    Unix(std::path::PathBuf),
}

impl std::fmt::Display for PeerAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeerAddr::Tcp(addr) => write!(f, "{addr}"),
            PeerAddr::Unix(path) => write!(f, "{}", path.display()),
        }
    }
}

/// The addresses to try for `host`, in order, as the driver's own connect
/// finds them: each one a TCP host's name resolves to, or a Unix socket's
/// path.
async fn addresses(host: &Host) -> io::Result<Vec<PeerAddr>> {
    match &host.kind {
        HostKind::Tcp(name) => {
            let addrs: Vec<PeerAddr> = tokio::net::lookup_host((name.as_str(), host.port))
                .await?
                .map(PeerAddr::Tcp)
                .collect();
            if addrs.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{name} resolves to no address"),
                ));
            }
            Ok(addrs)
        }
        HostKind::Socket(dir) => Ok(vec![PeerAddr::Unix(
            dir.join(format!(".s.PGSQL.{}", host.port)),
        )]),
    }
}

/// `connect` within `limit`, timing out as the driver's own connect does.
async fn within<T>(limit: Duration, connect: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    match tokio::time::timeout(limit, connect).await {
        Ok(opened) => opened,
        Err(_) => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "connection timed out",
        )),
    }
}

async fn connect_tcp(
    addr: std::net::SocketAddr,
    config: &tokio_postgres::Config,
    limit: Duration,
) -> io::Result<Sock> {
    let stream = within(limit, tokio::net::TcpStream::connect(addr)).await?;
    stream.set_nodelay(true)?;
    let sock = socket2::SockRef::from(&stream);
    #[cfg(target_os = "linux")]
    if let Some(timeout) = config.get_tcp_user_timeout() {
        sock.set_tcp_user_timeout(Some(*timeout))?;
    }
    if config.get_keepalives() {
        let keepalive = socket2::TcpKeepalive::new().with_time(config.get_keepalives_idle());
        #[cfg(not(any(
            target_os = "aix",
            target_os = "redox",
            target_os = "solaris",
            target_os = "openbsd"
        )))]
        let keepalive = match config.get_keepalives_interval() {
            Some(interval) => keepalive.with_interval(interval),
            None => keepalive,
        };
        #[cfg(not(any(
            target_os = "aix",
            target_os = "redox",
            target_os = "solaris",
            target_os = "windows",
            target_os = "openbsd"
        )))]
        let keepalive = match config.get_keepalives_retries() {
            Some(retries) => keepalive.with_retries(retries),
            None => keepalive,
        };
        sock.set_tcp_keepalive(&keepalive)?;
    }
    Ok(Sock::Tcp(stream))
}

async fn connect_unix(path: &std::path::Path, limit: Duration) -> io::Result<Sock> {
    Ok(Sock::Unix(
        within(limit, tokio::net::UnixStream::connect(path)).await?,
    ))
}

/// `target_session_attrs` checked on a new connection as the driver's own
/// connect checks it, by `SHOW transaction_read_only`, with its messages.
async fn check_session_attrs(
    client: &Client,
    attrs: TargetSessionAttrs,
) -> std::result::Result<(), tokio_postgres::Error> {
    let refused = match attrs {
        TargetSessionAttrs::Any => return Ok(()),
        TargetSessionAttrs::ReadWrite => ("on", "database does not allow writes"),
        TargetSessionAttrs::ReadOnly => ("off", "database is not read only"),
    };
    let rows = client.simple_query("SHOW transaction_read_only").await?;
    let read_only = rows.iter().find_map(|m| match m {
        tokio_postgres::SimpleQueryMessage::Row(row) => row.get(0),
        _ => None,
    });
    if read_only == Some(refused.0) {
        return Err(
            connect_error(io::Error::new(io::ErrorKind::PermissionDenied, refused.1)).await,
        );
    }
    Ok(())
}

/// TCP keepalives on every connection morm opens over TCP, so a server or
/// network that has gone away is noticed within about a minute: the first
/// probe after 20 s idle, then one every 10 s, the connection dropped after
/// 4 unanswered (R-0696). A held connection also has the server keep the
/// same on its side, so the server clears the session as soon.
pub(crate) const KEEPALIVE_IDLE: Duration = Duration::from_secs(20);
pub(crate) const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);
pub(crate) const KEEPALIVE_RETRIES: u32 = 4;

/// Keepalive probes are sent only while nothing sent is waiting for an
/// acknowledgement, so a side with data outstanding, such as a request to a
/// dead server or a notification to a dead client, would wait out TCP's
/// retransmissions, about 15 minutes on Linux. The user timeout drops the
/// connection when data has gone unacknowledged this long: on every TCP
/// connection on the client's side, and on a held one on the server's too
/// (R-0696).
pub(crate) const TCP_USER_TIMEOUT: Duration = Duration::from_secs(60);

/// PgBouncer's refusal of the `options` startup parameter, which it accepts
/// only from 1.20 (R-0670, DK1): its message, when `e` is that. PgBouncer
/// doesn't translate its messages, so the text is stable.
fn old_pgbouncer(e: &tokio_postgres::Error) -> Option<&str> {
    let db = e.as_db_error()?;
    db.message()
        .starts_with("unsupported startup parameter: options")
        .then_some(db.message())
}

/// `Error::Config`'s message for PgBouncer's refusal of `options`: it quotes
/// PgBouncer and names both fixes, and with `pooler = "none"` first says to
/// set `pooler = "transaction"` (R-0670).
fn options_refused(message: &str, pooler: Pooler) -> String {
    let first = if pooler == Pooler::None {
        "This connection reaches PgBouncer: first set pooler = \"transaction\" in [database], \
         or in the pool's [pools.<name>]. Then: "
    } else {
        ""
    };
    format!(
        "PgBouncer refused the connection with \"{message}\". {first}morm sends TimeZone=UTC and \
         standard_conforming_strings=on in the options startup parameter, which PgBouncer accepts \
         from 1.20 on. Fix it one of two ways: upgrade PgBouncer to 1.20 or later; or add options \
         to its ignore_startup_parameters and set the role's timezone to UTC (ALTER ROLE <role> \
         SET timezone = 'UTC'), keeping its standard_conforming_strings on, which morm checks \
         when a pool starts"
    )
}

impl Connector {
    /// Sends a cancel request for the statement running on the connection
    /// `token` came from, over a socket of its own to the same server
    /// address, `peer`, with the same TLS setting, bounded by
    /// `connect_timeout`. Whether it was sent; a statement already finished
    /// ignores it.
    pub(crate) async fn cancel(&self, token: &CancelToken, peer: &Peer, tls: bool) -> bool {
        let send = async {
            let sock = match &peer.addr {
                PeerAddr::Tcp(addr) => {
                    // The connection's own keepalives and user timeout (check
                    // 4's S14-27).
                    let mut config = tokio_postgres::Config::new();
                    tcp_settings(&mut config);
                    connect_tcp(*addr, &config, peer.connect_timeout).await
                }
                PeerAddr::Unix(path) => connect_unix(path, peer.connect_timeout).await,
            };
            let Ok(sock) = sock else { return false };
            #[cfg(feature = "tls")]
            if tls
                && let Some(maker) = &self.tls
                && let Some(name) = &peer.name
            {
                let Ok(connect) = maker.connect_for(name, None) else {
                    return false;
                };
                return token.cancel_query_raw(sock, connect).await.is_ok();
            }
            let _ = tls;
            token.cancel_query_raw(sock, NoTls).await.is_ok()
        };
        matches!(
            tokio::time::timeout(self.connection.connect_timeout, send).await,
            Ok(true)
        )
    }
}

/// The oldest server morm connects to, as `server_version_num`: Postgres 15
/// (R-0603, R-0004).
const MIN_VERSION_NUM: u32 = 150_000;

/// `server_version_num` from the `server_version` a server reports at login,
/// such as `18.1`, `17.2 (Debian 17.2-1.pgdg120+1)`, `16beta1` or `9.6.24`:
/// the major version times 10000 plus the minor, or for 9.x and older, as
/// `9.6.24` is `90624`. `None` when it doesn't start with a number.
fn version_num(text: &str) -> Option<u32> {
    let release = text
        .split(|c: char| c != '.' && !c.is_ascii_digit())
        .next()?;
    let mut parts = release.split('.').map(|p| p.parse::<u32>().ok());
    let major = parts.next()??;
    let mut next = || parts.next().flatten().unwrap_or(0);
    Some(if major >= 10 {
        major
            .saturating_mul(10_000)
            .saturating_add(next().min(9_999))
    } else {
        let minor = next().min(99);
        major * 10_000 + minor * 100 + next().min(99)
    })
}

/// Whether `search_path` goes in the `options` startup parameter: straight
/// to Postgres, and only when it's ASCII. Postgres splits `options` at every
/// byte its C library's `isspace()` counts as a space under the database's
/// `LC_CTYPE`, and some locales count `0xA0` or `0x85`, bytes inside a
/// character such as `à` or `Ņ`, so a non-ASCII value could end early there
/// and the rest set other settings, `TimeZone` among them (R-1205). Escaping
/// can't help: the backslash would have to sit inside the character.
fn search_path_at_login(c: &Connection) -> bool {
    c.pooler == Pooler::None && c.search_path.is_ascii()
}

/// The `search_path` to set just after login, before anything else runs: a
/// non-ASCII one, straight to Postgres (R-0109). Behind PgBouncer in
/// transaction mode none is sent; it goes on the role (R-0670).
fn search_path_after_login(c: &Connection) -> Option<&str> {
    (c.pooler == Pooler::None && !c.search_path.is_ascii()).then_some(c.search_path.as_str())
}

/// The `options` startup parameter: `TimeZone=UTC` (R-1205) and
/// `standard_conforming_strings=on`, which the fragment scanner reads strings
/// by (R-1221), always, and an ASCII `search_path` straight to Postgres
/// (R-0109). Behind PgBouncer in transaction mode those two are the settings
/// sent there; PgBouncer tracks both per client (R-0670).
fn options(c: &Connection) -> String {
    let mut options = String::from("-c TimeZone=UTC -c standard_conforming_strings=on");
    if search_path_at_login(c) {
        options.push_str(" -c search_path=");
        for ch in c.search_path.chars() {
            // Every character here is ASCII, and an ASCII byte is a space to
            // Postgres only if it's ASCII whitespace. A backslash before one,
            // or before a backslash, keeps it inside the value. The loader
            // refuses an ASCII control character in search_path; escaping every
            // whitespace character here too means none can end the value
            // early, whatever built the connection.
            if ch.is_ascii_whitespace() || ch == '\u{b}' || ch == '\\' {
                options.push('\\');
            }
            options.push(ch);
        }
    }
    options
}

/// Whether the driver refused because the server answered no to TLS.
fn no_tls_offered(e: &tokio_postgres::Error) -> bool {
    std::error::Error::source(e).is_some_and(|s| s.to_string() == "server does not support TLS")
}

/// A driver error holding `message`, so `Error::Connect` can name the host
/// and the README notice: `tokio-postgres` has no public constructor, so the
/// message comes back through a stream, in memory, that fails with it at once.
async fn driver_error(message: String) -> tokio_postgres::Error {
    io_error(io::Error::other(message)).await
}

/// The driver's error for `e`, such as a failure opening the socket, built
/// the same way.
async fn io_error(e: io::Error) -> tokio_postgres::Error {
    let stream = Failing(Some(e));
    let mut config = tokio_postgres::Config::new();
    config
        .user("morm")
        .ssl_mode(tokio_postgres::config::SslMode::Disable);
    match config.connect_raw(stream, NoTls).await {
        Err(e) => e,
        Ok(_) => unreachable!("a stream that fails every write can't open"),
    }
}

/// The driver's error for `e`, a failure to connect morm found itself: a
/// socket that didn't open, a name that resolves to nothing, or a
/// `target_session_attrs` refusal. tokio-postgres can't build its own
/// connect kind outside its connect, so `e` is marked, and
/// [`Error::Connect`](crate::Error::Connect) reads as the driver's connect
/// error did, "error connecting to server: ..." (check 4's S14-28).
async fn connect_error(e: io::Error) -> tokio_postgres::Error {
    io_error(io::Error::new(e.kind(), Connecting(e))).await
}

/// Whether `e` is a failure to connect that [`connect_error`] made.
pub(crate) fn is_connecting(e: &tokio_postgres::Error) -> bool {
    std::error::Error::source(e)
        .and_then(|cause| cause.downcast_ref::<io::Error>())
        .and_then(io::Error::get_ref)
        .is_some_and(|inner| inner.is::<Connecting>())
}

/// The mark [`connect_error`] puts on its cause; it reads as the cause.
#[derive(Debug)]
struct Connecting(io::Error);

impl std::fmt::Display for Connecting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for Connecting {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        std::error::Error::source(&self.0)
    }
}

/// A stream that fails its first read or write with the error it holds.
struct Failing(Option<io::Error>);

impl Failing {
    fn fail<T>(&mut self) -> Poll<io::Result<T>> {
        Poll::Ready(Err(self
            .0
            .take()
            .unwrap_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))))
    }
}

impl AsyncRead for Failing {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.get_mut().fail()
    }
}

impl AsyncWrite for Failing {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        self.get_mut().fail()
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().fail()
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use morm_core::config::{Config, File};

    use super::*;

    fn connection(file: &str) -> Connection {
        Config::load_from(
            Some(File {
                path: "morm.toml",
                text: file,
            }),
            &|_| None,
        )
        .unwrap()
        .database
    }

    // covers: R-1205, R-0109
    #[test]
    fn every_connection_sends_utc_and_its_search_path_at_startup() {
        let c = connection("[database]\nsearch_path = \"app, public\"\n");
        assert_eq!(
            options(&c),
            "-c TimeZone=UTC -c standard_conforming_strings=on -c search_path=app,\\ public"
        );
        // Every whitespace character Postgres splits at is escaped, even in a
        // value the loader would refuse.
        let mut c = connection("[database]\n");
        c.search_path = "a\tb\nc\rd\u{b}e\u{c}f\\g h".to_owned();
        assert_eq!(
            options(&c),
            "-c TimeZone=UTC -c standard_conforming_strings=on -c search_path=a\\\tb\\\nc\\\rd\\\u{b}e\\\u{c}f\\\\g\\ h"
        );
        let c = connection("[database]\npooler = \"transaction\"\n");
        assert_eq!(
            options(&c),
            "-c TimeZone=UTC -c standard_conforming_strings=on",
            "behind PgBouncer, TimeZone alone"
        );
        assert_eq!(search_path_after_login(&c), None);
    }

    // covers: R-0109, R-1205, R-1206
    #[test]
    fn a_non_ascii_search_path_is_never_in_the_startup_packet() {
        // Each holds a byte, 0xA0 or 0x85, that some C libraries' isspace()
        // counts as a space under some locales (S10-15).
        for path in [
            "xà-cTimeZone=America/Lima",
            "public\u{a0}-cTimeZone=America/Lima",
            "xŅ-cstatement_timeout=7ms",
            "città, public",
        ] {
            let mut c = connection(&format!("[database]\nsearch_path = \"{path}\"\n"));
            assert_eq!(c.search_path, path);
            assert_eq!(
                options(&c),
                "-c TimeZone=UTC -c standard_conforming_strings=on",
                "{path:?}"
            );
            assert_eq!(search_path_after_login(&c), Some(path));
            // Built by hand, past the loader, the same.
            c.search_path = format!("{path} -c statement_timeout=1");
            assert_eq!(
                options(&c),
                "-c TimeZone=UTC -c standard_conforming_strings=on",
                "{path:?}"
            );
            assert_eq!(search_path_after_login(&c), Some(c.search_path.as_str()));
            // Behind PgBouncer, neither: the role's applies.
            c.pooler = Pooler::Transaction;
            assert_eq!(
                options(&c),
                "-c TimeZone=UTC -c standard_conforming_strings=on"
            );
            assert_eq!(search_path_after_login(&c), None);
        }
        let c = connection("[database]\nsearch_path = \"app, public\"\n");
        assert_eq!(search_path_after_login(&c), None, "ASCII goes at login");
    }

    // covers: R-0111
    #[test]
    fn required_values_are_checked_before_anything_opens() {
        let Err(Error::Config { message }) =
            Connector::new(connection("[database]\nname = \"app\"\n"))
        else {
            panic!("a missing user is refused");
        };
        assert!(message.contains("MORM_DB_USER"), "{message}");
    }

    // covers: R-0111, R-1277, R-0048
    #[cfg(not(feature = "tls"))]
    #[test]
    fn without_tls_a_tcp_host_that_needs_it_is_refused_and_a_socket_starts() {
        let base = "[database]\nuser = \"app\"\nname = \"app\"\n";
        for mode in ["", "sslmode = \"require\"\n", "sslmode = \"verify-full\"\n"] {
            let file = format!("{base}host = \"db.internal\"\n{mode}");
            let Err(Error::Config { message }) = Connector::new(connection(&file)) else {
                panic!("{file}: refused without the tls feature");
            };
            assert!(message.contains("sslmode"), "{message}");
            assert!(message.contains("`tls` feature"), "{message}");
            assert!(message.contains("sslmode = \"disable\""), "{message}");
        }
        for file in [
            format!("{base}host = \"/run/postgresql\"\nsslmode = \"verify-full\"\n"),
            format!("{base}host = \"db.internal\"\nsslmode = \"disable\"\n"),
        ] {
            Connector::new(connection(&file)).unwrap();
        }
        let capture = morm_core::warn::Capture::start();
        Connector::new(connection(&format!(
            "{base}host = \"db\"\nsslmode = \"prefer\"\n"
        )))
        .unwrap();
        let warnings = capture.finish();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("can only be unencrypted"),
            "{warnings:?}"
        );
    }

    // covers: R-0603
    #[test]
    fn the_version_comes_from_server_version_as_postgres_numbers_it() {
        for (text, num) in [
            ("18.1", 180_001),
            ("17.2 (Debian 17.2-1.pgdg120+1)", 170_002),
            ("16beta1", 160_000),
            ("15.0", 150_000),
            ("14.11", 140_011),
            ("10.23", 100_023),
            ("9.6.24", 90_624),
            ("19devel", 190_000),
        ] {
            assert_eq!(version_num(text), Some(num), "{text}");
        }
        assert_eq!(version_num(""), None);
        assert_eq!(version_num("PostgreSQL"), None);
    }

    /// A server on 127.0.0.1 that logs any client in, reporting
    /// `server_version` as `version`, and runs nothing.
    async fn server_reporting(version: &'static str) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let len = socket.read_u32().await.unwrap();
            let mut startup = vec![0; len as usize - 4];
            socket.read_exact(&mut startup).await.unwrap();
            // AuthenticationOk, ParameterStatus, BackendKeyData,
            // ReadyForQuery.
            let mut reply = b"R\0\0\0\x08\0\0\0\0S".to_vec();
            let param = format!("server_version\0{version}\0");
            reply.extend((param.len() as u32 + 4).to_be_bytes());
            reply.extend(param.as_bytes());
            reply.extend(b"K\0\0\0\x0c\0\0\0\x01\0\0\0\x02Z\0\0\0\x05I");
            socket.write_all(&reply).await.unwrap();
            let mut rest = Vec::new();
            let _ = socket.read_to_end(&mut rest).await;
        });
        port
    }

    // covers: R-0650
    #[tokio::test]
    async fn a_login_cut_off_ends_its_side_at_once_and_waits_for_the_server_only_so_long() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        // A server that takes the connection and never answers.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let connector = Connector::new(connection(&format!(
            "[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"app\"\nname = \"app\"\n\
             sslmode = \"disable\"\nconnect_timeout = \"60s\"\n"
        )))
        .unwrap();
        let limit = Duration::from_secs(60);
        let places = crate::places::Places::<()>::new(1, limit);
        let end = crate::places::after(limit);
        let Ok(crate::places::Got::Place(slot)) = places.take(end, || None, Some).await else {
            panic!("a place");
        };
        let place = Arc::downgrade(slot.place().unwrap());
        // The server has the whole startup message before the call is dropped.
        let mut server = {
            let mut open = std::pin::pin!(connector.open_in(slot.place()));
            let started = async {
                let (mut server, _) = listener.accept().await.unwrap();
                let len = server.read_u32().await.unwrap();
                let mut startup = vec![0; len as usize - 4];
                server.read_exact(&mut startup).await.unwrap();
                server
            };
            tokio::select! {
                _ = &mut open => panic!("the server never answers"),
                server = started => server,
            }
        };
        let cut = tokio::time::Instant::now();
        drop(slot);
        // morm's side closes now, not once its time is up, which ends a real
        // server's process.
        let ended = tokio::time::timeout(limit / 2, server.read(&mut [0])).await;
        assert_eq!(ended.expect("morm's side closed").unwrap(), 0);
        // It still waits for the server's. Only timers are left from here, so
        // the clock can be stopped and moved.
        tokio::time::pause();
        let now = tokio::time::Instant::now();
        assert!(place.upgrade().is_some(), "its process counts");
        tokio::time::sleep_until(cut + limit - Duration::from_millis(10)).await;
        assert!(place.upgrade().is_some(), "it waits {limit:?}");
        tokio::time::sleep_until(now + limit + Duration::from_millis(10)).await;
        assert!(place.upgrade().is_none(), "and no longer");
        tokio::time::resume();
        // The socket has closed too: the server's next byte is refused.
        let refused = async {
            while server.write_all(&[0]).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        let refused = tokio::time::timeout(limit, refused).await;
        refused.expect("the socket closed");
    }

    // covers: R-0603
    #[tokio::test]
    async fn a_server_below_15_is_refused_at_login() {
        let file = |port: u16| {
            format!(
                "[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"app\"\nname = \
                 \"app\"\nsslmode = \"disable\"\n"
            )
        };
        let port = server_reporting("14.11").await;
        let connector = Connector::new(connection(&file(port))).unwrap();
        match connector.open().await {
            Err(
                e @ Error::ServerTooOld {
                    version_num: 140_011,
                },
            ) => {
                assert!(e.to_string().contains("140011"), "{e}");
            }
            Err(other) => panic!("expected ServerTooOld, got {other}"),
            Ok(_) => panic!("a 14 server was accepted"),
        }
        let port = server_reporting("15.0").await;
        let connector = Connector::new(connection(&file(port))).unwrap();
        let link = connector.open().await.unwrap();
        assert!(!link.client.is_closed());
    }

    #[tokio::test]
    async fn a_driver_error_carries_the_message() {
        let e = Error::Connect(Box::new(
            driver_error("the server at h:5432 doesn't offer TLS".into()).await,
        ));
        assert_eq!(
            e.to_string(),
            "connecting failed: error communicating with the server: the server at h:5432 \
             doesn't offer TLS"
        );
    }

    /// An `ErrorResponse` with severity `severity`, SQLSTATE `code` and
    /// message `message`.
    fn error_response(severity: &str, code: &str, message: &str) -> Vec<u8> {
        let mut body = Vec::new();
        for (field, value) in [
            (b'S', severity),
            (b'V', severity),
            (b'C', code),
            (b'M', message),
        ] {
            body.push(field);
            body.extend(value.as_bytes());
            body.push(0);
        }
        body.push(0);
        let mut out = vec![b'E'];
        out.extend((body.len() as u32 + 4).to_be_bytes());
        out.extend(body);
        out
    }

    /// A server on 127.0.0.1 that reads one client's startup packet, then
    /// sends `reply` and closes.
    async fn server_answering(reply: Vec<u8>) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let len = socket.read_u32().await.unwrap();
            let mut startup = vec![0; len as usize - 4];
            socket.read_exact(&mut startup).await.unwrap();
            socket.write_all(&reply).await.unwrap();
        });
        port
    }

    fn tcp_file(port: u16, pooler: &str) -> String {
        format!(
            "[database]\nhost = \"127.0.0.1\"\nport = {port}\nuser = \"app\"\nname = \
             \"app\"\nsslmode = \"disable\"\npooler = \"{pooler}\"\n"
        )
    }

    // covers: R-0670
    #[tokio::test]
    async fn pgbouncers_refusal_of_options_is_config_naming_both_fixes() {
        let refusal = "unsupported startup parameter: options";
        for pooler in ["transaction", "none"] {
            let port = server_answering(error_response("FATAL", "08P01", refusal)).await;
            let connector = Connector::new(connection(&tcp_file(port, pooler))).unwrap();
            let Err(Error::Config { message }) = connector.open().await else {
                panic!("{pooler}: PgBouncer's refusal of options is Error::Config");
            };
            assert!(message.contains(&format!("\"{refusal}\"")), "{message}");
            assert!(
                message.contains("upgrade PgBouncer to 1.20 or later"),
                "{message}"
            );
            assert!(
                message.contains(
                    "add options to its ignore_startup_parameters and set the role's timezone \
                     to UTC"
                ),
                "{message}"
            );
            let says_pooler = message.find("set pooler = \"transaction\"");
            if pooler == "none" {
                // First, before the two fixes.
                let at = says_pooler.expect("with pooler = \"none\", it says to set it first");
                assert!(at < message.find("upgrade PgBouncer").unwrap(), "{message}");
            } else {
                assert_eq!(says_pooler, None, "{message}");
            }
        }
        // Any other refusal at login stays the driver's error.
        let port = server_answering(error_response("FATAL", "28000", "no such user: app")).await;
        let connector = Connector::new(connection(&tcp_file(port, "transaction"))).unwrap();
        assert!(matches!(connector.open().await, Err(Error::Connect(_))));
    }

    // covers: R-0696
    #[test]
    fn every_connection_sets_tcp_keepalives_of_about_a_minute() {
        let c = connection("[database]\nhost = \"db.internal\"\nuser = \"app\"\nname = \"app\"\n");
        let config = driver_config(&c, &c.hosts[0], SslMode::Disable);
        assert!(config.get_keepalives());
        assert_eq!(config.get_keepalives_idle(), Duration::from_secs(20));
        assert_eq!(
            config.get_keepalives_interval(),
            Some(Duration::from_secs(10))
        );
        assert_eq!(config.get_keepalives_retries(), Some(4));
        let total = KEEPALIVE_IDLE + KEEPALIVE_INTERVAL * KEEPALIVE_RETRIES;
        assert_eq!(total, Duration::from_secs(60), "about a minute");
        // With data outstanding, keepalives stop: the user timeout bounds it.
        assert_eq!(
            config.get_tcp_user_timeout(),
            Some(&Duration::from_secs(60))
        );
        // A cancel request's socket gets the same (check 4's S14-27).
        let mut cancel = tokio_postgres::Config::new();
        tcp_settings(&mut cancel);
        assert!(cancel.get_keepalives());
        assert_eq!(cancel.get_keepalives_idle(), KEEPALIVE_IDLE);
        assert_eq!(cancel.get_keepalives_interval(), Some(KEEPALIVE_INTERVAL));
        assert_eq!(cancel.get_keepalives_retries(), Some(KEEPALIVE_RETRIES));
        assert_eq!(cancel.get_tcp_user_timeout(), Some(&TCP_USER_TIMEOUT));
    }

    // covers: R-0697
    #[tokio::test]
    async fn the_connection_task_keeps_the_fatal_that_closed_it() {
        // Logged in, then, while idle, a recovery conflict's FATAL, as a hot
        // standby's replay sends it, and the socket closes.
        let mut reply = b"R\0\0\0\x08\0\0\0\0S".to_vec();
        let param = "server_version\x0017.2\0";
        reply.extend((param.len() as u32 + 4).to_be_bytes());
        reply.extend(param.as_bytes());
        reply.extend(b"K\0\0\0\x0c\0\0\0\x01\0\0\0\x02Z\0\0\0\x05I");
        reply.extend(error_response(
            "FATAL",
            "40001",
            "terminating connection due to conflict with recovery",
        ));
        let port = server_answering(reply).await;
        let connector = Connector::new(connection(&tcp_file(port, "none"))).unwrap();
        let mut link = connector.open().await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), &mut link.task)
            .await
            .unwrap()
            .unwrap();
        assert!(link.client.is_closed());
        let kept = link.watch.closed_by.get().expect("the task kept the error");
        let db = kept.as_db_error().expect("the server's error");
        assert_eq!(db.code().code(), "40001");
        assert_eq!(
            db.parsed_severity(),
            Some(tokio_postgres::error::Severity::Fatal)
        );
        // A connection still open keeps nothing.
        let port = server_reporting("17.2").await;
        let connector = Connector::new(connection(&tcp_file(port, "none"))).unwrap();
        let link = connector.open().await.unwrap();
        assert!(link.watch.closed_by.get().is_none());
    }

    /// How a fake server answers each client.
    #[derive(Clone, Copy)]
    enum Answer {
        /// Refuses the login with a `FATAL` of this SQLSTATE.
        Refuse(&'static str),
        /// Logs it in and answers `SHOW transaction_read_only` with this.
        ReadOnly(&'static str),
    }

    /// Serves every client of `listener` as `answer` says, until the test
    /// ends.
    fn serve(listener: tokio::net::TcpListener, answer: Answer) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let len = socket.read_u32().await.unwrap();
                    let mut startup = vec![0; len as usize - 4];
                    socket.read_exact(&mut startup).await.unwrap();
                    let read_only = match answer {
                        Answer::Refuse(code) => {
                            let refusal = error_response("FATAL", code, "refused here");
                            let _ = socket.write_all(&refusal).await;
                            return;
                        }
                        Answer::ReadOnly(value) => value,
                    };
                    let mut reply = b"R\0\0\0\x08\0\0\0\0S".to_vec();
                    let param = "server_version\x0017.2\0";
                    reply.extend((param.len() as u32 + 4).to_be_bytes());
                    reply.extend(param.as_bytes());
                    reply.extend(b"K\0\0\0\x0c\0\0\0\x01\0\0\0\x02Z\0\0\0\x05I");
                    socket.write_all(&reply).await.unwrap();
                    loop {
                        let Ok(kind) = socket.read_u8().await else {
                            return;
                        };
                        let Ok(len) = socket.read_u32().await else {
                            return;
                        };
                        let mut body = vec![0; len as usize - 4];
                        if socket.read_exact(&mut body).await.is_err() || kind == b'X' {
                            return;
                        }
                        if kind != b'Q' {
                            continue;
                        }
                        // RowDescription of one text column, its DataRow,
                        // CommandComplete, ReadyForQuery.
                        let mut field = b"transaction_read_only\0".to_vec();
                        field.extend(0_u32.to_be_bytes());
                        field.extend(0_i16.to_be_bytes());
                        field.extend(25_u32.to_be_bytes());
                        field.extend((-1_i16).to_be_bytes());
                        field.extend((-1_i32).to_be_bytes());
                        field.extend(0_i16.to_be_bytes());
                        let mut out = vec![b'T'];
                        out.extend((field.len() as u32 + 6).to_be_bytes());
                        out.extend(1_i16.to_be_bytes());
                        out.extend(field);
                        out.push(b'D');
                        out.extend((read_only.len() as u32 + 10).to_be_bytes());
                        out.extend(1_i16.to_be_bytes());
                        out.extend((read_only.len() as u32).to_be_bytes());
                        out.extend(read_only.as_bytes());
                        out.extend(b"C\0\0\0\x09SHOW\0Z\0\0\0\x05I");
                        if socket.write_all(&out).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
    }

    /// Fake servers on `[::1]` and `127.0.0.1` at one port: `first` on the
    /// address `localhost` resolves to first, `second` on the other. The
    /// port and both addresses in `localhost`'s order, or `None` where the
    /// runner has no IPv6 loopback, or `localhost` doesn't resolve to both.
    async fn localhost_pair(
        first: Answer,
        second: Answer,
    ) -> Option<(u16, std::net::SocketAddr, std::net::SocketAddr)> {
        use tokio::net::TcpListener;
        for _ in 0..20 {
            let Ok(v6) = TcpListener::bind("[::1]:0").await else {
                eprintln!("skipped: this runner has no IPv6 loopback, [::1]");
                return None;
            };
            let port = v6.local_addr().unwrap().port();
            let Ok(v4) = TcpListener::bind(("127.0.0.1", port)).await else {
                continue;
            };
            let addrs: Vec<_> = tokio::net::lookup_host(("localhost", port))
                .await
                .unwrap()
                .collect();
            let (Some(a), Some(b)) = (
                addrs.iter().position(|a| a.is_ipv6()),
                addrs.iter().position(|a| a.is_ipv4()),
            ) else {
                eprintln!(
                    "skipped: localhost resolves to {addrs:?} here, not to ::1 and 127.0.0.1"
                );
                return None;
            };
            let (v6_answer, v4_answer) = if a < b {
                (first, second)
            } else {
                (second, first)
            };
            serve(v6, v6_answer);
            serve(v4, v4_answer);
            let (one, two) = (addrs[a.min(b)], addrs[a.max(b)]);
            return Some((port, one, two));
        }
        panic!("no port free on both loopback addresses");
    }

    fn localhost_file(port: u16, attrs: &str) -> String {
        format!(
            "[database]\nhost = \"localhost\"\nport = {port}\nuser = \"app\"\nname = \
             \"app\"\nsslmode = \"disable\"\ntarget_session_attrs = \"{attrs}\"\n"
        )
    }

    fn peer_tcp(link: &Link) -> std::net::SocketAddr {
        match link.peer.addr {
            PeerAddr::Tcp(addr) => addr,
            PeerAddr::Unix(_) => panic!("a TCP host"),
        }
    }

    // Check 4's S14-25: each address of a host's name gets the socket, the
    // login and the target_session_attrs check, as the driver's connect
    // did, moving on when any fails.
    // covers: R-1277, R-0642
    #[tokio::test]
    async fn a_name_s_next_address_is_tried_when_the_login_or_the_check_fails() {
        // The first address refuses the login, as a pg_hba.conf line would.
        let Some((port, _, second)) =
            localhost_pair(Answer::Refuse("28000"), Answer::ReadOnly("off")).await
        else {
            return;
        };
        let connector = Connector::new(connection(&localhost_file(port, "any"))).unwrap();
        let link = connector.open().await.expect("opens on the second address");
        assert_eq!(peer_tcp(&link), second);
        // The first is read-only, and the pool wants read-write.
        let Some((port, _, second)) =
            localhost_pair(Answer::ReadOnly("on"), Answer::ReadOnly("off")).await
        else {
            return;
        };
        let connector = Connector::new(connection(&localhost_file(port, "read-write"))).unwrap();
        let link = connector
            .open()
            .await
            .expect("opens on the read-write address");
        assert_eq!(peer_tcp(&link), second);
        // And the other way round, for read-only.
        let Some((port, _, second)) =
            localhost_pair(Answer::ReadOnly("off"), Answer::ReadOnly("on")).await
        else {
            return;
        };
        let connector = Connector::new(connection(&localhost_file(port, "read-only"))).unwrap();
        let link = connector
            .open()
            .await
            .expect("opens on the read-only address");
        assert_eq!(peer_tcp(&link), second);
    }

    // covers: R-1277, R-0653
    #[tokio::test]
    async fn when_every_address_fails_the_error_says_what_each_failed_with() {
        let Some((port, first, second)) =
            localhost_pair(Answer::ReadOnly("on"), Answer::ReadOnly("on")).await
        else {
            return;
        };
        let c = connection(&localhost_file(port, "read-write"));
        let host = c.hosts[0].to_string();
        let Err(e @ Error::Connect(_)) = Connector::new(c).unwrap().open().await else {
            panic!("neither address allows writes");
        };
        assert_eq!(
            e.to_string(),
            format!(
                "connecting failed: error connecting to server: each address {host} resolves \
                 to failed: {first}: database does not allow writes; {second}: database does \
                 not allow writes"
            )
        );
        // The last one's error from the server is kept as it is, as the
        // driver's connect kept it, so its SQLSTATE still says "too many
        // clients" to the pool.
        let Some((port, _, _)) =
            localhost_pair(Answer::Refuse("28000"), Answer::Refuse("53300")).await
        else {
            return;
        };
        let e = Connector::new(connection(&localhost_file(port, "any")))
            .unwrap()
            .open()
            .await
            .err()
            .expect("both refuse");
        assert!(crate::pool::too_many_clients(&e), "{e}");
    }

    // Check 4's S14-28: a failure to connect reads as the driver's own
    // connect error did before fix 3.
    // covers: R-1277
    #[tokio::test]
    async fn a_session_attrs_refusal_and_a_closed_port_read_as_connect_errors() {
        for (attrs, server, refusal) in [
            ("read-write", "on", "database does not allow writes"),
            ("read-only", "off", "database is not read only"),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            serve(listener, Answer::ReadOnly(server));
            let file = format!(
                "{}target_session_attrs = \"{attrs}\"\n",
                tcp_file(port, "none")
            );
            let e = Connector::new(connection(&file))
                .unwrap()
                .open()
                .await
                .err()
                .expect("refused");
            assert_eq!(
                e.to_string(),
                format!("connecting failed: error connecting to server: {refusal}")
            );
        }
        let port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let e = Connector::new(connection(&tcp_file(port, "none")))
            .unwrap()
            .open()
            .await
            .err()
            .expect("nothing listens");
        assert!(
            e.to_string()
                .starts_with("connecting failed: error connecting to server: "),
            "{e}"
        );
    }

    // Check 4's S14-26: a replacement waiting on the old connection's close
    // waits the pool's whole wait_timeout, also past 60 s.
    // covers: R-0981
    #[test]
    fn the_close_wait_is_the_longer_of_wait_timeout_and_a_minute() {
        let c = connection(
            "[database]\nhost = \"db\"\nuser = \"app\"\nname = \"app\"\nsslmode = \"disable\"\n",
        );
        let long = Connector::new(c.clone())
            .unwrap()
            .waiting_up_to(Duration::from_secs(90));
        assert_eq!(long.close_limit, Duration::from_secs(90));
        let short = Connector::new(c)
            .unwrap()
            .waiting_up_to(Duration::from_millis(50));
        assert_eq!(short.close_limit, CLOSE_LIMIT);
    }
}
