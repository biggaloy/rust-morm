//! The `pooler` job's PgBouncers, as step 15's tests reach them: which ones
//! this run has, a pool behind each, and its server sessions held one by one.
//! A test that uses this holds a lock of its own, since a pool's settings go
//! through `MORM_CONFIG`.

use morm::Db;
use tokio_postgres::Client;

use crate::proxy::Proxy;
use crate::{connect_to, simple_rows, target};

/// How many server sessions each PgBouncer here keeps for the test
/// database: `default_pool_size` in `.github/pgbouncer/*.ini`.
pub const SERVER_POOL: usize = 3;

/// A client straight on Postgres, by `MORM_TEST_DIRECT_DSN`.
pub async fn direct() -> Client {
    connect_to(&direct_dsn()).await
}

fn direct_dsn() -> String {
    std::env::var("MORM_TEST_DIRECT_DSN").expect("MORM_TEST_DIRECT_DSN")
}

/// Whether the PgBouncer at `MORM_TEST_DSN` is 1.20.1, which needs morm's
/// caches off.
pub fn caches_off() -> bool {
    std::env::var("MORM_TEST_PGBOUNCER_CACHES").as_deref() == Ok("off")
}

/// The `host:port` of a PgBouncer with no prepared statements, with whether
/// it's 1.20.1.
pub fn no_prepared() -> (String, String, &'static str) {
    if caches_off() {
        let (host, port) = target_address();
        return (host, port, "1.20.1");
    }
    let at = std::env::var("MORM_TEST_PGBOUNCER_NO_PREPARED").expect(
        "this test runs behind 1.20.1 (MORM_TEST_PGBOUNCER_CACHES=off) or 1.26.1 with \
         MORM_TEST_PGBOUNCER_NO_PREPARED",
    );
    let (host, port) = at.split_once(':').expect("host:port");
    (
        host.to_owned(),
        port.to_owned(),
        "1.26.1 max_prepared_statements = 0",
    )
}

/// A PgBouncer, and how morm's caches are set behind it.
pub struct Setup {
    pub host: String,
    pub port: String,
    /// Whether it's a PgBouncer, or Postgres itself.
    pub pooler: bool,
    /// Whether morm's statement caches are on.
    pub caches: bool,
    /// Which one it is, for a message.
    pub which: &'static str,
}

impl Setup {
    /// Every one this run can reach: 1.20.1 with the caches off; or 1.26.1,
    /// keeping no prepared statements with the caches off, and keeping them
    /// with the caches off and on.
    pub fn all() -> Vec<Setup> {
        let (host, port, which) = no_prepared();
        let mut all = vec![Setup {
            host,
            port,
            pooler: true,
            caches: false,
            which,
        }];
        if !caches_off() {
            let (host, port) = target_address();
            for (caches, which) in [(false, "1.26.1, caches off"), (true, "1.26.1, caches on")] {
                all.push(Setup {
                    host: host.clone(),
                    port: port.clone(),
                    pooler: true,
                    caches,
                    which,
                });
            }
        }
        all
    }

    /// Postgres itself, with the caches on.
    pub fn direct() -> Setup {
        let (host, port) = address("MORM_TEST_DIRECT_DSN", &direct_dsn());
        Setup {
            host,
            port,
            pooler: false,
            caches: true,
            which: "straight to Postgres",
        }
    }

    /// A pool of one connection on it.
    pub async fn pool(&self) -> Db {
        self.pool_at(&self.host, &self.port, 1).await
    }

    /// A pool on `host:port`, which leads to it.
    pub async fn pool_at(&self, host: &str, port: &str, max: u32) -> Db {
        open(host, port, self.pooler, self.caches, max).await
    }

    /// A pool of one connection through a proxy to it.
    pub async fn proxied(&self) -> (Proxy, Db) {
        let proxy = Proxy::to(&self.host, self.port.parse().unwrap()).await;
        let db = self.pool_at("127.0.0.1", &proxy.port.to_string(), 1).await;
        (proxy, db)
    }
}

/// The host and port of `MORM_TEST_DSN`.
pub fn target_address() -> (String, String) {
    address("MORM_TEST_DSN", &target().dsn)
}

fn address(variable: &str, dsn: &str) -> (String, String) {
    let field = |key: &str| {
        dsn.split_whitespace()
            .find_map(|kv| kv.strip_prefix(key))
            .unwrap_or_else(|| panic!("{variable} names no {key}"))
            .to_owned()
    };
    (field("host="), field("port="))
}

/// Has the PgBouncer at `MORM_TEST_DSN` open new server sessions, with
/// nothing prepared on them, and waits until one answers: it may answer a
/// login with the reconnect's cached error for a moment.
pub async fn reconnect() {
    let admin = std::env::var("MORM_TEST_PGBOUNCER_ADMIN_DSN").expect("the admin console");
    simple_rows(&connect_to(&admin).await, "RECONNECT postgres").await;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let client = connect_to(&target().dsn).await;
        if client.simple_query("SELECT 1").await.is_ok() {
            return;
        }
    }
    panic!("PgBouncer doesn't answer after RECONNECT");
}

/// Every server session of the PgBouncer at `host:port`, each held by a
/// plain client's open transaction, so a test says which one answers.
pub struct Held(pub Vec<(Client, i32)>);

impl Held {
    pub async fn all(host: &str, port: &str) -> Held {
        let dsn = format!("host={host} port={port} user=postgres dbname=postgres");
        let mut held = Vec::new();
        for _ in 0..SERVER_POOL {
            let client = connect_to(&dsn).await;
            let pid = Held::take(&client).await;
            held.push((client, pid));
        }
        Held(held)
    }

    async fn take(client: &Client) -> i32 {
        simple_rows(client, "BEGIN").await;
        let rows = simple_rows(client, "SELECT pg_backend_pid()").await;
        rows[0].get(0).unwrap().parse().unwrap()
    }

    /// Runs `call` while session `i`, counted round them, is the one free,
    /// and returns what it gives and that session's pid.
    pub async fn only<T>(&mut self, i: usize, call: impl Future<Output = T>) -> (T, i32) {
        let n = self.0.len();
        let (client, pid) = &mut self.0[i % n];
        simple_rows(client, "COMMIT").await;
        let free = *pid;
        let out = call.await;
        *pid = Held::take(client).await;
        (out, free)
    }

    /// Has every session closed, and another take its place with nothing
    /// prepared on it: PgBouncer closes the one whose client leaves in the
    /// middle of a transaction. Unlike `RECONNECT`, it never cuts a login
    /// off, which has PgBouncer refuse every client for a while.
    pub async fn renew(host: &str, port: &str) {
        let held = Held::all(host, port).await;
        drop(held);
    }

    /// Gives session `i` back.
    pub async fn free(&self, i: usize) {
        simple_rows(&self.0[i].0, "COMMIT").await;
    }

    /// Takes the one free session back, which must be `i`'s.
    pub async fn retake(&self, i: usize) {
        assert_eq!(Held::take(&self.0[i].0).await, self.0[i].1, "session {i}");
    }

    /// Gives every session back as it is. A client that just left would have
    /// PgBouncer close its session, and what was prepared there with it.
    pub async fn let_go(self) {
        for (client, _) in &self.0 {
            simple_rows(client, "COMMIT").await;
        }
    }
}

/// A pool on `host:port` in transaction mode, its caches off or on.
pub async fn pool(host: &str, port: &str, caches: bool, max: u32) -> Db {
    open(host, port, true, caches, max).await
}

async fn open(host: &str, port: &str, pooler: bool, caches: bool, max: u32) -> Db {
    let pooler = if pooler {
        "pooler = \"transaction\"\n"
    } else {
        ""
    };
    let caches = if caches {
        ""
    } else {
        "statement_cache = 0\nshape_cache = 0\n"
    };
    let text = format!(
        "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \"postgres\"\n\
         sslmode = \"disable\"\n{pooler}\n[pool]\nmin = 1\nmax = {max}\n{caches}"
    );
    let dir = std::env::temp_dir().join(format!("morm-pooler-reads-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    // SAFETY: a test that uses this holds a lock while it touches the
    // environment.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    Db::connect().await.unwrap()
}
