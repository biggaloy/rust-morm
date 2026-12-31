//! Test helper: reaches the Postgres server a test run targets.
//!
//! The target comes from the environment:
//!
//! - `MORM_TEST_TRANSPORT`: `tcp` (default), `unix` or `pgbouncer`.
//! - `MORM_TEST_DSN`: connect to this server, as a libpq keyword string.
//! - `MORM_TEST_PG_BIN`: with no `MORM_TEST_DSN`, start a throwaway server from
//!   the `initdb` and `pg_ctl` in this directory, or else from `PATH`. Setting it
//!   to each install in turn runs the tests on each version.
//! - `MORM_TEST_PG_MAJOR`: the major version the server must be.
//! - `MORM_TEST_TCP` and `MORM_TEST_SOCKET`: with `MORM_TEST_DSN`, the same
//!   server over TCP, as `host:port`, and over its Unix socket, as
//!   `directory:port`, for step 10's tests, which reach it both ways.
//! - `MORM_TEST_SECOND_SOCKET`: with `MORM_TEST_DSN`, a second server of the
//!   same version, by its Unix socket, as `directory:port`. With no
//!   `MORM_TEST_DSN`, step 10's tests start one as they start the first.
//! - `MORM_TEST_SPACE_LOCALE`: with `MORM_TEST_DSN`, the name of a locale the
//!   server finds, built by `.github/scripts/space_locale.sh`, for step 10's
//!   `search_path` test. With no `MORM_TEST_DSN`, that test builds one and
//!   starts a server that finds it.
//! - `MORM_TEST_RESTART`: with `MORM_TEST_DSN`, a shell command that restarts
//!   the target server, for step 11's end-to-end check and step 12's lost
//!   hold check. With no `MORM_TEST_DSN`, those tests restart the local
//!   server with `pg_ctl`. Every workflow that runs these tests against a
//!   service container sets it (ci.yml, nightly.yml, release.yml).
//! - The `de_DE.UTF-8` locale, where the server runs, for step 29's catalog
//!   reader test, which sets `lc_monetary` to it. Build it with
//!   `localedef --no-archive -i de_DE -f UTF-8 de_DE.UTF-8`; ci.yml,
//!   nightly.yml and release.yml build it in the server's container. With no
//!   `MORM_TEST_DSN`, the throwaway server needs it on this host.
//!
//! A server that can't be reached fails the test. Nothing is skipped.

pub mod bases;
pub mod binary;
pub mod contracts;
pub mod groups;
pub mod models;
pub mod scene;
pub mod session;

use std::env;
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use tokio_postgres::{Client, NoTls, SimpleQueryMessage};

/// How a test reaches the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Tcp,
    Unix,
    PgBouncer,
}

/// The server this test run targets.
#[derive(Debug)]
pub struct Target {
    pub transport: Transport,
    pub major: Option<u32>,
    pub dsn: String,
}

/// A server this process started, stopped when the process exits.
struct LocalServer {
    pg_ctl: PathBuf,
    dir: PathBuf,
}

/// One server, reached both over TCP and over its Unix socket.
#[derive(Debug)]
pub struct Endpoints {
    /// The TCP host and port.
    pub tcp: (String, u16),
    /// The socket directory and port.
    pub socket: (PathBuf, u16),
    /// The user the tests log in as.
    pub user: String,
}

static TARGET: OnceLock<Target> = OnceLock::new();
static LOCAL: Mutex<Vec<LocalServer>> = Mutex::new(Vec::new());
static FIRST: OnceLock<(PathBuf, u16)> = OnceLock::new();
static ENDPOINTS: OnceLock<Endpoints> = OnceLock::new();
static SECOND: OnceLock<(PathBuf, u16)> = OnceLock::new();

/// The target server over TCP and over its socket, for step 10's tests.
pub fn endpoints() -> &'static Endpoints {
    ENDPOINTS.get_or_init(|| {
        let target = target();
        let user = target
            .dsn
            .split_whitespace()
            .find_map(|kv| kv.strip_prefix("user="))
            .expect("the DSN names a user")
            .to_owned();
        let (tcp, socket) = match (env::var("MORM_TEST_TCP"), env::var("MORM_TEST_SOCKET")) {
            (Ok(tcp), Ok(socket)) => {
                let (host, port) = tcp.rsplit_once(':').expect("MORM_TEST_TCP is host:port");
                let (dir, sport) = socket
                    .rsplit_once(':')
                    .expect("MORM_TEST_SOCKET is directory:port");
                (
                    (host.to_owned(), port.parse().expect("a port")),
                    (PathBuf::from(dir), sport.parse().expect("a port")),
                )
            }
            _ => {
                let (dir, port) = FIRST.get().cloned().expect(
                    "with MORM_TEST_DSN, step 10's tests need MORM_TEST_TCP and MORM_TEST_SOCKET",
                );
                (("127.0.0.1".to_owned(), port), (dir, port))
            }
        };
        Endpoints { tcp, socket, user }
    })
}

/// A second server of the same version, by its socket directory and port.
pub fn second_socket() -> &'static (PathBuf, u16) {
    SECOND.get_or_init(|| match env::var("MORM_TEST_SECOND_SOCKET") {
        Ok(socket) => {
            let (dir, port) = socket
                .rsplit_once(':')
                .expect("MORM_TEST_SECOND_SOCKET is directory:port");
            (PathBuf::from(dir), port.parse().expect("a port"))
        }
        Err(_) => {
            assert!(
                env::var("MORM_TEST_DSN").is_err(),
                "with MORM_TEST_DSN, step 10's tests need MORM_TEST_SECOND_SOCKET"
            );
            start_server("second")
        }
    })
}

/// Restarts the target server, for step 11's end-to-end check, waiting until
/// it's back: with `MORM_TEST_DSN`, by running the shell command
/// `MORM_TEST_RESTART` holds, as ci.yml sets it to restart the service
/// container; with no `MORM_TEST_DSN`, the local server, with a fast
/// shutdown, which ends every session with an admin shutdown error.
pub fn restart_server() {
    match env::var("MORM_TEST_RESTART") {
        Ok(command) => run(Command::new("sh").arg("-c").arg(command)),
        Err(_) => {
            assert!(
                env::var("MORM_TEST_DSN").is_err(),
                "with MORM_TEST_DSN, steps 11's and 12's restart tests need MORM_TEST_RESTART: \
                 a shell command that restarts the server"
            );
            target();
            let (dir, _) = FIRST.get().expect("the first server is local");
            let bin = env::var_os("MORM_TEST_PG_BIN").map(PathBuf::from);
            let pg_ctl = bin
                .as_deref()
                .map_or("pg_ctl".into(), |dir| dir.join("pg_ctl"));
            // The server's own options come back from postmaster.opts.
            run(Command::new(pg_ctl)
                .args(["restart", "-w", "-m", "fast", "-D"])
                .arg(dir.join("data"))
                .arg("-l")
                .arg(dir.join("postgres.log")));
        }
    }
}

/// A server that knows a locale whose `isspace()` counts bytes `0x85` and
/// `0xA0` as spaces, which `.github/scripts/space_locale.sh` builds, for step
/// 10's `search_path` test.
#[derive(Debug)]
pub struct SpaceLocale {
    /// The server's socket directory and port.
    pub socket: (PathBuf, u16),
    /// The locale's name, for `CREATE DATABASE ... LOCALE`.
    pub locale: String,
}

static SPACE_LOCALE: OnceLock<SpaceLocale> = OnceLock::new();

/// The server and locale for step 10's `search_path` test: with
/// `MORM_TEST_DSN`, the target server, reached by its socket, and the locale
/// `MORM_TEST_SPACE_LOCALE` names, which must be installed where the server
/// finds it (ci.yml builds it in the service container); with no
/// `MORM_TEST_DSN`, a server started with the locale built for it, under
/// `LOCPATH`.
pub fn space_locale() -> &'static SpaceLocale {
    SPACE_LOCALE.get_or_init(|| match env::var("MORM_TEST_SPACE_LOCALE") {
        Ok(locale) => SpaceLocale {
            socket: endpoints().socket.clone(),
            locale,
        },
        Err(_) => {
            assert!(
                env::var("MORM_TEST_DSN").is_err(),
                "with MORM_TEST_DSN, step 10's tests need MORM_TEST_SPACE_LOCALE: the name \
                 of a locale built by .github/scripts/space_locale.sh where the server finds it"
            );
            let locale = "morm_space.ISO-8859-1";
            // In the server's own directory, deleted with it when the
            // process exits.
            let locales = server_dir("space").join("locale");
            let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../.github/scripts/space_locale.sh");
            run(Command::new("sh").arg(script).arg(locales.join(locale)));
            let socket = start_server_with("space", Some(&locales));
            SpaceLocale {
                socket,
                locale: locale.to_owned(),
            }
        }
    })
}

/// The target for this run, starting a local server on first use if needed.
pub fn target() -> &'static Target {
    TARGET.get_or_init(|| {
        let transport = match env::var("MORM_TEST_TRANSPORT").as_deref() {
            Err(_) | Ok("tcp") => Transport::Tcp,
            Ok("unix") => Transport::Unix,
            Ok("pgbouncer") => Transport::PgBouncer,
            Ok(other) => panic!("MORM_TEST_TRANSPORT: unknown transport {other:?}"),
        };
        let major = env::var("MORM_TEST_PG_MAJOR")
            .ok()
            .map(|m| m.parse().expect("MORM_TEST_PG_MAJOR must be a number"));
        let dsn = env::var("MORM_TEST_DSN").unwrap_or_else(|_| start_local(transport));
        Target {
            transport,
            major,
            dsn,
        }
    })
}

/// The target server's log so far, for tests that count what it logged,
/// such as connection attempts or the statements a session sent: with
/// `MORM_TEST_DSN`, the output of the shell command `MORM_TEST_LOG`, which
/// ci.yml sets to the service container's `docker logs`; with no
/// `MORM_TEST_DSN`, the local server's log file.
pub fn server_log() -> String {
    match env::var("MORM_TEST_LOG") {
        Ok(command) => {
            let out = Command::new("sh")
                .args(["-c", &command])
                .output()
                .unwrap_or_else(|e| panic!("MORM_TEST_LOG: can't run {command:?}: {e}"));
            assert!(out.status.success(), "MORM_TEST_LOG: {command:?} failed");
            let mut log = String::from_utf8_lossy(&out.stdout).into_owned();
            log.push_str(&String::from_utf8_lossy(&out.stderr));
            log
        }
        Err(_) => {
            assert!(
                env::var("MORM_TEST_DSN").is_err(),
                "with MORM_TEST_DSN, the tests that read the server's log need MORM_TEST_LOG: \
                 a shell command that prints it"
            );
            target();
            let (dir, _) = FIRST.get().expect("the local server");
            fs::read_to_string(dir.join("postgres.log")).unwrap_or_default()
        }
    }
}

/// Turns on the target server's `log_connections`, for every connection
/// opened from now on, so [`server_log`] holds each attempt.
pub async fn log_connections() {
    let admin = connect().await;
    simple_rows(&admin, "ALTER SYSTEM SET log_connections = on").await;
    simple_rows(&admin, "SELECT pg_reload_conf()").await;
    // The postmaster rereads its config asynchronously.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// Connects to the target.
pub async fn connect() -> Client {
    connect_to(&target().dsn).await
}

/// Connects to a server by its libpq keyword string.
pub async fn connect_to(dsn: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(dsn, NoTls)
        .await
        .unwrap_or_else(|e| panic!("can't connect to the test server: {e}"));
    tokio::spawn(connection);
    client
}

/// The rows of a statement, over the simple protocol that PgBouncer's admin
/// console and transaction mode both accept.
pub async fn simple_rows(client: &Client, sql: &str) -> Vec<tokio_postgres::SimpleQueryRow> {
    client
        .simple_query(sql)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
        .into_iter()
        .filter_map(|message| match message {
            SimpleQueryMessage::Row(row) => Some(row),
            _ => None,
        })
        .collect()
}

/// Fails unless `client` really is on the version and transport this run targets.
pub async fn assert_on_target(client: &Client) {
    let target = target();
    if let Some(major) = target.major {
        let rows = simple_rows(client, "show server_version_num").await;
        let version: u32 = rows[0].get(0).unwrap().parse().unwrap();
        assert_eq!(version / 10_000, major, "wrong Postgres version");
    }
    if target.transport != Transport::PgBouncer {
        let rows = simple_rows(client, "select inet_server_addr() is null").await;
        let on_socket = rows[0].get(0) == Some("t");
        assert_eq!(
            on_socket,
            target.transport == Transport::Unix,
            "connected over the wrong transport"
        );
    }
}

fn start_local(transport: Transport) -> String {
    assert!(
        transport != Transport::PgBouncer,
        "the pgbouncer transport needs MORM_TEST_DSN"
    );
    let (dir, port) = start_server("first");
    FIRST
        .set((dir.clone(), port))
        .expect("the first server is started once");
    let host = match transport {
        Transport::Unix => dir.display().to_string(),
        _ => "127.0.0.1".to_owned(),
    };
    format!("host={host} port={port} user=morm dbname=postgres")
}

/// Starts a throwaway server, stopped and deleted when the process exits,
/// listening on 127.0.0.1 and on a socket in its directory.
fn start_server(name: &str) -> (PathBuf, u16) {
    start_server_with(name, None)
}

/// The directory of the local server `name`.
fn server_dir(name: &str) -> PathBuf {
    env::temp_dir().join(format!("morm-test-{}-{name}", std::process::id()))
}

/// Starts a throwaway server as `start_server` does, finding locales under
/// `locpath` too when given.
fn start_server_with(name: &str, locpath: Option<&std::path::Path>) -> (PathBuf, u16) {
    let bin = env::var_os("MORM_TEST_PG_BIN").map(PathBuf::from);
    let tool = |name: &str| bin.as_deref().map_or(name.into(), |dir| dir.join(name));
    let dir = server_dir(name);
    fs::create_dir_all(&dir).unwrap();
    let data = dir.join("data");
    let log = dir.join("postgres.log");
    let port = free_port();

    run(Command::new(tool("initdb"))
        .args(["--auth=trust", "--username=morm", "--encoding=UTF8", "-D"])
        .arg(&data));
    let mut pg_ctl = Command::new(tool("pg_ctl"));
    if let Some(locpath) = locpath {
        pg_ctl.env("LOCPATH", locpath);
    }
    run(pg_ctl
        .args(["start", "-w", "-D"])
        .arg(&data)
        .arg("-l")
        .arg(&log)
        .arg("-o")
        .arg(format!(
            "-p {port} -k {} -c listen_addresses=127.0.0.1 -c fsync=off",
            dir.display()
        )));

    let server = LocalServer {
        pg_ctl: tool("pg_ctl"),
        dir: dir.clone(),
    };
    let mut local = LOCAL.lock().unwrap();
    if local.is_empty() {
        assert_eq!(atexit(stop_local), 0, "can't register atexit");
    }
    local.push(server);
    (dir, port)
}

unsafe extern "C" {
    safe fn atexit(callback: extern "C" fn()) -> std::ffi::c_int;
}

extern "C" fn stop_local() {
    let servers = match LOCAL.lock() {
        Ok(mut local) => std::mem::take(&mut *local),
        Err(_) => return,
    };
    for server in servers {
        let _ = Command::new(&server.pg_ctl)
            .args(["stop", "-w", "-m", "immediate", "-D"])
            .arg(server.dir.join("data"))
            .output();
        if std::env::var_os("KEEPLOG").is_some() { let _ = fs::copy(server.dir.join("postgres.log"), std::env::var("KEEPLOG").unwrap()); } let _ = fs::remove_dir_all(&server.dir);
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.local_addr().unwrap().port()
}

fn run(command: &mut Command) {
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("can't run {command:?}: {e}"));
    assert!(
        output.status.success(),
        "{command:?} failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
