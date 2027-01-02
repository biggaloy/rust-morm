//! Step 10 on a real server: an app connects from `morm.toml` alone and from
//! environment variables alone, over TCP, a Unix socket and TLS, and every
//! invalid config fails naming the setting (the end-to-end check, T-0298,
//! T-0322, T-0323).
//!
//! These tests set process environment variables, `MORM_CONFIG` among them,
//! and turn the server's `ssl`, `TimeZone` and `default_transaction_read_only`
//! on and off, so each holds one lock for its whole run. ci.yml runs them
//! without morm's `tls` feature and again with it.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use morm::{Db, Error};
use morm_core::warn::Capture;
use morm_tests::{Endpoints, connect, endpoints, second_socket, simple_rows, space_locale};
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// Every variable morm reads, cleared before each test.
const VARS: &[&str] = &[
    "MORM_CONFIG",
    "MORM_POOL",
    "DATABASE_URL",
    "MORM_DB_HOST",
    "MORM_DB_PORT",
    "MORM_DB_NAME",
    "MORM_DB_USER",
    "MORM_DB_PASSWORD",
    "MORM_DB_PASSWORD_FILE",
    "MORM_DB_SSLMODE",
    "MORM_DB_SSLROOTCERT",
    "MORM_DB_SSLCERT",
    "MORM_DB_SSLKEY",
    "MORM_DB_TARGET_SESSION_ATTRS",
    "MORM_DB_CONNECT_TIMEOUT",
    "MORM_DB_APPLICATION_NAME",
    "MORM_DB_SEARCH_PATH",
    "MORM_DB_POOLER",
    "MORM_MIGRATION_URL",
    "MORM_MIGRATION_USER",
    "MORM_MIGRATION_PASSWORD",
    "MORM_MIGRATION_PASSWORD_FILE",
    "MORM_SCRATCH_URL",
    "MORM_POOL_MIN",
    "MORM_POOL_MAX",
];

/// One test's hold on the process environment and the server's settings.
struct Scene {
    _serial: MutexGuard<'static, ()>,
    set: Vec<String>,
    dir: PathBuf,
}

async fn scene() -> Scene {
    let serial = SERIAL.lock().await;
    let dir = std::env::temp_dir().join(format!("morm-config-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene {
        _serial: serial,
        set: Vec::new(),
        dir,
    };
    for var in VARS {
        scene.unset(var);
    }
    scene
}

impl Scene {
    fn set(&mut self, name: &str, value: &str) {
        // SAFETY: every test in this binary holds SERIAL while it reads or
        // writes the environment, so nothing reads it meanwhile.
        unsafe { std::env::set_var(name, value) };
        self.set.push(name.to_owned());
    }

    fn unset(&mut self, name: &str) {
        // SAFETY: as in `set`.
        unsafe { std::env::remove_var(name) };
    }

    /// Writes `text` as the config file and points `MORM_CONFIG` at it.
    fn file(&mut self, text: &str) -> PathBuf {
        let path = self.dir.join("morm.toml");
        std::fs::write(&path, text).unwrap();
        self.set("MORM_CONFIG", path.to_str().unwrap());
        path
    }

    /// Writes `text` to a file in the scene's directory.
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        for name in std::mem::take(&mut self.set) {
            self.unset(&name);
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `[database]` reaching the server over TCP, with `extra` lines.
fn tcp(e: &Endpoints, extra: &str) -> String {
    format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"postgres\"\n{extra}",
        e.tcp.0, e.tcp.1, e.user
    )
}

/// `[database]` reaching the server over its socket, with `extra` lines.
fn socket(e: &Endpoints, extra: &str) -> String {
    format!(
        "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"postgres\"\n{extra}",
        e.socket.0.display(),
        e.socket.1,
        e.user
    )
}

async fn one(client: &Client, sql: &str) -> String {
    simple_rows(client, sql).await[0]
        .get(0)
        .unwrap_or("")
        .to_owned()
}

/// Whether `db`'s session uses TLS, by `pg_stat_ssl`.
async fn ssl(db: &Db) -> bool {
    morm_tests::session::one(
        db,
        "select ssl from pg_stat_ssl where pid = pg_backend_pid()",
    )
    .await
        == "t"
}

/// Whether `db`'s session came over a Unix socket.
async fn on_socket(db: &Db) -> bool {
    morm_tests::session::one(db, "select inet_server_addr() is null").await == "t"
}

/// The warnings `capture` took, apart from the pool's when it lowers `min` or
/// `max` to the connection budget or keeps 1 connection over it (step 11,
/// R-0650), which depend on this machine's cores and the pools already open in
/// the process.
fn config_warnings(capture: Capture) -> Vec<String> {
    capture
        .finish()
        .into_iter()
        .filter(|w| {
            !(w.starts_with("pool ")
                && (w.contains(" lowered to ")
                    || w.contains(" keeps 1 connection over the connection budget ")))
        })
        .collect()
}

fn config_message(result: morm::Result<Db>) -> String {
    match result {
        Err(Error::Config { message }) => message.into_owned(),
        Err(other) => panic!("expected Error::Config, got {other}"),
        Ok(_) => panic!("expected Error::Config, but it connected"),
    }
}

fn connect_message(result: morm::Result<Db>) -> String {
    match result {
        Err(e @ Error::Connect(_)) => e.to_string(),
        Err(other) => panic!("expected Error::Connect, got {other}"),
        Ok(_) => panic!("expected Error::Connect, but it connected"),
    }
}

// ---------------------------------------------------------------------------
// The server's settings.

/// The test CA's certificate, and the certificates and keys it signs, made
/// once per run, all PEM.
#[cfg_attr(
    not(feature = "tls"),
    expect(
        dead_code,
        reason = "only the TLS tests check a chain or send a certificate"
    )
)]
struct Certificates {
    ca: String,
    /// The server's, naming 127.0.0.1 alone.
    server: (String, String),
    /// A client's, for the role `CERT_USER`, its common name.
    client: (String, String),
}

/// The role a client certificate logs in as, under `cert` authentication.
const CERT_USER: &str = "morm_cert_user";

fn certificates() -> &'static Certificates {
    static CERTS: OnceLock<Certificates> = OnceLock::new();
    CERTS.get_or_init(|| {
        use rcgen::{
            BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer,
            KeyPair,
        };
        let ca_key = KeyPair::generate().unwrap();
        let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca.distinguished_name
            .push(DnType::CommonName, "morm test CA");
        let ca_cert = ca.self_signed(&ca_key).unwrap();
        let issuer = Issuer::new(ca, ca_key);
        let key = KeyPair::generate().unwrap();
        let mut server = CertificateParams::new(vec!["127.0.0.1".to_owned()]).unwrap();
        server
            .distinguished_name
            .push(DnType::CommonName, "morm test server");
        let cert = server.signed_by(&key, &issuer).unwrap();
        let client_key = KeyPair::generate().unwrap();
        let mut client = CertificateParams::new(Vec::<String>::new()).unwrap();
        client
            .distinguished_name
            .push(DnType::CommonName, CERT_USER);
        client.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let client_cert = client.signed_by(&client_key, &issuer).unwrap();
        Certificates {
            ca: ca_cert.pem(),
            server: (cert.pem(), key.serialize_pem()),
            client: (client_cert.pem(), client_key.serialize_pem()),
        }
    })
}

/// Writes `pem` into the server's data directory as `name`, through COPY TO
/// PROGRAM, so the server's own user owns it, readable by that user alone, as
/// Postgres requires of a key file. The server may be in a container.
async fn write_server_file(admin: &Client, name: &str, pem: &str) {
    let dir = one(admin, "show data_directory").await;
    let rows: Vec<String> = pem
        .lines()
        .map(|l| format!("'{}'", l.replace('\'', "''")))
        .collect();
    let sql = format!(
        "copy (select unnest(array[{}])) to program 'umask 077 && cat > \"{dir}/{name}\"'",
        rows.join(",")
    );
    simple_rows(admin, &sql).await;
}

/// Which server a setting is changed on.
#[derive(Clone, Copy)]
enum Server {
    Target,
    #[cfg_attr(
        not(feature = "tls"),
        expect(dead_code, reason = "only the TLS host-list test changes it")
    )]
    Second,
}

impl Server {
    async fn session(self) -> Client {
        match self {
            Server::Target => connect().await,
            Server::Second => {
                let (dir, port) = second_socket();
                let user = &endpoints().user;
                morm_tests::connect_to(&format!(
                    "host={} port={port} user={user} dbname=postgres",
                    dir.display()
                ))
                .await
            }
        }
    }
}

/// Sets a server setting with ALTER SYSTEM, and waits until a new session
/// sees it.
async fn system(server: Server, name: &str, value: &str) {
    let admin = server.session().await;
    simple_rows(&admin, &format!("alter system set {name} = '{value}'")).await;
    reload(server, name, |now| now.eq_ignore_ascii_case(value)).await;
}

/// Resets a server setting ALTER SYSTEM set, and waits until a new session
/// sees the value the server's own files give it, or its built-in default.
async fn reset(server: Server, name: &str) {
    let admin = server.session().await;
    simple_rows(&admin, &format!("alter system reset {name}")).await;
    let expected = one(
        &admin,
        &format!(
            "select coalesce(
               (select setting from pg_file_settings
                 where lower(name) = lower('{name}') and applied
                 order by seqno desc limit 1),
               (select boot_val from pg_settings where lower(name) = lower('{name}')))"
        ),
    )
    .await;
    reload(server, name, |now| now.eq_ignore_ascii_case(&expected)).await;
}

async fn reload(server: Server, name: &str, done: impl Fn(&str) -> bool) {
    simple_rows(&server.session().await, "select pg_reload_conf()").await;
    for _ in 0..200 {
        let fresh = server.session().await;
        let now = one(&fresh, &format!("select current_setting('{name}')")).await;
        if done(&now) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{name} didn't change after a reload");
}

/// Turns the target server's TLS on, with the test certificate, or off.
async fn server_ssl(on: bool) {
    let admin = connect().await;
    if on {
        let (cert, key) = &certificates().server;
        write_server_file(&admin, "morm_test_server.crt", cert).await;
        write_server_file(&admin, "morm_test_server.key", key).await;
        system(Server::Target, "ssl_cert_file", "morm_test_server.crt").await;
        system(Server::Target, "ssl_key_file", "morm_test_server.key").await;
        system(Server::Target, "ssl", "on").await;
    } else {
        system(Server::Target, "ssl", "off").await;
    }
}

/// A role whose own `search_path` and `TimeZone` aren't morm's.
async fn shadowed_role() -> &'static str {
    let admin = connect().await;
    simple_rows(
        &admin,
        "do $$ begin
           if not exists (select from pg_roles where rolname = 'morm_cfg_role') then
             create role morm_cfg_role login;
           end if;
         end $$",
    )
    .await;
    simple_rows(
        &admin,
        "alter role morm_cfg_role set search_path = 'shadow, public'",
    )
    .await;
    simple_rows(
        &admin,
        "alter role morm_cfg_role set timezone = 'Europe/Berlin'",
    )
    .await;
    "morm_cfg_role"
}

// ---------------------------------------------------------------------------
// The end-to-end check: morm.toml alone, the environment alone, over TCP, a
// socket and TLS; the shipped file starts the app exactly as no file does.

// covers: R-0059, R-0102, R-0062
#[tokio::test]
async fn an_app_connects_from_morm_toml_alone_over_a_socket_and_tcp() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(false).await;
    s.file(&socket(e, ""));
    let db = Db::connect().await.unwrap();
    assert!(on_socket(&db).await);
    assert!(!ssl(&db).await);
    // A full socket file path gives the directory and the port.
    let full = e.socket.0.join(format!(".s.PGSQL.{}", e.socket.1));
    s.file(&format!(
        "[database]\nhost = \"{}\"\nuser = \"{}\"\nname = \"postgres\"\n",
        full.display(),
        e.user
    ));
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(on_socket(&db).await);
    s.file(&tcp(e, "sslmode = \"disable\"\n"));
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(!on_socket(&db).await);
}

// covers: R-0065, R-0066, R-0067, R-0068, R-0071, R-0061
#[tokio::test]
async fn an_app_connects_from_environment_variables_alone() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(false).await;
    // No morm.toml in the working directory and no MORM_CONFIG: not an error.
    assert!(!std::path::Path::new("morm.toml").exists());
    s.set("MORM_DB_HOST", e.socket.0.to_str().unwrap());
    s.set("MORM_DB_PORT", &e.socket.1.to_string());
    s.set("MORM_DB_USER", &e.user);
    s.set("MORM_DB_NAME", "postgres");
    let db = Db::connect().await.unwrap();
    assert!(on_socket(&db).await);
    for var in [
        "MORM_DB_HOST",
        "MORM_DB_PORT",
        "MORM_DB_USER",
        "MORM_DB_NAME",
    ] {
        s.unset(var);
    }
    s.set(
        "DATABASE_URL",
        &format!(
            "postgres://{}@{}:{}/postgres?sslmode=disable",
            e.user, e.tcp.0, e.tcp.1
        ),
    );
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(!on_socket(&db).await);
    s.set("MORM_DB_HOST", e.socket.0.to_str().unwrap());
    s.set("MORM_DB_PORT", &e.socket.1.to_string());
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(
        on_socket(&db).await,
        "MORM_DB_HOST overrides the URL's host"
    );
    // A required value missing names its variable.
    s.unset("DATABASE_URL");
    let message = config_message(Db::connect().await);
    assert!(message.contains("MORM_DB_USER"), "{message}");
}

// covers: R-0065, R-0066, R-0067, R-0068, R-1277, T-0323
#[cfg(feature = "tls")]
#[tokio::test]
async fn with_tls_an_app_connects_over_tls_from_environment_variables_alone() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    // No morm.toml and no MORM_CONFIG, and sslmode set nowhere (S10-6).
    assert!(!std::path::Path::new("morm.toml").exists());
    s.set(
        "DATABASE_URL",
        &format!("postgres://{}@{}:{}/postgres", e.user, e.tcp.0, e.tcp.1),
    );
    let db = Db::connect().await.unwrap();
    assert!(!on_socket(&db).await);
    assert!(ssl(&db).await, "DATABASE_URL alone gives TLS");
    s.unset("DATABASE_URL");
    s.set("MORM_DB_HOST", &e.tcp.0);
    s.set("MORM_DB_PORT", &e.tcp.1.to_string());
    s.set("MORM_DB_USER", &e.user);
    s.set("MORM_DB_NAME", "postgres");
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(!on_socket(&db).await);
    assert!(ssl(&db).await, "MORM_DB_* alone give TLS");
    server_ssl(false).await;
}

// covers: R-1273, R-0065
#[tokio::test]
async fn the_shipped_morm_toml_starts_the_app_exactly_as_no_file_does() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(false).await;
    for url in [
        format!(
            "postgres://{}@{}:{}/postgres?sslmode=disable",
            e.user, e.tcp.0, e.tcp.1
        ),
        format!(
            "postgres://{}@/postgres?host={}&port={}",
            e.user,
            e.socket.0.display(),
            e.socket.1
        ),
    ] {
        s.set("DATABASE_URL", &url);
        s.unset("MORM_CONFIG");
        let capture = Capture::start();
        let without = Db::connect().await.unwrap();
        s.file(include_str!("../../crates/morm-core/morm.toml"));
        let with = Db::connect().await.unwrap();
        assert_eq!(config_warnings(capture), Vec::<String>::new(), "no warning");
        assert_eq!(with.__opened(), without.__opened(), "{url}");
        assert_eq!(on_socket(&with).await, on_socket(&without).await);
    }
}

// covers: R-0064
#[tokio::test]
async fn morm_config_names_the_file_and_a_missing_one_is_an_error() {
    let mut s = scene().await;
    let e = endpoints();
    let path = s.write("elsewhere.toml", &socket(e, ""));
    s.set("MORM_CONFIG", path.to_str().unwrap());
    Db::connect().await.unwrap();
    let missing = s.dir.join("missing.toml");
    s.set("MORM_CONFIG", missing.to_str().unwrap());
    let message = config_message(Db::connect().await);
    assert!(message.contains("MORM_CONFIG names"), "{message}");
    assert!(message.contains("missing.toml"), "{message}");
}

// ---------------------------------------------------------------------------
// T-0298: a timezone key is refused, and sessions run in UTC.

/// A config whose host can't be reached: any connection attempt would fail
/// with `Error::Connect`, so `Error::Config` shows nothing opened.
fn unreachable(extra: &str) -> String {
    format!(
        "[database]\nhost = \"/nonexistent/morm-socket-dir\"\nuser = \"u\"\nname = \"d\"\n\
         {extra}\n[pools.jobs]\nmax = 2\n"
    )
}

// covers: T-0298, R-1235
#[tokio::test]
async fn a_timezone_key_is_refused_before_any_connection_opens() {
    let mut s = scene().await;
    for (file, table) in [
        (unreachable("timezone = \"UTC\""), "[database]"),
        (
            unreachable("[database.migration]\ntimezone = \"UTC\""),
            "[database.migration]",
        ),
        (unreachable("[pool]\ntimezone = \"UTC\""), "[pool]"),
        (
            unreachable("").replace("max = 2", "max = 2\ntimezone = \"UTC\""),
            "[pools.jobs]",
        ),
    ] {
        s.file(&file);
        for result in [Db::connect().await, Db::connect_as("jobs").await] {
            let message = config_message(result);
            assert!(
                message.contains(&format!("`timezone` in {table}")),
                "{message}"
            );
            assert!(message.contains("always run in UTC"), "{message}");
        }
    }
    // Without it, the file connects, as Error::Connect shows.
    s.file(&unreachable(""));
    connect_message(Db::connect().await);
}

// covers: T-0298, R-1205, R-1206
#[tokio::test]
async fn sessions_run_in_utc_whatever_the_server_and_the_role_say() {
    let mut s = scene().await;
    let e = endpoints();
    // A zone other than the one the server's files give it, and not UTC.
    let zone = if one(&connect().await, "show timezone").await == "Asia/Dhaka" {
        "America/New_York"
    } else {
        "Asia/Dhaka"
    };
    system(Server::Target, "timezone", zone).await;
    let plain = connect().await;
    assert_eq!(one(&plain, "show timezone").await, zone);
    let role = shadowed_role().await;
    for file in [socket(e, ""), tcp(e, "sslmode = \"disable\"\n")] {
        s.file(&file);
        let db = Db::connect().await.unwrap();
        assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
        s.file(&file.replace(
            &format!("user = \"{}\"", e.user),
            &format!("user = \"{role}\""),
        ));
        let db = Db::connect().await.unwrap();
        assert_eq!(
            morm_tests::session::one(&db, "select current_user").await,
            role
        );
        assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
        assert_eq!(
            morm_tests::session::one(
                &db,
                "select ('2026-01-01 00:00:00+00'::timestamptz)::timestamp::text"
            )
            .await,
            "2026-01-01 00:00:00"
        );
    }
    reset(Server::Target, "timezone").await;
}

// ---------------------------------------------------------------------------
// T-0322: every key morm doesn't read is refused.

// covers: T-0322, R-1275, R-1261
#[tokio::test]
async fn an_unknown_key_in_any_table_is_refused_before_any_connection_opens() {
    let mut s = scene().await;
    let e = endpoints();
    for (extra, key, table, close) in [
        ("hots = \"h\"", "hots", "[database]", Some("host")),
        (
            "[database.migration]\nusr = \"o\"",
            "usr",
            "[database.migration]",
            Some("user"),
        ),
        ("[server]\nrams = \"8G\"", "rams", "[server]", Some("ram")),
        (
            "[pool]\nstale_cooldwn = \"60s\"",
            "stale_cooldwn",
            "[pool]",
            Some("stale_cooldown"),
        ),
        ("[pools.x]\nmaxx = 4", "maxx", "[pools.x]", Some("max")),
        (
            "[pools.x.server]\ncoress = 4",
            "coress",
            "[pools.x.server]",
            Some("cores"),
        ),
        ("[outbox]\nbatchh = 4", "batchh", "[outbox]", Some("batch")),
        (
            "[telemetry]\nslow_querys = \"1s\"",
            "slow_querys",
            "[telemetry]",
            Some("slow_query"),
        ),
        (
            "[migrations]\ndirr = \"m\"",
            "dirr",
            "[migrations]",
            Some("dir"),
        ),
        ("wait_timeout = \"5s\"", "wait_timeout", "[database]", None),
    ] {
        s.file(&unreachable(extra));
        for result in [Db::connect().await, Db::connect_as("jobs").await] {
            let message = config_message(result);
            assert!(
                message.contains(&format!("unknown key `{key}` in {table}")),
                "{message}"
            );
            if let Some(close) = close {
                assert!(
                    message.contains(&format!("Did you mean `{close}`?")),
                    "{message}"
                );
            }
            assert!(message.contains("the morm.toml morm ships"), "{message}");
        }
    }
    // A misspelt table morm reads inside another is suggested as that table.
    for (extra, key, table, close) in [
        (
            "[database.migratoin]\nuser = \"o\"",
            "migratoin",
            "[database]",
            "[database.migration]",
        ),
        (
            "[pools.x.servr]\ncores = 4",
            "servr",
            "[pools.x]",
            "[pools.x.server]",
        ),
    ] {
        s.file(&unreachable(extra));
        for result in [Db::connect().await, Db::connect_as("jobs").await] {
            let message = config_message(result);
            assert!(
                message.contains(&format!("unknown key `{key}` in {table}")),
                "{message}"
            );
            assert!(
                message.contains(&format!("Did you mean {close}?")),
                "{message}"
            );
            assert!(message.contains("the morm.toml morm ships"), "{message}");
        }
    }
    s.file(&unreachable("[pol]\nmax = 4"));
    let message = config_message(Db::connect().await);
    assert!(
        message.contains("unknown table `pol`") && message.contains("[pool]"),
        "{message}"
    );
    for extra in [
        "stale_first_failure_max = 8",
        "[pool]\nstale_first_failure_max = 8",
        "[migrations]\nstale_first_failure_max = 8",
    ] {
        s.file(&unreachable(extra));
        let message = config_message(Db::connect().await);
        assert!(message.contains("`stale_first_failure_max`"), "{message}");
        assert!(message.contains("was removed"), "{message}");
    }
    s.file(&unreachable("").replace("max = 2", "max = 2\nstale_first_failure_max = 8"));
    let message = config_message(Db::connect_as("jobs").await);
    assert!(message.contains("in [pools.jobs] was removed"), "{message}");
    // An unread MORM_* variable starts the app.
    server_ssl(false).await;
    s.file(&format!(
        "{}\n[pools.jobs]\npassword = \"${{MORM_JOBS_PASSWORD}}\"\n",
        socket(e, "")
    ));
    s.set("MORM_JOBS_PASSWORD", "unused-with-trust");
    s.set("MORM_NOT_A_SETTING", "1");
    Db::connect().await.unwrap();
    Db::connect_as("jobs").await.unwrap();
    s.unset("MORM_NOT_A_SETTING");
}

// ---------------------------------------------------------------------------
// search_path, profiles and options.

// covers: R-0109
#[tokio::test]
async fn search_path_is_set_on_every_connection() {
    let mut s = scene().await;
    let e = endpoints();
    let role = shadowed_role().await;
    let as_role = |file: String| {
        file.replace(
            &format!("user = \"{}\"", e.user),
            &format!("user = \"{role}\""),
        )
    };
    s.file(&as_role(socket(e, "")));
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "public"
    );
    s.file(&as_role(socket(e, "search_path = \"app, public\"\n")));
    drop(db);
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "app, public"
    );
    s.set("MORM_DB_SEARCH_PATH", "\"$user\", public");
    drop(db);
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "\"$user\", public"
    );
}

// covers: R-0109, R-1205, R-1206
#[tokio::test]
async fn a_search_path_that_would_inject_startup_settings_is_refused_before_connecting() {
    let mut s = scene().await;
    let e = endpoints();
    // Postgres splits the options startup parameter at a tab or a newline,
    // so these would override TimeZone and set statement_timeout (S10-1).
    // The server is reachable and the role's own zone isn't UTC, so only the
    // refusal keeps them out.
    let role = shadowed_role().await;
    let file = socket(e, "application_name = \"morm_s10_injection\"\n").replace(
        &format!("user = \"{}\"", e.user),
        &format!("user = \"{role}\""),
    );
    for (value, code) in [
        ("public\t-c\tTimeZone=Asia/Dhaka", "U+0009"),
        ("public\n-c\nstatement_timeout=1ms", "U+000A"),
        ("public\r-c\rTimeZone=Asia/Dhaka", "U+000D"),
    ] {
        let written = value
            .replace('\t', "\\t")
            .replace('\n', "\\n")
            .replace('\r', "\\r");
        s.file(&format!("{file}search_path = \"{written}\"\n"));
        let message = config_message(Db::connect().await);
        assert!(message.contains("[database] search_path"), "{message}");
        assert!(message.contains(code), "{message}");
        s.file(&file);
        s.set("MORM_DB_SEARCH_PATH", value);
        let message = config_message(Db::connect().await);
        assert!(message.contains("MORM_DB_SEARCH_PATH"), "{message}");
        assert!(message.contains(code), "{message}");
        s.unset("MORM_DB_SEARCH_PATH");
    }
    // Nothing reached the server.
    assert_eq!(
        one(
            &connect().await,
            "select count(*) from pg_stat_activity where application_name = 'morm_s10_injection'"
        )
        .await,
        "0"
    );
    // The same file without it opens a session in UTC, with no timeout.
    s.file(&file);
    let db = Db::connect().await.unwrap();
    assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
    assert_eq!(
        morm_tests::session::one(&db, "show statement_timeout").await,
        "0"
    );
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "public"
    );
}

// covers: R-0109
#[tokio::test]
async fn a_non_ascii_search_path_is_set_whole_just_after_login() {
    let mut s = scene().await;
    let e = endpoints();
    let admin = connect().await;
    simple_rows(
        &admin,
        "create schema if not exists \"città\"; create schema if not exists \"Ünï\"",
    )
    .await;
    // A role whose own search_path and zone aren't morm's.
    let role = shadowed_role().await;
    simple_rows(
        &admin,
        &format!("grant usage on schema \"città\", \"Ünï\" to {role}"),
    )
    .await;
    let file = socket(e, "").replace(
        &format!("user = \"{}\"", e.user),
        &format!("user = \"{role}\""),
    );
    // Unquoted, città is itself; quoted, Ünï keeps its case.
    let value = "città, \"Ünï\", public";
    for from_file in [true, false] {
        if from_file {
            s.file(&format!(
                "{file}search_path = \"{}\"\n",
                value.replace('"', "\\\"")
            ));
        } else {
            s.file(&file);
            s.set("MORM_DB_SEARCH_PATH", value);
        }
        let db = Db::connect().await.unwrap();
        assert_eq!(
            morm_tests::session::one(&db, "show search_path").await,
            value
        );
        assert_eq!(
            morm_tests::session::one(&db, "select current_schemas(false)::text").await,
            "{città,Ünï,public}"
        );
        assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
        s.unset("MORM_DB_SEARCH_PATH");
    }
    // Text that would set TimeZone if split is one name, and Postgres folds
    // only its ASCII letters.
    simple_rows(
        &admin,
        &format!(
            "create schema if not exists \"xÀ-ctimezone=america/lima\"; \
             grant usage on schema \"xÀ-ctimezone=america/lima\" to {role}"
        ),
    )
    .await;
    s.file(&file);
    s.set("MORM_DB_SEARCH_PATH", "xÀ-cTimeZone=America/Lima, public");
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "xÀ-cTimeZone=America/Lima, public"
    );
    assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
    assert_eq!(
        morm_tests::session::one(&db, "select current_schemas(false)::text").await,
        "{xÀ-ctimezone=america/lima,public}"
    );
    s.unset("MORM_DB_SEARCH_PATH");
    // An ASCII one still goes at login, so it's in place for the driver's
    // own first statement.
    s.file(&format!("{file}search_path = \"app, public\"\n"));
    drop(db);
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "show search_path").await,
        "app, public"
    );
}

// covers: R-0109
#[tokio::test]
async fn a_reset_returns_a_non_ascii_search_path_to_the_roles_and_the_shipped_file_says_so() {
    // A value sent at login is the session's reset value too; one set just
    // after login isn't (S10-21).
    let mut s = scene().await;
    let e = endpoints();
    let admin = connect().await;
    simple_rows(&admin, "create schema if not exists \"città\"").await;
    let role = shadowed_role().await;
    simple_rows(
        &admin,
        &format!("grant usage on schema \"città\" to {role}"),
    )
    .await;
    let file = socket(e, "").replace(
        &format!("user = \"{}\"", e.user),
        &format!("user = \"{role}\""),
    );
    for reset in ["reset search_path", "reset all", "discard all"] {
        for (value, after) in [
            ("app, public", "app, public"),
            ("città, public", "\"shadow, public\""),
        ] {
            s.file(&format!("{file}search_path = \"{value}\"\n"));
            let db = Db::connect().await.unwrap();
            assert_eq!(
                morm_tests::session::one(&db, "show search_path").await,
                value
            );
            morm_tests::session::rows(&db, reset).await.unwrap();
            assert_eq!(
                morm_tests::session::one(&db, "show search_path").await,
                after,
                "{value:?} after {reset}"
            );
            assert_eq!(morm_tests::session::one(&db, "show timezone").await, "UTC");
        }
    }
    // The shipped file's comment on search_path says so, and what to do.
    let shipped = include_str!("../../crates/morm-core/morm.toml");
    for phrase in [
        "isn't the session's reset value",
        "RESET search_path, RESET ALL or DISCARD ALL",
        "set the role's to the same value, or use ASCII schema names",
    ] {
        assert!(
            shipped.contains(phrase),
            "the shipped file lacks {phrase:?}"
        );
    }
}

// covers: R-0109
#[tokio::test]
async fn the_list_syntax_check_refuses_what_the_server_refuses_and_nothing_else() {
    let mut s = scene().await;
    let e = endpoints();
    s.file(&socket(e, ""));
    let admin = connect().await;
    for value in [
        "public",
        "app, public",
        "  APP ,\tPublic  ",
        "\"$user\", public",
        "$user",
        "\"a, b\"",
        "\"a\"\"b\"",
        "\"\"",
        "a\"b",
        "my-schema",
        "città",
        "   ",
        "app,,public",
        "app,",
        ",app",
        "app, ",
        "\"unterminated",
        "\"a\"\"",
        "a b",
        "\"a\"b",
        "app public",
    ] {
        let ours = morm_core::config::search_path::parse(value).is_ok();
        let theirs = admin
            .query_typed(
                "select pg_catalog.set_config('search_path', $1, false)",
                &[(&value, tokio_postgres::types::Type::TEXT)],
            )
            .await;
        assert_eq!(
            ours,
            theirs.is_ok(),
            "{value:?}: morm says {ours}, the server {theirs:?}"
        );
        if let Err(e) = theirs {
            assert!(
                e.as_db_error()
                    .and_then(|d| d.detail())
                    .is_some_and(|d| d.contains("List syntax is invalid")),
                "{value:?}: {e:?}"
            );
            // And morm refuses it before any connection opens.
            s.set("MORM_DB_SEARCH_PATH", value);
            let message = config_message(Db::connect().await);
            assert!(message.contains("MORM_DB_SEARCH_PATH"), "{message}");
            assert!(
                message.contains("Postgres can't read it as a list"),
                "{message}"
            );
            s.unset("MORM_DB_SEARCH_PATH");
        }
    }
}

// covers: R-0109
#[tokio::test]
async fn two_long_names_sharing_their_first_63_bytes_stay_two_outside_utf8() {
    // Postgres cuts a name at 63 bytes of the database's encoding, so in
    // LATIN1 and EUC_JP a name longer than 63 bytes of UTF-8 is kept whole,
    // and two that share those bytes are two schemas. The shared parser keeps
    // names whole, so it never reads them as one (S10-19), and step 41's
    // comparison can't pass a session on the other.
    let mut s = scene().await;
    let e = endpoints();
    let admin = connect().await;
    for (encoding, letter, count) in [("LATIN1", "à", 40), ("EUC_JP", "漢", 25)] {
        let name = format!("morm_s10_{}", encoding.to_lowercase());
        simple_rows(
            &admin,
            &format!("drop database if exists {name} with (force)"),
        )
        .await;
        simple_rows(
            &admin,
            &format!("create database {name} encoding '{encoding}' locale 'C' template template0"),
        )
        .await;
        let (x, y) = (letter.repeat(count) + "x", letter.repeat(count) + "y");
        assert!(x.len() > 63);
        assert_eq!(x.as_bytes()[..63], y.as_bytes()[..63]);
        let on = morm_tests::connect_to(&format!(
            "host={} port={} user={} dbname={name}",
            e.socket.0.display(),
            e.socket.1,
            e.user
        ))
        .await;
        simple_rows(
            &on,
            &format!("create schema \"{x}\"; create schema \"{y}\""),
        )
        .await;
        assert_eq!(
            one(
                &on,
                &format!("select count(*) from pg_namespace where nspname in ('{x}', '{y}')")
            )
            .await,
            "2",
            "{encoding} keeps both names whole"
        );
        s.file(&format!(
            "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"{name}\"\n\
             search_path = \"{x}\"\n",
            e.socket.0.display(),
            e.socket.1,
            e.user
        ));
        let db = Db::connect().await.unwrap();
        let session = morm_tests::session::one(&db, "show search_path").await;
        assert_eq!(session, x, "{encoding}");
        assert_eq!(
            morm_tests::session::one(&db, "select current_schemas(false)::text").await,
            format!("{{{x}}}"),
            "{encoding}: the session resolves to the whole name"
        );
        let read = morm_core::config::search_path::parse(&session).unwrap();
        assert_eq!(read[0].name, x, "{encoding}: read whole");
        assert_eq!(read, morm_core::config::search_path::parse(&x).unwrap());
        assert_ne!(
            read,
            morm_core::config::search_path::parse(&y).unwrap(),
            "{encoding}: the other schema's name differs"
        );
        drop(db);
        drop(on);
        simple_rows(&admin, &format!("drop database {name} with (force)")).await;
    }
}

// covers: R-0109, R-1205, R-1206
#[tokio::test]
async fn a_non_ascii_search_path_cant_set_anything_where_the_locale_splits_options() {
    let mut s = scene().await;
    let e = endpoints();
    let space = space_locale();
    let (dir, port) = &space.socket;
    let admin = morm_tests::connect_to(&format!(
        "host={} port={port} user={} dbname=postgres",
        dir.display(),
        e.user
    ))
    .await;
    simple_rows(&admin, "drop database if exists morm_space with (force)").await;
    simple_rows(
        &admin,
        &format!(
            "create database morm_space encoding 'LATIN1' locale '{}' template template0",
            space.locale
        ),
    )
    .await;
    // The server really splits there: the driver, given the value at login,
    // sets the zone and a timeout, and cuts the path at 0xA0, inside `à`.
    let raw = |value: &str| {
        let mut config = tokio_postgres::Config::new();
        config
            .host_path(dir)
            .port(*port)
            .user(&e.user)
            .dbname("morm_space")
            .options(format!("-c TimeZone=UTC -c search_path={value}"));
        config
    };
    let (split, connection) = raw("xà-cTimeZone=America/Lima")
        .connect(tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(connection);
    assert_eq!(one(&split, "show timezone").await, "America/Lima");
    assert_ne!(
        one(&split, "show search_path").await,
        "xà-cTimeZone=America/Lima"
    );
    let (split, connection) = raw("public\u{a0}-cstatement_timeout=7ms")
        .connect(tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(connection);
    assert_eq!(one(&split, "show statement_timeout").await, "7ms");
    // morm, given the same values from morm.toml and from MORM_DB_SEARCH_PATH,
    // sets nothing else and takes each path whole.
    let file = format!(
        "[database]\nhost = \"{}\"\nport = {port}\nuser = \"{}\"\nname = \"morm_space\"\n",
        dir.display(),
        e.user
    );
    for value in [
        "xà-cTimeZone=America/Lima",
        "public\u{a0}-cstatement_timeout=7ms",
        "città, public",
    ] {
        for from_file in [true, false] {
            if from_file {
                s.file(&format!("{file}search_path = \"{value}\"\n"));
            } else {
                s.file(&file);
                s.set("MORM_DB_SEARCH_PATH", value);
            }
            let db = Db::connect().await.unwrap();
            assert_eq!(
                morm_tests::session::one(&db, "show timezone").await,
                "UTC",
                "{value:?}"
            );
            assert_eq!(
                morm_tests::session::one(&db, "show statement_timeout").await,
                "0",
                "{value:?}"
            );
            assert_eq!(
                morm_tests::session::one(&db, "show search_path").await,
                value
            );
            s.unset("MORM_DB_SEARCH_PATH");
        }
    }
    // A name the database's encoding can't hold, such as `Ņ` in LATIN1, fails
    // the open, setting nothing.
    s.file(&format!(
        "{file}search_path = \"xŅ-cstatement_timeout=7ms\"\n"
    ));
    let message = connect_message(Db::connect().await);
    assert!(message.contains("LATIN1"), "{message}");
    drop(s);
    // The sessions above may still be open.
    simple_rows(&admin, "drop database morm_space with (force)").await;
}

// covers: R-0333, R-0334, R-0114, R-0115, R-0087, R-0113, R-0088, R-0101
#[tokio::test]
async fn connect_connect_as_and_connect_to_open_their_profile_with_options() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(false).await;
    let role = shadowed_role().await;
    s.file(&format!(
        "{}\n[pool]\nmax = 20\n\n[pools.jobs]\nuser = \"{role}\"\nmax = 4\n",
        socket(e, "application_name = \"step10\"\n")
    ));
    let db = Db::connect().await.unwrap();
    assert_eq!(db.__opened().name, None);
    assert_eq!(
        db.__opened().pool.max,
        morm_core::config::AutoCount::Fixed(20)
    );
    assert_eq!(
        morm_tests::session::one(&db, "select current_user").await,
        e.user
    );
    assert_eq!(
        morm_tests::session::one(&db, "show application_name").await,
        "step10"
    );
    let jobs = Db::connect_as("jobs").await.unwrap();
    assert_eq!(jobs.__opened().name.as_deref(), Some("jobs"));
    assert_eq!(
        morm_tests::session::one(&jobs, "select current_user").await,
        role
    );
    assert_eq!(
        jobs.__opened().pool.min,
        morm_core::config::AutoCount::Fixed(1)
    );
    // MORM_POOL=jobs with plain connect() does the same.
    s.set("MORM_POOL", "jobs");
    let jobs = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&jobs, "select current_user").await,
        role
    );
    s.unset("MORM_POOL");
    // connect_as names a profile that must exist.
    let message = config_message(Db::connect_as("nightly").await);
    assert!(message.contains("[pools.nightly]"), "{message}");
    // Options in code win over the file and the environment.
    s.set("MORM_POOL_MAX", "7");
    drop(db);
    let db = Db::options().max(4).connect_as("jobs").await.unwrap();
    assert_eq!(
        db.__opened().pool.max,
        morm_core::config::AutoCount::Fixed(4)
    );
    drop(db);
    let db = Db::connect().await.unwrap();
    assert_eq!(
        db.__opened().pool.max,
        morm_core::config::AutoCount::Fixed(7)
    );
    let url = format!(
        "postgres://{}@/postgres?host={}&port={}",
        e.user,
        e.socket.0.display(),
        e.socket.1
    );
    drop(db);
    let db = Db::options()
        .min(10)
        .max(90)
        .connect_to(&url)
        .await
        .unwrap();
    let opened = db.__opened();
    assert_eq!(opened.pool.min, morm_core::config::AutoCount::Fixed(10));
    assert_eq!(opened.pool.max, morm_core::config::AutoCount::Fixed(90));
    assert!(on_socket(&db).await);
    drop(db);
    let db = Db::connect_to(&url).await.unwrap();
    assert_eq!(
        db.__opened().pool.max,
        morm_core::config::AutoCount::Fixed(7)
    );
    drop(db);
    let db = Db::options().min(2).connect().await.unwrap();
    assert_eq!(
        db.__opened().pool.min,
        morm_core::config::AutoCount::Fixed(2)
    );
}

// ---------------------------------------------------------------------------
// T-0323: sslmode defaults to require, over TCP only.

/// A `String` on a column that isn't `text` by the time it's read.
#[cfg(feature = "tls")]
#[morm::model(table = "morm_tls_tagged")]
pub struct TlsTagged {
    #[col(pk)]
    pub id: i64,
    pub tag: String,
}

// Behind a pooler with the caches off, a read whose column's type changed is
// an error naming the column over TLS too, whatever the number of rows,
// where morm follows the driver's messages inside the encrypted stream; the
// next call gets a new connection. The name of a statement morm describes is
// taken out inside it too, with the caches off and on.
// covers: T-0350, R-0716
#[cfg(feature = "tls")]
#[tokio::test]
async fn with_tls_and_the_caches_off_a_changed_column_is_an_error() {
    use morm::Conn;
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    let admin = connect().await;
    for rows in [5, 20_000] {
        let sql = format!(
            "CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
             DROP TABLE IF EXISTS morm_tls_tagged;
             CREATE TABLE morm_tls_tagged (id int8 PRIMARY KEY, tag text NOT NULL);
             INSERT INTO morm_tls_tagged SELECT i, 'a' FROM generate_series(1, {rows}) i"
        );
        simple_rows(&admin, &sql).await;
        s.file(&format!(
            "{}pooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = 1\nstatement_cache = 0\n\
             shape_cache = 0\n",
            tcp(e, "")
        ));
        let db = Db::connect().await.unwrap();
        assert!(ssl(&db).await);
        let read = async || {
            let all = db.select::<TlsTagged>().filter().order().all().fetch();
            tokio::time::timeout(morm_tests::binary::BOUND, all)
                .await
                .expect("the read hung")
        };
        assert_eq!(read().await.unwrap().len(), rows);
        simple_rows(
            &admin,
            "ALTER TABLE morm_tls_tagged ALTER tag TYPE public.citext",
        )
        .await;
        for _ in 0..2 {
            match read().await {
                Err(Error::SchemaMismatch(found)) => {
                    assert_eq!(found[0].column.as_deref(), Some("tag"));
                }
                other => panic!("{other:?}"),
            }
        }
        let raw = morm_tests::session::rows(&db, "SELECT tag FROM morm_tls_tagged").await;
        assert_eq!(raw.unwrap().len(), rows);
        assert!(ssl(&db).await);
        // What morm describes has no name there, its own text's included.
        let named = "SELECT count(*) FROM pg_prepared_statements";
        assert_eq!(morm_tests::session::one(&db, named).await, "0");
        db.close().await;
        s.file(&format!(
            "{}pooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = 1\n",
            tcp(e, "")
        ));
        let db = Db::connect().await.unwrap();
        assert!(ssl(&db).await);
        let ids = morm_tests::session::rows(&db, "SELECT id FROM morm_tls_tagged").await;
        assert_eq!(ids.unwrap().len(), rows);
        assert_eq!(morm_tests::session::one(&db, named).await, "0");
        db.close().await;
    }
    simple_rows(&admin, "DROP TABLE morm_tls_tagged").await;
    server_ssl(false).await;
}

// Behind a pooler with the caches on, a cached statement the server session
// has prepared again since a column changed, as PgBouncer does on another
// session, is read by its own columns over TLS too: a number widened, and an
// enum the connection has never met, whose rows are kept aside and given to
// the driver inside the encrypted stream.
// covers: R-1317, T-0353
#[cfg(feature = "tls")]
#[tokio::test]
async fn with_tls_a_cached_run_is_read_by_its_own_columns() {
    use morm::Cache;
    use morm_tests::session::{one, query};
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    let admin = connect().await;
    simple_rows(
        &admin,
        "DROP TABLE IF EXISTS morm_tls_kept; DROP TYPE IF EXISTS morm_tls_enum;
         CREATE TABLE morm_tls_kept (v float8 NOT NULL, tag text NOT NULL);
         INSERT INTO morm_tls_kept SELECT 7, 'a' FROM generate_series(1, 20000) i",
    )
    .await;
    s.file(&format!(
        "{}pooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = 1\n",
        tcp(e, "")
    ));
    let db = Db::connect().await.unwrap();
    assert!(ssl(&db).await);
    let sql = "SELECT v, tag FROM morm_tls_kept";
    let read = async || {
        let rows = query(&db, sql, &(), Cache::Statement);
        let rows = tokio::time::timeout(morm_tests::binary::BOUND, rows).await;
        rows.expect("the read hung").unwrap()
    };
    for _ in 0..2 {
        assert_eq!(read().await[0].get::<_, f64>(0), 7.0);
    }
    let changes = [
        "ALTER TABLE morm_tls_kept ALTER v TYPE int8",
        "CREATE TYPE morm_tls_enum AS ENUM ('a');
         ALTER TABLE morm_tls_kept ALTER tag TYPE morm_tls_enum USING tag::morm_tls_enum",
    ];
    for (change, tag) in changes.into_iter().zip(["text", "morm_tls_enum"]) {
        let kept = format!("FROM pg_prepared_statements WHERE statement LIKE '%*/ {sql}'");
        let name = one(&db, &format!("SELECT name {kept}")).await;
        let text = one(&db, &format!("SELECT statement {kept}")).await;
        simple_rows(&admin, change).await;
        for again in [
            format!("DEALLOCATE \"{name}\""),
            format!("PREPARE \"{name}\" AS {text}"),
        ] {
            query(&db, &again, &(), Cache::None).await.unwrap();
        }
        for _ in 0..3 {
            let rows = read().await;
            assert_eq!(rows.len(), 20_000);
            assert_eq!(rows[19_999].get::<_, i64>(0), 7);
            assert_eq!(rows[0].columns()[1].type_().name(), tag);
        }
    }
    db.close().await;
    simple_rows(&admin, "DROP TABLE morm_tls_kept; DROP TYPE morm_tls_enum").await;
    server_ssl(false).await;
}

// covers: T-0323, R-1277, R-0048, R-0072
#[cfg(feature = "tls")]
#[tokio::test]
async fn with_tls_a_tcp_connection_uses_it_by_default() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    s.file(&tcp(e, ""));
    let db = Db::connect().await.unwrap();
    assert!(ssl(&db).await, "sslmode set nowhere gives TLS");
    // A profile on a TCP host gets the same default.
    s.file(&format!(
        "{}\n[pools.replica]\nhost = \"{}\"\nport = {}\n",
        socket(e, ""),
        e.tcp.0,
        e.tcp.1
    ));
    drop(db);
    let db = Db::connect_as("replica").await.unwrap();
    assert!(ssl(&db).await);
    // verify-ca and verify-full check the certificate against sslrootcert;
    // verify-full also checks that it names the host, here 127.0.0.1 alone.
    let ca = s.write("ca.pem", &certificates().ca);
    let root = format!("sslrootcert = \"{}\"\n", ca.display());
    for mode in ["verify-ca", "verify-full", "require"] {
        s.file(&tcp(e, &format!("sslmode = \"{mode}\"\n{root}")));
        let db = Db::connect().await.unwrap();
        assert!(ssl(&db).await, "{mode}");
    }
    s.file(&tcp(e, &format!("sslmode = \"verify-ca\"\n{root}")).replace("127.0.0.1", "localhost"));
    drop(db);
    let db = Db::connect().await.unwrap();
    assert!(ssl(&db).await, "verify-ca doesn't check the name");
    s.file(
        &tcp(e, &format!("sslmode = \"verify-full\"\n{root}")).replace("127.0.0.1", "localhost"),
    );
    let message = connect_message(Db::connect().await);
    assert!(message.contains("TLS"), "{message}");
    // A certificate from another CA fails verify-ca, and require and prefer
    // with sslrootcert set check the chain too, prefer with no fallback to an
    // unencrypted connection (S10-5, S10-8).
    let other = {
        use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.self_signed(&key).unwrap().pem()
    };
    let other = s.write("other-ca.pem", &other);
    for mode in ["verify-ca", "verify-full", "require", "prefer"] {
        s.file(&tcp(
            e,
            &format!(
                "sslmode = \"{mode}\"\nsslrootcert = \"{}\"\n",
                other.display()
            ),
        ));
        let message = connect_message(Db::connect().await);
        assert!(message.contains("UnknownIssuer"), "{mode}: {message}");
    }
    // verify-full with no sslrootcert is refused before connecting.
    s.file(&tcp(e, "sslmode = \"verify-full\"\n"));
    let message = config_message(Db::connect().await);
    assert!(message.contains("sslrootcert"), "{message}");
    server_ssl(false).await;
}

/// Lets `CERT_USER` log in over TLS by its client certificate alone: the
/// role, and a `hostssl ... cert` line put first in the server's
/// `pg_hba.conf` through COPY TO PROGRAM, as the certificates are written.
/// It matches any address, since a server in a container sees the client
/// through its bridge, not as 127.0.0.1. The line is left in place, once,
/// since it only ever matches that role; the next reload applies it.
#[cfg(feature = "tls")]
async fn cert_auth(admin: &Client) {
    simple_rows(
        admin,
        &format!(
            "do $$ begin
               if not exists (select from pg_roles where rolname = '{CERT_USER}') then
                 create role {CERT_USER} login;
               end if;
             end $$"
        ),
    )
    .await;
    let present = one(
        admin,
        &format!("select count(*) from pg_hba_file_rules where '{CERT_USER}' = any(user_name)"),
    )
    .await;
    if present == "0" {
        let hba = one(admin, "show hba_file").await;
        simple_rows(
            admin,
            &format!(
                "copy (select 'hostssl all {CERT_USER} all cert') to program \
                 '{{ cat; cat \"{hba}\"; }} > \"{hba}.morm\" && cat \"{hba}.morm\" > \"{hba}\" \
                 && rm \"{hba}.morm\"'"
            ),
        )
        .await;
    }
}

// covers: T-0323, R-0073, R-1277
#[cfg(feature = "tls")]
#[tokio::test]
async fn a_client_certificate_logs_in_where_the_server_asks_for_one() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    let admin = connect().await;
    let certs = certificates();
    cert_auth(&admin).await;
    write_server_file(&admin, "morm_test_ca.crt", &certs.ca).await;
    // Its reload also applies the pg_hba.conf line.
    system(Server::Target, "ssl_ca_file", "morm_test_ca.crt").await;
    let ca = s.write("ca.pem", &certs.ca);
    let cert = s.write("client.crt", &certs.client.0);
    let key = s.write("client.key", &certs.client.1);
    let base = tcp(e, &format!("sslrootcert = \"{}\"\n", ca.display())).replace(
        &format!("user = \"{}\"", e.user),
        &format!("user = \"{CERT_USER}\""),
    );
    let pair = format!(
        "sslcert = \"{}\"\nsslkey = \"{}\"\n",
        cert.display(),
        key.display()
    );
    for mode in ["verify-full", "require"] {
        s.file(&format!("{base}sslmode = \"{mode}\"\n{pair}"));
        let db = Db::connect().await.unwrap();
        assert_eq!(
            morm_tests::session::one(&db, "select current_user").await,
            CERT_USER
        );
        assert_eq!(
            morm_tests::session::one(
                &db,
                "select client_dn from pg_stat_ssl where pid = pg_backend_pid()"
            )
            .await,
            format!("/CN={CERT_USER}"),
            "{mode}"
        );
    }
    // The same through the variables.
    s.file(&format!("{base}sslmode = \"verify-full\"\n"));
    s.set("MORM_DB_SSLCERT", cert.to_str().unwrap());
    s.set("MORM_DB_SSLKEY", key.to_str().unwrap());
    let db = Db::connect().await.unwrap();
    assert_eq!(
        morm_tests::session::one(&db, "select current_user").await,
        CERT_USER
    );
    s.unset("MORM_DB_SSLCERT");
    s.unset("MORM_DB_SSLKEY");
    // Without them the server refuses the login.
    let message = connect_message(Db::connect().await);
    assert!(message.contains("certificate"), "{message}");
    // One without the other is refused before any connection opens: the host
    // is a TCP port nothing listens on, so an open would fail with
    // Error::Connect.
    let nowhere = format!(
        "[database]\nhost = \"127.0.0.1\"\nport = 1\nuser = \"u\"\nname = \"d\"\n\
         sslrootcert = \"{}\"\n",
        ca.display()
    );
    for one_of in [
        format!("sslcert = \"{}\"\n", cert.display()),
        format!("sslkey = \"{}\"\n", key.display()),
    ] {
        s.file(&format!("{nowhere}{one_of}"));
        let message = config_message(Db::connect().await);
        assert!(
            message.contains("sslcert and sslkey go together"),
            "{message}"
        );
    }
    s.file(&nowhere);
    connect_message(Db::connect().await);
    reset(Server::Target, "ssl_ca_file").await;
    server_ssl(false).await;
}

// covers: T-0323, R-1277, R-0071
#[tokio::test]
async fn a_tcp_server_without_tls_needs_sslmode_disable_set_explicitly() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(false).await;
    s.file(&tcp(e, ""));
    let result = Db::connect().await;
    if cfg!(feature = "tls") {
        let message = connect_message(result);
        assert!(
            message.contains(&format!("{}:{}", e.tcp.0, e.tcp.1)),
            "{message}"
        );
        assert!(message.contains("doesn't offer TLS"), "{message}");
        assert!(message.contains("README notice on sslmode"), "{message}");
        assert!(message.contains("sslmode = \"disable\""), "{message}");
    } else {
        let message = config_message(result);
        assert!(message.contains("`tls` feature"), "{message}");
    }
    // sslmode = "disable" in morm.toml, MORM_DB_SSLMODE or the URL.
    s.file(&tcp(e, "sslmode = \"disable\"\n"));
    assert!(!ssl(&Db::connect().await.unwrap()).await);
    s.file(&tcp(e, ""));
    s.set("MORM_DB_SSLMODE", "disable");
    assert!(!ssl(&Db::connect().await.unwrap()).await);
    s.unset("MORM_DB_SSLMODE");
    s.unset("MORM_CONFIG");
    s.set(
        "DATABASE_URL",
        &format!(
            "postgres://{}@{}:{}/postgres?sslmode=disable",
            e.user, e.tcp.0, e.tcp.1
        ),
    );
    assert!(!ssl(&Db::connect().await.unwrap()).await);
}

// covers: T-0323, R-1277, R-0111
#[tokio::test]
async fn a_unix_socket_never_uses_tls_whatever_sslmode_says() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    for mode in ["", "require", "verify-ca", "verify-full"] {
        let line = if mode.is_empty() {
            String::new()
        } else {
            format!("sslmode = \"{mode}\"\n")
        };
        s.file(&socket(e, &line));
        let db = Db::connect().await.unwrap();
        assert!(on_socket(&db).await);
        assert!(!ssl(&db).await, "{mode:?} on a socket");
    }
    // The driver given require on its own refuses a socket.
    let mut config = tokio_postgres::Config::new();
    config
        .host_path(&e.socket.0)
        .port(e.socket.1)
        .user(&e.user)
        .dbname("postgres")
        .ssl_mode(tokio_postgres::config::SslMode::Require);
    let error = config.connect(tokio_postgres::NoTls).await.err().unwrap();
    let cause = std::error::Error::source(&error).unwrap().to_string();
    assert_eq!(cause, "server does not support TLS");
    server_ssl(false).await;
}

// covers: T-0323, R-0111, R-0048
#[cfg(not(feature = "tls"))]
#[tokio::test]
async fn without_tls_a_tcp_host_needs_it_and_prefer_warns() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    for line in ["", "sslmode = \"require\"\n", "sslmode = \"verify-full\"\n"] {
        s.file(&tcp(e, line));
        let message = config_message(Db::connect().await);
        assert!(message.contains("sslmode"), "{message}");
        assert!(message.contains("`tls` feature"), "{message}");
        assert!(message.contains("sslmode = \"disable\""), "{message}");
    }
    s.file(&socket(e, ""));
    Db::connect().await.unwrap();
    // prefer connects unencrypted with R-0111's warning, against a server
    // with ssl = on, which shows no TLS is used even when offered, and
    // against one with ssl = off, as T-0323 says (S10-7).
    s.file(&tcp(e, "sslmode = \"prefer\"\n"));
    for on in [true, false] {
        server_ssl(on).await;
        let capture = Capture::start();
        let db = Db::connect().await.unwrap();
        let warnings = config_warnings(capture);
        assert!(!ssl(&db).await, "ssl = {on}");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("can only be unencrypted"),
            "{warnings:?}"
        );
    }
}

/// A host list holding the second server's socket directory and the target
/// server's TCP host, with `target_session_attrs = "read-write"`.
fn host_list(e: &Endpoints, extra: &str) -> String {
    let (dir, port) = second_socket();
    format!(
        "[database]\nhost = \"{},{}\"\nport = \"{},{}\"\nuser = \"{}\"\nname = \"postgres\"\n\
         target_session_attrs = \"read-write\"\n{extra}",
        dir.display(),
        e.tcp.0,
        port,
        e.tcp.1,
        e.user
    )
}

// covers: T-0323, R-1277, R-0074
#[cfg(feature = "tls")]
#[tokio::test]
async fn a_mixed_host_list_gives_each_host_its_own_mode() {
    let mut s = scene().await;
    let e = endpoints();
    server_ssl(true).await;
    s.file(&host_list(e, ""));
    let db = Db::connect().await.unwrap();
    assert!(on_socket(&db).await, "the socket host, first and writable");
    assert!(!ssl(&db).await);
    system(Server::Second, "default_transaction_read_only", "on").await;
    drop(db);
    let db = Db::connect().await;
    reset(Server::Second, "default_transaction_read_only").await;
    let db = db.unwrap();
    assert!(
        !on_socket(&db).await,
        "the TCP host, when the socket's server is read-only"
    );
    assert!(ssl(&db).await);
    server_ssl(false).await;
}

// covers: T-0323, R-1277, R-0111
#[cfg(not(feature = "tls"))]
#[tokio::test]
async fn without_tls_a_host_list_with_a_tcp_host_is_refused_and_sockets_alone_start() {
    let mut s = scene().await;
    let e = endpoints();
    s.file(&host_list(e, ""));
    let message = config_message(Db::connect().await);
    assert!(
        message.contains("sslmode") && message.contains("`tls` feature"),
        "{message}"
    );
    assert!(message.contains("sslmode = \"disable\""), "{message}");
    let (dir, port) = second_socket();
    s.file(&format!(
        "[database]\nhost = \"{},{}\"\nport = \"{},{}\"\nuser = \"{}\"\nname = \"postgres\"\n",
        dir.display(),
        e.socket.0.display(),
        port,
        e.socket.1,
        e.user
    ));
    let db = Db::connect().await.unwrap();
    assert!(on_socket(&db).await);
}
