//! Step 15 behind PgBouncer, in the `pooler` job: reads of columns whose
//! types aren't built in, with no prepared statements (T-0304, T-0348,
//! R-1314), and unnamed runs of types never looked up or changed under the
//! binary, and statements that may have committed (T-0349, T-0350, T-0352,
//! R-0716). Changes run straight on Postgres, by
//! `MORM_TEST_DIRECT_DSN`.
//!
//! Which PgBouncer: with `MORM_TEST_PGBOUNCER_CACHES=off`, 1.20.1, which
//! keeps no prepared statements, at `MORM_TEST_DSN`; with
//! `MORM_TEST_PGBOUNCER_NO_PREPARED` set, 1.26.1's instance with
//! `max_prepared_statements = 0` at that `host:port`, besides 1.26.1's own
//! at `MORM_TEST_DSN`, whose caches are on. Each has three server
//! connections and `server_round_robin = 1`.

use std::collections::BTreeSet;

use morm::{Cache, Conn, Db, PgComposite, PgDomain, PgEnum, model};
use morm_tests::proxy::Proxy;
use morm_tests::session;
use morm_tests::{connect_to, simple_rows, target};
use tokio::sync::Mutex;
use tokio_postgres::Client;

static SERIAL: Mutex<()> = Mutex::const_new(());

#[derive(PgEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "p15_state")]
pub enum P15State {
    #[default]
    New,
    Paid,
    Shipped,
}

#[derive(PgComposite, Clone, Debug, Default, PartialEq)]
#[pg_type(name = "p15_addr")]
pub struct P15Addr {
    pub street: String,
    pub zip: Option<i32>,
}

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "p15_dstate")]
pub struct P15DState(pub P15State);

#[derive(PgDomain, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[pg_type(name = "p15_pos")]
pub struct P15Pos(pub i32);

/// Every kind of column the driver would look up.
#[model(table = "p15_t", extensions = "citext")]
pub struct P15Row {
    #[col(pk)]
    pub id: i64,
    pub state: P15State,
    pub states: Vec<P15State>,
    pub addr: P15Addr,
    pub addrs: Vec<P15Addr>,
    pub dstate: P15DState,
    pub poses: Vec<P15Pos>,
    #[col(sql = "citext")]
    pub email: String,
}

/// T-0348's model: an enum, a composite and a domain over the enum.
#[model(table = "p15_s")]
pub struct P15Swap {
    #[col(pk)]
    pub id: i64,
    pub state: P15State,
    pub addr: P15Addr,
    pub dstate: P15DState,
}

async fn direct() -> Client {
    connect_to(&std::env::var("MORM_TEST_DIRECT_DSN").expect("MORM_TEST_DIRECT_DSN")).await
}

fn caches_off() -> bool {
    std::env::var("MORM_TEST_PGBOUNCER_CACHES").as_deref() == Ok("off")
}

/// The `host:port` of a PgBouncer with no prepared statements, with whether
/// it's 1.20.1.
fn no_prepared() -> (String, String, &'static str) {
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
struct Setup {
    host: String,
    port: String,
    caches: bool,
    which: &'static str,
}

impl Setup {
    /// Every one this run can reach: 1.20.1 with the caches off; or 1.26.1,
    /// keeping no prepared statements with the caches off, and keeping them
    /// with the caches off and on.
    fn all() -> Vec<Setup> {
        let (host, port, which) = no_prepared();
        let mut all = vec![Setup {
            host,
            port,
            caches: false,
            which,
        }];
        if !caches_off() {
            let (host, port) = target_address();
            for (caches, which) in [(false, "1.26.1, caches off"), (true, "1.26.1, caches on")] {
                all.push(Setup {
                    host: host.clone(),
                    port: port.clone(),
                    caches,
                    which,
                });
            }
        }
        all
    }

    async fn pool(&self) -> Db {
        pool(&self.host, &self.port, self.caches, 1).await
    }

    /// A pool of one connection through a proxy to it.
    async fn proxied(&self) -> (Proxy, Db) {
        let proxy = Proxy::to(&self.host, self.port.parse().unwrap()).await;
        let db = pool("127.0.0.1", &proxy.port.to_string(), self.caches, 1).await;
        (proxy, db)
    }
}

/// The host and port of `MORM_TEST_DSN`.
fn target_address() -> (String, String) {
    let dsn = &target().dsn;
    let field = |key: &str| {
        dsn.split_whitespace()
            .find_map(|kv| kv.strip_prefix(key))
            .unwrap_or_else(|| panic!("MORM_TEST_DSN names no {key}"))
            .to_owned()
    };
    (field("host="), field("port="))
}

/// Has the PgBouncer at `MORM_TEST_DSN` open new server sessions, with
/// nothing prepared on them, and waits until one answers: it may answer a
/// login with the reconnect's cached error for a moment.
async fn reconnect() {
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
struct Held(Vec<(Client, i32)>);

impl Held {
    async fn all(host: &str, port: &str) -> Held {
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
    async fn only<T>(&mut self, i: usize, call: impl Future<Output = T>) -> (T, i32) {
        let n = self.0.len();
        let (client, pid) = &mut self.0[i % n];
        simple_rows(client, "COMMIT").await;
        let free = *pid;
        let out = call.await;
        *pid = Held::take(client).await;
        (out, free)
    }

    /// Gives session `i` back.
    async fn free(&self, i: usize) {
        simple_rows(&self.0[i].0, "COMMIT").await;
    }

    /// Takes the one free session back, which must be `i`'s.
    async fn retake(&self, i: usize) {
        assert_eq!(Held::take(&self.0[i].0).await, self.0[i].1, "session {i}");
    }

    /// Gives every session back as it is. A client that just left would have
    /// PgBouncer close its session, and what was prepared there with it.
    async fn let_go(self) {
        for (client, _) in &self.0 {
            simple_rows(client, "COMMIT").await;
        }
    }
}

/// A pool on `host:port` in transaction mode, its caches off or on.
async fn pool(host: &str, port: &str, caches: bool, max: u32) -> Db {
    let caches = if caches {
        ""
    } else {
        "statement_cache = 0\nshape_cache = 0\n"
    };
    let text = format!(
        "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"postgres\"\nname = \"postgres\"\n\
         sslmode = \"disable\"\npooler = \"transaction\"\n\n[pool]\nmin = 1\nmax = {max}\n{caches}"
    );
    let dir = std::env::temp_dir().join(format!("morm-pooler-reads-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(&path, text).unwrap();
    // SAFETY: every test here holds SERIAL while it touches the environment.
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    Db::connect().await.unwrap()
}

const TYPES: &str = "
    CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
    DROP TABLE IF EXISTS p15_t, p15_s;
    DROP TYPE IF EXISTS p15_addr, p15_dstate, p15_pos CASCADE;
    DO $$ DECLARE t text; BEGIN
        FOR t IN SELECT typname FROM pg_type WHERE typname LIKE '%p15_state' AND typtype = 'e' LOOP
            EXECUTE format('DROP TYPE %I CASCADE', t);
        END LOOP;
    END $$;
    CREATE TYPE p15_state AS ENUM ('new', 'paid', 'shipped');
    CREATE TYPE p15_addr AS (street text, zip integer);
    CREATE DOMAIN p15_dstate AS p15_state;
    CREATE DOMAIN p15_pos AS integer CHECK (VALUE > 0);
";

/// How many server sessions each PgBouncer here keeps for the test
/// database: `default_pool_size` in `.github/pgbouncer/*.ini`.
const SERVER_POOL: usize = 3;

/// How many server sessions answered in `seen`.
fn server_pids(seen: &BTreeSet<(i32, i64)>) -> usize {
    seen.iter()
        .map(|(pid, _)| pid)
        .collect::<BTreeSet<_>>()
        .len()
}

/// Each answering server session's pid, and how many prepared statements it
/// holds besides the one that asks: through `db`, `rounds` times from
/// `clients` clients.
async fn sessions(db: &Db, clients: usize, rounds: usize) -> BTreeSet<(i32, i64)> {
    let mut seen = BTreeSet::new();
    for _ in 0..rounds {
        let r = futures_util::future::join_all((0..clients).map(|_| async {
            let rows = session::rows(
                db,
                "SELECT pg_backend_pid(), (SELECT count(*) FROM pg_prepared_statements \
                 WHERE statement NOT LIKE '%pg_prepared_statements%')",
            )
            .await
            .unwrap();
            (rows[0].get::<_, i32>(0), rows[0].get::<_, i64>(1))
        }))
        .await;
        seen.extend(r);
    }
    seen
}

// Eight clients each read 50 times by get, a list and filter_cols, a model
// with an enum, an enum array, a composite, a composite array, a domain over
// an enum, a list of a domain over integer and a String on citext: every
// read decodes, none fails, on at least two server sessions, and none of the
// pool's three server sessions, each sampled until it answered, holds a
// statement the driver prepared to look a type up.
// covers: T-0304, R-1314
#[tokio::test]
async fn enum_and_composite_reads_need_no_prepared_statements() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, TYPES).await;
    simple_rows(
        &d,
        "CREATE TABLE p15_t (id int8 PRIMARY KEY, state p15_state NOT NULL, \
         states p15_state[] NOT NULL, addr p15_addr NOT NULL, addrs p15_addr[] NOT NULL, \
         dstate p15_dstate NOT NULL, poses p15_pos[] NOT NULL, email citext NOT NULL);
         INSERT INTO p15_t VALUES
           (1, 'paid', '{new,shipped}', ROW('a \"b\", c', 10), ARRAY[ROW('x', NULL)::p15_addr],
            'shipped', '{1,2}', 'Ann@Example.com'),
           (2, 'new', '{}', ROW('', NULL), '{}', 'new', '{3}', 'bob@example.com');",
    )
    .await;
    let (host, port, which) = no_prepared();
    let db = pool(&host, &port, false, 8).await;
    let want_one = P15Row {
        id: 1,
        state: P15State::Paid,
        states: vec![P15State::New, P15State::Shipped],
        addr: P15Addr {
            street: "a \"b\", c".into(),
            zip: Some(10),
        },
        addrs: vec![P15Addr {
            street: "x".into(),
            zip: None,
        }],
        dstate: P15DState(P15State::Shipped),
        poses: vec![P15Pos(1), P15Pos(2)],
        email: "Ann@Example.com".into(),
    };
    let same = |a: &P15Row, b: &P15Row| {
        (
            a.id, a.state, &a.states, &a.addr, &a.addrs, a.dstate, &a.poses, &a.email,
        ) == (
            b.id, b.state, &b.states, &b.addr, &b.addrs, b.dstate, &b.poses, &b.email,
        )
    };
    let pids = futures_util::future::join_all((0..8).map(|_| async {
        let mut pids = BTreeSet::new();
        for _ in 0..50 {
            let one = db.get::<P15Row>(1).await.unwrap().unwrap();
            assert!(same(&one, &want_one), "{which}: {one:?}");
            let list = db
                .select::<P15Row>()
                .filter()
                .q("id > 0", &[])
                .order()
                .limit(10)
                .fetch()
                .await
                .unwrap();
            assert_eq!(list.len(), 2, "{which}");
            assert!(same(&list[0], &want_one), "{which}");
            assert_eq!(list[1].addr.street, "", "{which}");
            let cols: Vec<(P15State, Vec<P15Addr>, String)> = db
                .select::<P15Row>()
                .filter_cols((P15Row::F.dstate, P15Row::F.addrs, P15Row::F.email))
                .by(P15Row::F.email, "ANN@example.com")
                .all()
                .fetch()
                .await
                .unwrap()
                .into_iter()
                .map(|(d, a, e)| (d.0, a, e))
                .collect();
            assert_eq!(cols.len(), 1, "{which}: citext compares by its own type");
            assert_eq!(cols[0].0, P15State::Shipped);
            pids.insert(session::pid(&db).await);
        }
        pids
    }))
    .await;
    let pids: BTreeSet<i32> = pids.into_iter().flatten().collect();
    assert!(pids.len() >= 2, "{which}: {pids:?}");
    // Sample until every server session in the pooler's pool answered, with
    // a bound on tries, so the check covers all of them (S15-7).
    let mut seen = BTreeSet::new();
    for _ in 0..20 {
        seen.extend(sessions(&db, 8, 5).await);
        if server_pids(&seen) >= SERVER_POOL {
            break;
        }
    }
    assert!(
        server_pids(&seen) >= SERVER_POOL,
        "{which}: only {} of the pool's {SERVER_POOL} server sessions answered: {seen:?}",
        server_pids(&seen)
    );
    assert!(
        seen.iter().all(|(_, prepared)| *prepared == 0),
        "{which}: a server session holds a statement the driver prepared: {seen:?}"
    );
    db.close().await;
}

// Six clients read an enum, a composite and a domain over the enum until at
// least two server sessions answered: never failing, each value right, and,
// by the server's log, the SQL is the text the select list already writes,
// each of those columns cast to text once, no cast added. After a hand-run
// swap that keeps the old type and relabels it, every read by an old client
// and by a pool opened after it is right. Behind 1.26.1 with the caches on,
// the same reads are right and send the same text, no cast added.
// covers: T-0348, R-1314
#[tokio::test]
async fn reads_of_types_that_arent_built_in_survive_a_swap_behind_pgbouncer() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(&d, TYPES).await;
    simple_rows(
        &d,
        "CREATE TABLE p15_s (id int8 PRIMARY KEY, state p15_state NOT NULL, \
         addr p15_addr NOT NULL, dstate p15_dstate NOT NULL);
         INSERT INTO p15_s VALUES (1, 'paid', ROW('main st', 7), 'new'), \
                                  (2, 'shipped', ROW('side', NULL), 'paid');",
    )
    .await;
    // The select list morm writes for the model, in every mode: each column
    // of a type that isn't built in read from its text, once.
    let casts = ["\"state\"::text", "\"addr\"::text", "\"dstate\"::text"];
    for col in casts {
        assert_eq!(
            P15Swap::SELECT.matches(col).count(),
            1,
            "{}",
            P15Swap::SELECT
        );
    }
    let in_list = P15Swap::SELECT.matches("::").count();
    // The caches off (1.20.1) or on (1.26.1's own instance), with a tag of
    // its own in each, since the server's log holds both runs.
    let caches = !caches_off();
    let tag = if caches { "p15.swap.on" } else { "p15.swap" };
    // ALTER SYSTEM can't run inside the simple protocol's implicit
    // transaction of several statements.
    simple_rows(&d, "ALTER SYSTEM SET log_statement = 'all'").await;
    simple_rows(&d, "SELECT pg_reload_conf()").await;
    let db = pool_on_target(caches).await;
    let mut pids = BTreeSet::new();
    for _ in 0..10 {
        let r = futures_util::future::join_all((0..6).map(|_| read_swap(&db, tag))).await;
        pids.extend(r);
        if pids.len() >= 2 {
            break;
        }
    }
    assert!(pids.len() >= 2, "{pids:?}");
    let log = morm_tests::server_log();
    let marker = format!("/* {tag} */");
    let sent: Vec<&str> = log.lines().filter(|l| l.contains(&marker)).collect();
    assert!(!sent.is_empty(), "the reads aren't in the server's log");
    for l in &sent {
        // The same text the select list already writes, whole, and no cast
        // added: the statement has only its select list's casts.
        let sql = &l[l.find(&marker).unwrap()..];
        assert!(sql.contains(P15Swap::SELECT), "{l}");
        assert_eq!(sql.matches("::").count(), in_list, "{l}");
        for col in casts {
            assert_eq!(sql.matches(col).count(), 1, "{l}");
        }
    }
    // ALTER SYSTEM can't run inside the simple protocol's implicit
    // transaction of several statements.
    simple_rows(&d, "ALTER SYSTEM RESET log_statement").await;
    simple_rows(&d, "SELECT pg_reload_conf()").await;
    if caches {
        db.close().await;
        return;
    }
    // The swap, as a migration's tx step makes it: the old type kept and
    // relabelled, the column changed, then the reset and a raised
    // generation.
    let n: u64 = simple_rows(
        &d,
        "SELECT coalesce((SELECT substring(d.description FROM 'morm statement generation (\\d+)') \
         FROM pg_description d JOIN pg_namespace n ON d.objoid = n.oid \
         WHERE n.nspname = '_morm' AND d.classoid = 'pg_namespace'::regclass), '0')",
    )
    .await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap();
    let r = "0123456789abcdef";
    let mut swap = format!(
        "BEGIN; ALTER TYPE p15_state RENAME TO _morm_retired_{r}_p15_state; \
         CREATE TYPE p15_state AS ENUM ('shipped', 'paid', 'new', 'refunded'); \
         ALTER DOMAIN p15_dstate RENAME TO _morm_retired_{r}_p15_dstate; \
         CREATE DOMAIN p15_dstate AS p15_state; \
         ALTER TABLE p15_s ALTER state TYPE p15_state USING state::text::p15_state, \
                           ALTER dstate TYPE p15_dstate USING dstate::text::p15_dstate; "
    );
    for l in ["new", "paid", "shipped"] {
        swap.push_str(&format!(
            "ALTER TYPE _morm_retired_{r}_p15_state RENAME VALUE '{l}' TO '_morm_retired_{r}_{l}'; "
        ));
    }
    swap.push_str(&format!(
        "CREATE SCHEMA IF NOT EXISTS _morm; \
         CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); \
         DROP OPERATOR _morm.### (int4, int4); \
         COMMENT ON SCHEMA _morm IS 'morm statement generation {}'; COMMIT",
        n + 1
    ));
    simple_rows(&d, &swap).await;
    // Old clients, then a pool opened after the swap.
    for _ in 0..3 {
        futures_util::future::join_all((0..6).map(|_| read_swap(&db, "p15.swap"))).await;
    }
    let fresh = pool_on_target(false).await;
    for _ in 0..3 {
        futures_util::future::join_all((0..6).map(|_| read_swap(&fresh, "p15.swap"))).await;
    }
    db.close().await;
    fresh.close().await;
}

/// A pool through the PgBouncer `MORM_TEST_DSN` names.
async fn pool_on_target(caches: bool) -> Db {
    let (host, port) = target_address();
    pool(&host, &port, caches, 6).await
}

/// T-0348's read: both rows, each value right, and the pid that answered.
async fn read_swap(db: &Db, tag: &'static str) -> i32 {
    let rows = db
        .select::<P15Swap>()
        .filter()
        .tag(tag)
        .order()
        .all()
        .fetch()
        .await
        .unwrap();
    let got: Vec<(i64, P15State, String, Option<i32>, P15State)> = rows
        .into_iter()
        .map(|r| (r.id, r.state, r.addr.street, r.addr.zip, r.dstate.0))
        .collect();
    assert_eq!(
        got,
        [
            (1, P15State::Paid, "main st".into(), Some(7), P15State::New),
            (2, P15State::Shipped, "side".into(), None, P15State::Paid)
        ]
    );
    session::pid(db).await
}

/// S15-14's model: a hand-written type read in binary, with no text form.
#[model(table = "big")]
pub struct P15Big {
    #[col(pk)]
    pub id: i64,
    pub mood: morm_tests::binary::Mood,
}

/// Raw SQL through the unnamed path, its sink knowing no types: every row,
/// within the bound.
async fn raw_rows(db: &Db, sql: &str, which: &str) -> Vec<tokio_postgres::Row> {
    tokio::time::timeout(morm_tests::binary::BOUND, session::rows(db, sql))
        .await
        .unwrap_or_else(|_| panic!("{which}: the unnamed run hung: {sql}"))
        .unwrap_or_else(|e| panic!("{which}: {sql}: {e}"))
}

// An unnamed run whose result has a type the connection never looked up
// returns behind PgBouncer, over 20,000 rows. With the caches off (1.20.1,
// or 1.26.1's instance with max_prepared_statements = 0), raw SQL with a
// column of an enum no model reads is prepared and run in a transaction of
// its own, and a second enum's on a later server session finds the driver's
// lookup statements put back; no server session keeps a statement
// afterwards; and a model with a hand-written type read in binary is refused
// with a config error naming the type before anything is sent. With the
// caches on (1.26.1), both the raw read and the model's `.custom_plan()`
// read return. Before S15-14 tokio-postgres looked each type up mid-result
// and never returned.
// covers: T-0349, R-0716, R-1314
#[tokio::test]
async fn an_unnamed_run_of_a_type_never_looked_up_returns_behind_pgbouncer() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(
        &d,
        "DROP TABLE IF EXISTS big; DROP TYPE IF EXISTS mood, never CASCADE;",
    )
    .await;
    simple_rows(&d, &morm_tests::binary::big_table(20_000)).await;
    let (host, port, which) = no_prepared();
    let db = pool(&host, &port, false, 1).await;
    // Each server session answers in turn.
    let mut held = Held::all(&host, &port).await;
    let mut pids = BTreeSet::new();
    for (sql, ty) in [
        (
            "SELECT id, never, pg_backend_pid() FROM big ORDER BY id",
            "never",
        ),
        (
            "SELECT id, mood, pg_backend_pid() FROM big ORDER BY id",
            "mood",
        ),
    ] {
        for i in 0..4 {
            let (rows, free) = held.only(i, raw_rows(&db, sql, which)).await;
            assert_eq!(rows.len(), 20_000, "{which}");
            assert_eq!(rows[0].columns()[1].type_().name(), ty, "{which}");
            assert_eq!(rows[0].get::<_, i32>(2), free, "{which}");
            pids.insert(free);
        }
    }
    held.let_go().await;
    assert!(pids.len() >= 2, "{which}: {pids:?}");
    // No server session keeps a statement these runs prepared.
    let mut seen = BTreeSet::new();
    for _ in 0..20 {
        seen.extend(sessions(&db, 1, 5).await);
        if server_pids(&seen) >= SERVER_POOL {
            break;
        }
    }
    assert!(
        seen.iter().all(|(_, prepared)| *prepared == 0),
        "{which}: a server session keeps a statement: {seen:?}"
    );
    // The model is refused, naming the type, before anything is sent.
    db.__runs();
    let refused = db
        .select::<P15Big>()
        .filter()
        .custom_plan()
        .all()
        .fetch()
        .await;
    match refused {
        Err(morm::Error::Config { message }) => {
            assert!(message.contains("`mood`"), "{which}: {message}")
        }
        other => panic!("{which}: {other:?}"),
    }
    assert!(db.__runs().is_empty(), "{which}: nothing was sent");
    db.close().await;
    if caches_off() {
        return;
    }
    let db = pool_on_target(true).await;
    let rows = raw_rows(&db, "SELECT id, never FROM big ORDER BY id", "1.26.1").await;
    assert_eq!(rows.len(), 20_000);
    let read = db
        .select::<P15Big>()
        .filter()
        .custom_plan()
        .order()
        .all()
        .fetch();
    let big = tokio::time::timeout(morm_tests::binary::BOUND, read)
        .await
        .expect("1.26.1: the unnamed run hung")
        .unwrap();
    assert_eq!(big.len(), 20_000);
    assert_eq!(big[0].mood.0, "glad");
    db.close().await;
}

/// A `String` on a column that isn't `text` by the time it's read.
#[model(table = "p15_tagged")]
pub struct P15Tagged {
    #[col(pk)]
    pub id: i64,
    pub tag: String,
}

// A `text` column that becomes `citext` or an enum under a running build,
// through each PgBouncer, over 20,000 rows, for a read already run and a
// `.custom_plan()` one, and raw SQL. With the caches on (1.26.1) a list
// returns the rows, or the decoder's error for an enum; with them off
// (1.20.1, and 1.26.1 keeping prepared statements and not) each list is an
// error naming the column, and the client's next call gets a new connection. Raw SQL returns
// either way, a wrong statement keeps its own error and position, and no
// server session of a PgBouncer that keeps none is left with a statement.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_changed_column_and_raw_sql_never_hang_behind_pgbouncer() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    let (host, port, which) = no_prepared();
    // With the caches, and whether PgBouncer keeps prepared statements.
    let mut modes = vec![(false, false, (host, port), which)];
    if !caches_off() {
        modes.push((true, true, target_address(), "1.26.1"));
        modes.push((false, true, target_address(), "1.26.1, caches off"));
    }
    let bound = morm_tests::binary::BOUND;
    for (caches, keeps, (host, port), which) in modes {
        for to in ["public.citext", "p15_label"] {
            simple_rows(
                &d,
                "CREATE EXTENSION IF NOT EXISTS citext SCHEMA public;
                 DROP TABLE IF EXISTS p15_tagged; DROP TYPE IF EXISTS p15_label;
                 CREATE TYPE p15_label AS ENUM ('new', 'old');
                 CREATE TABLE p15_tagged (id int8 PRIMARY KEY, tag text NOT NULL);
                 INSERT INTO p15_tagged SELECT i, CASE i % 2 WHEN 0 THEN 'new' ELSE 'old' END
                     FROM generate_series(1, 20000) i",
            )
            .await;
            let db = if caches {
                pool_on_target(true).await
            } else {
                pool(&host, &port, false, 2).await
            };
            let missing = missing_statements();
            let list = async |custom: bool| {
                let q = db.select::<P15Tagged>().filter();
                let read = async {
                    if custom {
                        q.custom_plan().order().all().fetch().await
                    } else {
                        q.order().all().fetch().await
                    }
                };
                tokio::time::timeout(bound, read)
                    .await
                    .unwrap_or_else(|_| panic!("{which}, to {to}: the read hung"))
            };
            for _ in 0..6 {
                assert_eq!(list(false).await.unwrap().len(), 20_000, "{which}");
            }
            simple_rows(
                &d,
                &format!("ALTER TABLE p15_tagged ALTER tag TYPE {to} USING tag::{to}"),
            )
            .await;
            for custom in [false, true, false, true] {
                let what = format!("{which}, to {to}, custom plan: {custom}");
                match (caches, to, list(custom).await) {
                    (false, _, Err(morm::Error::SchemaMismatch(found))) => {
                        assert_eq!(found[0].column.as_deref(), Some("tag"), "{what}");
                    }
                    (true, "public.citext", Ok(rows)) => {
                        assert_eq!((rows.len(), &*rows[1].tag), (20_000, "new"), "{what}");
                    }
                    (true, "p15_label", Err(morm::Error::Postgres(e))) => {
                        assert!(e.to_string().contains("column"), "{what}: {e}");
                    }
                    (.., other) => panic!("{what}: {:?}", other.map(|r| r.len())),
                }
            }
            let mut pids = BTreeSet::new();
            let mut held = Held::all(&host, &port).await;
            for i in 0..6 {
                // Of a type this connection hasn't met, the first time: the
                // driver's lookup statements are on the session under their
                // own names only where PgBouncer keeps none (S15-38).
                let sql = "/* a /* b */ c */ SELECT tag, pg_backend_pid() FROM p15_tagged";
                let (rows, free) = held.only(i, raw_rows(&db, sql, which)).await;
                assert_eq!(rows.len(), 20_000, "{which}");
                let pid = rows[0].get::<_, i32>(1);
                // With the caches on the prepare and the run are two turns,
                // both on the one free session.
                assert_eq!(pid, free, "{which}");
                pids.insert(pid);
            }
            held.let_go().await;
            assert!(pids.len() >= 2, "{which}: {pids:?}");
            let wrong = session::rows(&db, "SELECT nosuch FROM p15_tagged").await;
            let Err(morm::Error::Postgres(e)) = wrong else {
                panic!("{which}: {wrong:?}");
            };
            let e = e.as_db_error().unwrap();
            assert_eq!(e.code().code(), "42703", "{which}");
            assert_eq!(
                e.position(),
                Some(&tokio_postgres::error::ErrorPosition::Original(8)),
                "{which}"
            );
            if keeps && !caches {
                // Nothing was asked of a session that it doesn't have.
                assert_eq!(missing_statements(), missing, "{which}");
            }
            if !keeps {
                let mut seen = BTreeSet::new();
                for _ in 0..20 {
                    seen.extend(sessions(&db, 1, 5).await);
                    if server_pids(&seen) >= SERVER_POOL {
                        break;
                    }
                }
                assert!(
                    seen.iter().all(|(_, prepared)| *prepared == 0),
                    "{which}: a server session keeps a statement: {seen:?}"
                );
            }
            db.close().await;
        }
    }
    simple_rows(&d, "DROP TABLE p15_tagged; DROP TYPE p15_label").await;
}

/// How many times the server said a prepared statement isn't there.
fn missing_statements() -> usize {
    let log = morm_tests::server_log();
    let missing = |l: &&str| l.contains("prepared statement") && l.contains("does not exist");
    log.lines().filter(missing).count()
}

// Raw SQL through each PgBouncer, the caches off and on, before and after a
// column is added and another changes type: every run is right, on every
// server session and from a pool opened after, `SELECT *` and a write's
// `RETURNING *` alike, though 1.26.1 still has the statement it planned for
// an earlier run of a cached read. Each takes the round trips the README
// says, and the server never reports a missing statement. Before S15-28's
// fix every run after the change failed with `0A000` behind 1.26.1 with the
// caches off, and each took six round trips there.
// covers: T-0350, R-0716
#[tokio::test]
async fn raw_sql_survives_a_schema_change_behind_every_pgbouncer() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    for setup in Setup::all() {
        let which = setup.which;
        simple_rows(
            &d,
            "DROP TABLE IF EXISTS p15_raw;
             CREATE TABLE p15_raw (id int8, n int4 NOT NULL DEFAULT 7);
             INSERT INTO p15_raw VALUES (1)",
        )
        .await;
        let missing = missing_statements();
        let (proxy, db) = setup.proxied().await;
        let trips = if setup.caches { 2 } else { 4 };
        let read = "SELECT * FROM p15_raw WHERE id = 1";
        let write = "INSERT INTO p15_raw(id) VALUES (2) RETURNING *";
        let check = async |db: &Db, columns: usize, n: &str| {
            let mut held = Held::all(&setup.host, &setup.port).await;
            for i in 0..6 {
                for sql in [read, write] {
                    let (rows, _) = held.only(i, proxy.trips(raw_rows(db, sql, which))).await;
                    let (rows, took) = rows;
                    assert_eq!(rows.len(), 1, "{which}: {sql}");
                    assert_eq!(rows[0].columns().len(), columns, "{which}: {sql}");
                    assert_eq!(rows[0].columns()[1].type_().name(), n, "{which}: {sql}");
                    assert_eq!(took, trips, "{which}: {sql}");
                }
            }
            held.let_go().await;
        };
        check(&db, 2, "int4").await;
        simple_rows(&d, "ALTER TABLE p15_raw ADD more text").await;
        check(&db, 3, "int4").await;
        simple_rows(&d, "ALTER TABLE p15_raw ALTER n TYPE int8").await;
        check(&db, 3, "int8").await;
        db.close().await;
        let later = pool("127.0.0.1", &proxy.port.to_string(), setup.caches, 1).await;
        check(&later, 3, "int8").await;
        later.close().await;
        assert_eq!(missing_statements(), missing, "{which}");
    }
    simple_rows(&d, "DROP TABLE p15_raw").await;
}

/// Two numbers whose columns change type under a cached read.
#[model(table = "p15_num")]
pub struct P15Num {
    #[col(pk)]
    pub id: i64,
    pub n: i32,
    pub x: f64,
}

// An app's cached statement keeps its place on every server session through
// 900 raw statements, all different, and as many unnamed runs of morm's own:
// PgBouncer keeps 200 on a session, and none of these takes one. So a type
// changed after them is still met as `0A000`, which has the statement
// prepared again: an integer widened is read right every time, and a number
// that's no longer a float is an error every time, never another number.
// Before S15-29's fix the raw runs pushed the statement out, PgBouncer
// prepared it afresh, and every read decoded by the old type.
// covers: T-0350, R-0716
#[tokio::test]
async fn raw_sql_pushes_no_cached_statement_out_of_pgbouncer() {
    if caches_off() {
        return;
    }
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    let setup = Setup::all().pop().unwrap();
    assert!(setup.caches);
    for change in ["n TYPE int8", "x TYPE int8"] {
        simple_rows(
            &d,
            "DROP TABLE IF EXISTS p15_num;
             CREATE TABLE p15_num (id int8 PRIMARY KEY, n int4 NOT NULL, x float8 NOT NULL);
             INSERT INTO p15_num VALUES (1, 5, 7)",
        )
        .await;
        reconnect().await;
        let db = setup.pool().await;
        let mut held = Held::all(&setup.host, &setup.port).await;
        for i in 0..SERVER_POOL {
            for _ in 0..2 {
                let (one, _) = held.only(i, db.get::<P15Num>(1)).await;
                assert_eq!(one.unwrap().unwrap().n, 5);
            }
        }
        held.let_go().await;
        for i in 0..900 {
            assert_eq!(
                session::one(&db, &format!("SELECT {i} AS a{i}")).await,
                i.to_string()
            );
            if i % 10 == 0 {
                let q = db.select::<P15Num>().filter().custom_plan();
                assert_eq!(q.all().fetch().await.unwrap()[0].n, 5);
            }
        }
        // Each session has it, and nothing of the runs above.
        let mut held = Held::all(&setup.host, &setup.port).await;
        for i in 0..SERVER_POOL {
            let sql = "SELECT count(*) FILTER (WHERE statement LIKE '%\"p15_num\"%'),
                              count(*) FILTER (WHERE statement LIKE 'SELECT % AS a%')
                       FROM pg_prepared_statements";
            let (rows, _) = held.only(i, raw_rows(&db, sql, setup.which)).await;
            let found: (i64, i64) = (rows[0].get(0), rows[0].get(1));
            assert_eq!(found, (1, 0), "{change}: session {i}");
        }
        held.let_go().await;
        simple_rows(&d, &format!("ALTER TABLE p15_num ALTER {change}")).await;
        for _ in 0..40 {
            match (change, db.get::<P15Num>(1).await) {
                ("n TYPE int8", Ok(Some(one))) => assert_eq!((one.n, one.x), (5, 7.0)),
                ("x TYPE int8", Err(morm::Error::Postgres(e))) => {
                    assert!(e.to_string().contains("column"), "{e}");
                }
                (_, other) => panic!("{change}: {:?}", other.map(|o| o.map(|r| (r.n, r.x)))),
            }
        }
        db.close().await;
    }
    simple_rows(&d, "DROP TABLE p15_num").await;
}

// A type changed between an unnamed run's describe and its run, which then
// reaches another server session: with the caches on, each value is read by
// the type it has now, and a type this connection has never met is an error
// naming the column, after which the same call reads it. With them off both
// are on one session in one transaction, whose lock has the change wait.
// Before S15-30's fix the second session prepared the text afresh, and the
// bytes of a `bigint` were read as a `double precision`.
// covers: T-0350, R-0716
#[tokio::test]
async fn a_type_changed_while_a_run_moves_to_another_session_is_read_by_the_new_one() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(
        &d,
        "CREATE EXTENSION IF NOT EXISTS citext SCHEMA public; SET lock_timeout = '300ms'",
    )
    .await;
    for setup in Setup::all() {
        let (proxy, db) = setup.proxied().await;
        for (from, value, to, using) in [
            ("float8", "42", "int8", "a::int8"),
            (
                "time",
                "'03:04:05'",
                "timestamptz",
                "'2001-02-03 04:05:06+00'",
            ),
            ("text", "'x'", "public.citext", "a::public.citext"),
        ] {
            let which = format!("{}, {from} to {to}", setup.which);
            simple_rows(
                &d,
                &format!(
                    "DROP TABLE IF EXISTS p15_moved; CREATE TABLE p15_moved (a {from});
                     INSERT INTO p15_moved VALUES ({value})"
                ),
            )
            .await;
            let sql = "SELECT a, pg_backend_pid() FROM p15_moved";
            let held = Held::all(&setup.host, &setup.port).await;
            held.free(0).await;
            let alter = format!("ALTER TABLE p15_moved ALTER a TYPE {to} USING {using}");
            let meanwhile = async {
                let altered = d.simple_query(&alter).await.map(drop);
                if setup.caches {
                    // The run finds only the second session free.
                    held.retake(0).await;
                    held.free(1).await;
                }
                altered
            };
            let call = proxy.between(session::rows(&db, sql), meanwhile);
            let (rows, altered) = tokio::time::timeout(morm_tests::binary::BOUND, call)
                .await
                .unwrap_or_else(|_| panic!("{which}: hung"));
            if !setup.caches {
                let e = altered.expect_err("the run's lock holds it");
                assert_eq!(e.code().unwrap().code(), "55P03", "{which}");
                let rows = rows.unwrap();
                assert_eq!(rows[0].columns()[0].type_().name(), from, "{which}");
                held.let_go().await;
                continue;
            }
            altered.unwrap();
            let rows = match (to, rows) {
                ("public.citext", Err(morm::Error::SchemaMismatch(found))) => {
                    assert_eq!(found[0].column.as_deref(), Some("a"), "{which}");
                    assert!(found[0].problem.contains("its type changed"), "{which}");
                    raw_rows(&db, sql, &which).await
                }
                (_, rows) => rows.unwrap_or_else(|e| panic!("{which}: {e}")),
            };
            assert_eq!(rows[0].get::<_, i32>(1), held.0[1].1, "{which}");
            let ty = rows[0].columns()[0].type_();
            assert_eq!(ty.name(), to.trim_start_matches("public."), "{which}");
            match to {
                "int8" => assert_eq!(rows[0].get::<_, i64>(0), 42, "{which}"),
                "timestamptz" => {
                    let at: std::time::SystemTime = rows[0].get(0);
                    let secs = at.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
                    assert_eq!(secs, 981_173_106, "{which}");
                }
                _ => assert_eq!(rows[0].get::<_, String>(0), "x", "{which}"),
            }
            held.let_go().await;
        }
        db.close().await;
    }
    simple_rows(&d, "DROP TABLE p15_moved").await;
}

// A `CALL` or a `DO` that commits a row and then fails runs once behind each
// PgBouncer, the caches off and on, whether its error is its own statement's
// `0A000` or one other statements are run again after.
// covers: T-0352, R-0716, R-0718, R-0983
#[tokio::test]
async fn a_call_that_committed_is_never_run_again_behind_pgbouncer() {
    let _serial = SERIAL.lock().await;
    let d = direct().await;
    simple_rows(
        &d,
        "DROP TABLE IF EXISTS p15_done, p15_alt;
         CREATE TABLE p15_done (a int); CREATE TABLE p15_alt (a int)",
    )
    .await;
    let raise = |m: &str| format!("RAISE '{m}' USING ERRCODE = 'XX000';");
    let bodies = [
        "EXECUTE 'PREPARE p15_q AS SELECT * FROM p15_alt'; ALTER TABLE p15_alt ADD b int;
         BEGIN EXECUTE 'EXECUTE p15_q';
         EXCEPTION WHEN feature_not_supported THEN
             DEALLOCATE p15_q; ALTER TABLE p15_alt DROP b; RAISE;
         END;"
            .to_owned(),
        raise("could not open relation with OID 1"),
        raise("cache lookup failed for type 1"),
    ]
    .map(|fails| format!("BEGIN INSERT INTO p15_done VALUES (1); COMMIT; {fails} END"));
    for setup in Setup::all() {
        let db = setup.pool().await;
        for body in &bodies {
            simple_rows(
                &d,
                &format!("CREATE OR REPLACE PROCEDURE p15_once() LANGUAGE plpgsql AS $$ {body} $$"),
            )
            .await;
            for sql in ["CALL p15_once()", &format!("DO $$ {body} $$")] {
                for cache in [Cache::None, Cache::Statement] {
                    let what = format!("{}, {cache:?}: {sql}", setup.which);
                    simple_rows(&d, "TRUNCATE p15_done").await;
                    let run = session::query(&db, sql, &(), cache).await;
                    assert!(
                        matches!(run, Err(morm::Error::Postgres(_))),
                        "{what}: {run:?}"
                    );
                    let n = simple_rows(&d, "SELECT count(*) FROM p15_done").await;
                    assert_eq!(n[0].get(0), Some("1"), "{what}");
                }
            }
        }
        db.close().await;
    }
    simple_rows(&d, "DROP PROCEDURE p15_once; DROP TABLE p15_done, p15_alt").await;
}
