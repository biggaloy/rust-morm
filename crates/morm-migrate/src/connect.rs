//! Opening the engine's connections from a resolved [`Connection`]: over a
//! Unix socket, TCP or TLS, one host at a time, each with its own driver
//! config and `sslmode`, as `morm`'s own connections open (R-1277). TLS is
//! always built in (R-1286), so `sslmode`'s default, `require`, works for
//! every TCP connection the engine opens; a Unix socket never negotiates it.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use morm_core::config::{Connection, Host, HostKind, Pooler, SslMode, TargetSessionAttrs};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::task::JoinHandle;
use tokio_postgres::{Client, NoTls};

use crate::error::{Error, Result};
use crate::tls::Tls;

/// The README notice every TLS refusal names.
const NOTICE: &str = "the README notice on sslmode";

/// The oldest server the engine connects to, as `server_version_num`:
/// Postgres 15 (R-0004).
const MIN_VERSION_NUM: u32 = 150_000;

/// TCP keepalives, as `morm`'s connections have them: a server or network
/// that has gone away is noticed within about a minute.
const KEEPALIVE_IDLE: Duration = Duration::from_secs(20);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEPALIVE_RETRIES: u32 = 4;
const TCP_USER_TIMEOUT: Duration = Duration::from_secs(60);

/// What opening needs, checked once before the first connection: the
/// connection's settings and, for a TCP host whose `sslmode` asks for TLS,
/// the TLS connector, built only then.
pub struct Connector {
    connection: Connection,
    tls: Option<Tls>,
}

impl std::fmt::Debug for Connector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connector")
            .field("connection", &self.connection)
            .field("tls", &self.tls.is_some())
            .finish()
    }
}

/// One open connection: its client, and the task that drives its socket.
pub struct Session {
    client: Client,
    task: JoinHandle<()>,
    tls: bool,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("tls", &self.tls).finish()
    }
}

impl Session {
    /// The driver's client.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// The driver's client, to start a transaction on.
    pub fn client_mut(&mut self) -> &mut Client {
        &mut self.client
    }

    /// Whether it was opened with TLS.
    pub fn tls(&self) -> bool {
        self.tls
    }

    /// Closes the connection and waits until its socket has closed, so the
    /// server has ended the session by the time this returns.
    pub async fn close(self) {
        let Session { client, task, .. } = self;
        drop(client);
        let _ = task.await;
    }
}

impl Connector {
    /// Checks `connection` before any connection opens: the values a
    /// connection can't open without, and the certificates its `sslmode`
    /// names, loaded only when a TCP host asks for TLS (R-0048, R-1286).
    pub fn new(connection: Connection) -> Result<Connector> {
        connection.check_required()?;
        let tcp = connection.hosts.iter().any(|h| !h.is_socket());
        let tls = if tcp && connection.sslmode != SslMode::Disable {
            Some(Tls::new(&connection)?)
        } else {
            None
        };
        Ok(Connector { connection, tls })
    }

    /// The connection's settings.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Opens one connection, trying each host in order, and returns the
    /// first that answers and meets `target_session_attrs`, or the last
    /// host's error.
    pub async fn open(&self) -> Result<Session> {
        let mut last = None;
        for host in &self.connection.hosts {
            match self.open_host(host).await {
                Ok(session) => return Ok(session),
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("a connection has at least one host"))
    }

    async fn open_host(&self, host: &Host) -> Result<Session> {
        let c = &self.connection;
        let mode = c.sslmode_for(host);
        let config = driver_config(c, host, mode);
        let open = async {
            let (client, version, task, tls) = async {
                if mode != SslMode::Disable
                    && let Some(tls) = &self.tls
                {
                    let (client, connection) = config.connect(tls.maker()).await?;
                    let version = connection.parameter("server_version").and_then(version_num);
                    let task = tokio::spawn(drive(connection));
                    return Ok::<_, tokio_postgres::Error>((client, version, task, true));
                }
                let (client, connection) = config.connect(NoTls).await?;
                let version = connection.parameter("server_version").and_then(version_num);
                let task = tokio::spawn(drive(connection));
                Ok((client, version, task, false))
            }
            .await?;
            if let Some(version_num) = version
                && version_num < MIN_VERSION_NUM
            {
                return Ok(Err(Error::ServerTooOld { version_num }));
            }
            if c.pooler == Pooler::None && !c.search_path.is_ascii() {
                // Before anything else runs on the connection, as a bound
                // parameter, so it never becomes SQL (R-0109).
                client
                    .query_typed(
                        "SELECT pg_catalog.set_config('search_path', $1, false)",
                        &[(&c.search_path, tokio_postgres::types::Type::TEXT)],
                    )
                    .await?;
            }
            Ok::<_, tokio_postgres::Error>(Ok(Session { client, task, tls }))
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
            Ok(Err(e)) => Err(Error::Connect(Box::new(e))),
            Err(_) => Err(Error::Connect(Box::new(
                driver_error(format!(
                    "opening a connection to {host} took longer than connect_timeout, {:?}",
                    c.connect_timeout
                ))
                .await,
            ))),
        }
    }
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
        .connect_timeout(c.connect_timeout)
        .keepalives(true)
        .keepalives_idle(KEEPALIVE_IDLE)
        .keepalives_interval(KEEPALIVE_INTERVAL)
        .keepalives_retries(KEEPALIVE_RETRIES)
        .tcp_user_timeout(TCP_USER_TIMEOUT)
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

/// Drives a connection's socket until it closes. A server notice is
/// dropped: the engine reads nothing from them.
async fn drive<S, T>(connection: tokio_postgres::Connection<S, T>)
where
    S: AsyncRead + AsyncWrite + Unpin,
    T: AsyncRead + AsyncWrite + Unpin,
{
    let _ = connection.await;
}

/// `server_version_num` from the `server_version` a server reports at
/// login, as `morm`'s connections read it.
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

/// The `options` startup parameter: `TimeZone=UTC` always (R-1205), and an
/// ASCII `search_path` straight to Postgres, escaped (R-0109).
fn options(c: &Connection) -> String {
    let mut options = String::from("-c TimeZone=UTC");
    if c.pooler == Pooler::None && c.search_path.is_ascii() {
        options.push_str(" -c search_path=");
        for ch in c.search_path.chars() {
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
/// message comes back through a stream, in memory, that fails with it.
async fn driver_error(message: String) -> tokio_postgres::Error {
    let stream = Failing(Some(io::Error::other(message)));
    let mut config = tokio_postgres::Config::new();
    config
        .user("morm")
        .ssl_mode(tokio_postgres::config::SslMode::Disable);
    match config.connect_raw(stream, NoTls).await {
        Err(e) => e,
        Ok(_) => unreachable!("a stream that fails every write can't open"),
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
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.fail()
    }
}

impl AsyncWrite for Failing {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.fail()
    }

    fn poll_flush(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.fail()
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.fail()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_as_server_version_num() {
        assert_eq!(version_num("18.6"), Some(180_006));
        assert_eq!(version_num("17.2 (Debian 17.2-1.pgdg120+1)"), Some(170_002));
        assert_eq!(version_num("9.6.24"), Some(90_624));
        assert_eq!(version_num("x"), None);
    }

    // covers: R-1286
    #[test]
    fn a_tcp_host_with_sslmode_set_nowhere_gets_the_tls_connector() {
        // No `tls` feature to turn on, and no refusal for want of one: the
        // URL's sslmode is unset, so it's require, and the connector loads.
        let tcp =
            Connection::from_url("postgres://u@db.example:5432/d", "MORM_SCRATCH_URL").unwrap();
        assert_eq!(tcp.sslmode, SslMode::Require);
        assert!(Connector::new(tcp).unwrap().tls.is_some());
        // A socket host never loads it, whatever sslmode says.
        let socket = Connection::from_url(
            "postgres://u@%2Frun%2Fpostgresql:5432/d?sslmode=verify-full",
            "MORM_SCRATCH_URL",
        )
        .unwrap();
        assert!(Connector::new(socket).unwrap().tls.is_none());
        let off = Connection::from_url(
            "postgres://u@db.example/d?sslmode=disable",
            "MORM_SCRATCH_URL",
        )
        .unwrap();
        assert!(Connector::new(off).unwrap().tls.is_none());
    }
}
