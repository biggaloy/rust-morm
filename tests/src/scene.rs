//! A database of a test's own, made fresh for it, with a pool on it: step
//! 14's tests, whose statement caches, pending entries and pool-wide actions
//! must start from nothing for each case.

use std::path::PathBuf;

use morm::Db;
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::Client;

use crate::{connect, connect_to, endpoints, simple_rows};

static SERIAL: Mutex<()> = Mutex::const_new(());

/// The `application_name` of [`Scene::client`]'s connections.
pub const PLAIN: &str = "morm-tests-plain";

/// One test's database and its `morm.toml`.
pub struct Scene {
    _serial: MutexGuard<'static, ()>,
    dir: PathBuf,
    /// The database's name.
    pub name: String,
}

/// Makes the database `morm_s14_<name>` again, and with `lc_messages` set
/// on it, every session there gets that language, as a server set to it
/// sends.
pub async fn scene(name: &str, lc_messages: Option<&str>) -> Scene {
    let serial = SERIAL.lock().await;
    let dir = std::env::temp_dir().join(format!("morm-s14-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let admin = connect().await;
    let db = format!("morm_s14_{name}");
    simple_rows(
        &admin,
        &format!("DROP DATABASE IF EXISTS {db} WITH (FORCE)"),
    )
    .await;
    simple_rows(&admin, &format!("CREATE DATABASE {db}")).await;
    if let Some(lc) = lc_messages {
        simple_rows(
            &admin,
            &format!("ALTER DATABASE {db} SET lc_messages = '{lc}'"),
        )
        .await;
    }
    Scene {
        _serial: serial,
        dir,
        name: db,
    }
}

impl Scene {
    /// The `morm.toml` text for a pool on this database over the target's
    /// socket, with `pool` as its `[pool]` settings.
    pub fn config(&self, pool: &str) -> String {
        let e = endpoints();
        let min = if pool.contains("min =") {
            ""
        } else {
            "min = 1\n"
        };
        format!(
            "[database]\nhost = \"{}\"\nport = {}\nuser = \"{}\"\nname = \"{}\"\nsslmode = \
             \"disable\"\n\n[pool]\n{min}{pool}",
            e.socket.0.display(),
            e.socket.1,
            e.user,
            self.name
        )
    }

    /// Writes `text` as the config file and points `MORM_CONFIG` at it.
    pub fn file(&self, text: &str) {
        let path = self.dir.join("morm.toml");
        std::fs::write(&path, text).unwrap();
        // SAFETY: every test using a scene holds SERIAL while it reads or
        // writes the environment.
        unsafe { std::env::set_var("MORM_CONFIG", &path) };
    }

    /// Opens a pool on this database with `pool` as its `[pool]` settings.
    pub async fn db(&self, pool: &str) -> Db {
        self.file(&self.config(pool));
        Db::connect().await.unwrap()
    }

    /// A plain client on this database, for setup and checks. It names
    /// itself [`PLAIN`], so a count of server processes can leave it out.
    pub async fn client(&self) -> Client {
        let e = endpoints();
        connect_to(&format!(
            "host={} port={} user={} dbname={} application_name={PLAIN}",
            e.socket.0.display(),
            e.socket.1,
            e.user,
            self.name
        ))
        .await
    }

    /// Runs `sql` on a plain client of this database.
    pub async fn sql(&self, sql: &str) {
        simple_rows(&self.client().await, sql).await;
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        // SAFETY: as in `file`.
        unsafe { std::env::remove_var("MORM_CONFIG") };
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
