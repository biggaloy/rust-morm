//! A pool's bound on its server processes, `max`, and one more while a stale
//! session's replacement is open beside it (R-0981, R-0650), with processes
//! that end only when the test says ([`Exit`]) and with quick ones.

use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use morm::{Cache, Db, Error};
use morm_core::warn::Capture;
use morm_tests::scene::{PLAIN, Scene, scene};
use morm_tests::session;
use morm_tests::wait::{self, Exit, Gate};
use tokio_postgres::Client;

/// A function that fails as a stale session does on every connection, by
/// stored text, so a call of it on an old connection replaces it, and asks
/// for no *replace* action.
const F_BAD: &str = "CREATE TYPE st AS ENUM ('a'); \
     CREATE TABLE bad (v text); INSERT INTO bad VALUES ('_morm_retired_x'); \
     CREATE FUNCTION f_bad() RETURNS text LANGUAGE plpgsql AS \
     $$ DECLARE v st; BEGIN SELECT b.v INTO v FROM bad b; RETURN v::text; END $$";

async fn setup(name: &str) -> Scene {
    let s = scene(&format!("exits_{name}"), None).await;
    s.sql(F_BAD).await;
    Exit::setup(&s.client().await).await;
    s
}

async fn pid(db: &Db) -> morm::Result<i32> {
    let rows = session::rows(db, "SELECT pg_backend_pid()").await?;
    Ok(rows[0].get(0))
}

/// `n` connections of `db`, each having run `hold_exit()`; their pids.
async fn warm(s: &Scene, db: &Db, n: usize) -> Vec<i32> {
    let sql = format!("SELECT pg_backend_pid(), hold_exit() FROM {}", Gate::WAIT);
    let calls = futures_util::future::join_all((0..n).map(|_| session::rows(db, &sql)));
    let rows = Gate::new(s.client().await).together(n, calls).await;
    rows.into_iter().map(|r| r.unwrap()[0].get(0)).collect()
}

/// [`warm`], with each one's exit held.
async fn held(s: &Scene, db: &Db, n: usize) -> Vec<Exit> {
    let mut exits = Vec::new();
    for pid in warm(s, db, n).await {
        exits.push(Exit::held(s.client().await, pid).await);
    }
    exits
}

/// The pid of the one session that runs [`Exit::stopping_at`]'s statement.
async fn stopped(client: &Client) -> i32 {
    let sql = "SELECT pid FROM pg_stat_activity WHERE datname = current_database() \
               AND query LIKE 'DO $$%'";
    let rows = morm_tests::simple_rows(client, sql).await;
    assert_eq!(rows.len(), 1);
    rows[0].get(0).unwrap().parse().unwrap()
}

/// How many server processes morm has on `s`'s database, those on their way
/// out among them.
async fn count(s: &Scene, client: &Client) -> i64 {
    let sql = format!(
        "SELECT count(*) FROM pg_stat_activity WHERE datname = '{}' \
         AND backend_type = 'client backend' AND application_name <> '{PLAIN}'",
        s.name
    );
    morm_tests::simple_rows(client, &sql).await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap()
}

/// The most of them there at once, looked at again and again until it ends. A
/// process leaves `pg_stat_activity` before its socket closes, so there are
/// never more than the pool knows of. One look reads the processes one by one,
/// so it can show one that ended and the one opened after it: only those that
/// two looks in a row both show were there at once for certain.
struct Peak {
    peak: Arc<AtomicI64>,
    task: tokio::task::JoinHandle<()>,
}

impl Peak {
    async fn watch(s: &Scene) -> Peak {
        let peak = Arc::new(AtomicI64::new(0));
        let (seen, client) = (Arc::clone(&peak), s.client().await);
        let name = s.name.clone();
        let sql = format!(
            "SELECT pid FROM pg_stat_activity WHERE datname = '{name}' \
             AND backend_type = 'client backend' AND application_name <> '{PLAIN}'"
        );
        let task = tokio::spawn(async move {
            let mut before = HashSet::new();
            loop {
                let rows = morm_tests::simple_rows(&client, &sql).await;
                let now: HashSet<String> =
                    rows.iter().map(|r| r.get(0).unwrap().to_owned()).collect();
                let both = now.intersection(&before).count();
                seen.fetch_max(both as i64, Ordering::SeqCst);
                before = now;
            }
        });
        Peak { peak, task }
    }

    fn end(self) -> i64 {
        self.task.abort();
        self.peak.load(Ordering::SeqCst)
    }
}

/// The room the process's budget has for momentary extras now. An extra goes
/// back once the old connection's socket closes, a moment after its process
/// has left `pg_stat_activity`, so a count of processes doesn't show it.
fn room(db: &Db) -> usize {
    let mut n = 0;
    while morm::__private::take_extra(db) {
        n += 1;
    }
    for _ in 0..n {
        morm::__private::give_extra(db);
    }
    n
}

/// Runs `call` for a while: it must still be waiting after it.
async fn still_waits<F: Future>(what: &str, call: Pin<&mut F>) {
    let r = tokio::time::timeout(Duration::from_millis(200), call).await;
    assert!(r.is_err(), "{what}: ended");
}

/// The exits that have begun, taken out of `exits`, once there's one.
async fn begun(exits: &mut Vec<Exit>) -> Exit {
    let mut found = None;
    wait::until("an old connection's process on its way out", async || {
        for (i, exit) in exits.iter().enumerate() {
            if exit.has_begun().await {
                found = Some(i);
            }
        }
        found.is_some()
    })
    .await;
    exits.remove(found.unwrap())
}

/// Waits until a statement of `db`'s has made its table and stopped at
/// `gate`, and holds its session's exit: the session is still in use.
async fn in_use(s: &Scene, gate: &Gate) -> Exit {
    gate.reached(1).await;
    let pid = stopped(&s.client().await).await;
    Exit::held(s.client().await, pid).await
}

/// How many reads of `<n>` wait for a lock on `pg_description`. Autovacuum
/// passes over a table it can't lock at once, so none of these is its.
async fn reads_stopped(client: &Client) -> usize {
    let sql = "SELECT count(*) FROM pg_locks WHERE NOT granted \
         AND relation = 'pg_catalog.pg_description'::regclass \
         AND database = (SELECT oid FROM pg_database WHERE datname = current_database())";
    morm_tests::simple_rows(client, sql).await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap()
}

/// A way to the server that holds up logins. A connection made while it's
/// shut gets no answer until it opens, and neither does the server see that
/// connection's end: to morm the login goes on, and the server process stays.
///
/// A lock on a catalog would stop the login in the server, but also, at
/// random, an autovacuum worker, which opens the catalogs as it starts and,
/// before Postgres 18, can't be told from a login there.
struct Door {
    port: u16,
    shut: tokio::sync::watch::Sender<bool>,
    /// Connections on their way through, and those held up.
    through: Arc<AtomicI64>,
    held: Arc<AtomicI64>,
}

impl Door {
    async fn new() -> Door {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let door = Door {
            port: listener.local_addr().unwrap().port(),
            shut: tokio::sync::watch::Sender::new(false),
            through: Arc::default(),
            held: Arc::default(),
        };
        let (shut, through, held) = (
            door.shut.clone(),
            Arc::clone(&door.through),
            Arc::clone(&door.held),
        );
        tokio::spawn(async move {
            loop {
                let (client, _) = listener.accept().await.unwrap();
                through.fetch_add(1, Ordering::SeqCst);
                let (shut, through, held) = (shut.subscribe(), through.clone(), held.clone());
                tokio::spawn(async move {
                    Door::pass(client, shut, &held).await;
                    through.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        door
    }

    async fn pass(
        client: tokio::net::TcpStream,
        mut shut: tokio::sync::watch::Receiver<bool>,
        held: &AtomicI64,
    ) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt, copy};
        let (dir, port) = &morm_tests::endpoints().socket;
        let server = tokio::net::UnixStream::connect(dir.join(format!(".s.PGSQL.{port}")));
        let server = server.await.unwrap();
        let (mut from_client, mut to_client) = client.into_split();
        let (mut from_server, mut to_server) = server.into_split();
        let holds = *shut.borrow();
        let mut shut_too = shut.clone();
        let up = async {
            let _ = copy(&mut from_client, &mut to_server).await;
            if holds {
                let _ = shut_too.wait_for(|shut| !shut).await;
            }
            let _ = to_server.shutdown().await;
        };
        let down = async {
            if holds {
                // The whole login's answer, which ends in ReadyForQuery.
                let mut answer = Vec::new();
                while !answer.ends_with(b"Z\0\0\0\x05I") {
                    assert_ne!(from_server.read_buf(&mut answer).await.unwrap(), 0);
                }
                held.fetch_add(1, Ordering::SeqCst);
                let _ = shut.wait_for(|shut| !shut).await;
                held.fetch_sub(1, Ordering::SeqCst);
                let _ = to_client.write_all(&answer).await;
            }
            let _ = copy(&mut from_server, &mut to_client).await;
            let _ = to_client.shutdown().await;
        };
        tokio::join!(up, down);
    }

    /// Holds up the logins from now on.
    fn shut(&self) {
        self.shut.send_replace(true);
    }

    /// Lets all through, those held up too.
    fn open(&self) {
        self.shut.send_replace(false);
    }

    /// Waits until one login is held up, its server process waiting.
    async fn holds_one(&self) {
        wait::until("a login held up", async || {
            self.held.load(Ordering::SeqCst) == 1
        })
        .await;
    }

    /// `config` with the pool's connections going this way.
    fn config(&self, config: &str) -> String {
        let (dir, port) = &morm_tests::endpoints().socket;
        let direct = format!("host = \"{}\"\nport = {port}\n", dir.display());
        assert!(config.contains(&direct));
        let here = format!("host = \"127.0.0.1\"\nport = {}\n", self.port);
        config.replace(&direct, &here)
    }
}

/// `[database]` and `[pool]` for `s`, with `connect_timeout` at `timeout`.
fn config(s: &Scene, timeout: &str, pool: &str) -> String {
    s.config(pool).replace(
        "sslmode = ",
        &format!("connect_timeout = \"{timeout}\"\nsslmode = "),
    )
}

/// `processes` for a budget of `n` in each process, and the server's whole
/// one.
async fn processes(client: &Client, n: i64) -> i64 {
    let sql = "SELECT current_setting('max_connections')::int \
         - current_setting('superuser_reserved_connections')::int \
         - coalesce(current_setting('reserved_connections', true), '0')::int - 5";
    let whole: i64 = morm_tests::simple_rows(client, sql).await[0]
        .get(0)
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(whole / (whole / n), n, "a budget of {whole}");
    whole / n
}

// covers: R-0981, T-0311
#[tokio::test]
async fn replacements_one_after_another_never_pass_max_plus_one_however_slow_the_exits() {
    let s = setup("row_a2").await;
    let counter = s.client().await;
    let db = s
        .db("max = 4\nmin = 4\nwait_timeout = \"60s\"\nstale_cooldown = \"60s\"\n")
        .await;
    let mut old = held(&s, &db, 4).await;
    let free = room(&db);
    let peak = Peak::watch(&s).await;
    // Four calls, one on each of the four connections, each let through by a
    // gate of its own.
    let mut gates = Vec::new();
    for k in 0..4 {
        let gate = Gate::numbered(s.client().await, k);
        gate.close().await;
        gates.push(gate);
    }
    let texts: Vec<String> = (0..4)
        .map(|k| format!("SELECT f_bad() FROM {}", Gate::wait_at(k)))
        .collect();
    let mut calls: Vec<_> = texts
        .iter()
        .map(|t| Box::pin(session::query(&db, t, &(), Cache::Statement)))
        .collect();
    tokio::select! {
        _ = futures_util::future::select_all(calls.iter_mut()) => panic!("before its gate"),
        () = async { for gate in &gates { gate.reached(1).await } } => {}
    }
    // The first opens beside its old connection, whose process is slow to
    // exit: the call doesn't wait for that.
    let mut call = calls.remove(0);
    gates[0].open().await;
    wait::within("the first call, not delayed", &mut call)
        .await
        .unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 1);
    let first = begun(&mut old).await;
    assert_eq!(count(&s, &counter).await, 5, "max + 1");
    // While it exits the extra is still its own: the next replacement goes in
    // its slot, and its call waits for its own old process, and only that.
    let mut call = calls.remove(0);
    gates[1].open().await;
    let second = tokio::select! {
        r = &mut call => panic!("its old process hasn't ended: {r:?}"),
        exit = begun(&mut old) => exit,
    };
    still_waits("the second call", call.as_mut()).await;
    assert_eq!(count(&s, &counter).await, 5, "max + 1, not 6");
    tokio::join!(
        async {
            wait::within("the second call", &mut call)
                .await
                .unwrap_err()
        },
        second.let_go()
    );
    assert_eq!(db.pool_stats().stale_replacements, 2);
    // Once the first's process has ended, the extra is free again.
    assert!(first.has_begun().await, "the first is still on its way out");
    first.let_go().await;
    wait::until("the extra given back", async || room(&db) == free).await;
    assert_eq!(count(&s, &counter).await, 4);
    let mut call = calls.remove(0);
    gates[2].open().await;
    wait::within("the third call, not delayed", &mut call)
        .await
        .unwrap_err();
    let third = begun(&mut old).await;
    // A call dropped while it waits in its slot: the slot's next connection
    // waits for that process all the same.
    let call = calls.remove(0);
    gates[3].open().await;
    let fourth = old.pop().unwrap();
    wait::dropped_once(call, fourth.begun()).await;
    assert_eq!(db.pool_stats().size, 3, "its slot is empty");
    let gate = Gate::new(s.client().await);
    let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
    let four = futures_util::future::join_all((0..4).map(|_| session::rows(&db, &sql)));
    gate.close().await;
    let mut four = std::pin::pin!(four);
    tokio::select! {
        r = &mut four => panic!("before the gate: {r:?}"),
        () = gate.reached(3) => {}
    }
    still_waits("the fourth connection", four.as_mut()).await;
    assert_eq!(count(&s, &counter).await, 5);
    let (_, ()) = tokio::join!(
        async {
            tokio::select! {
                r = &mut four => panic!("before the gate: {r:?}"),
                () = gate.reached(4) => {}
            }
        },
        fourth.let_go()
    );
    gate.open().await;
    assert!(four.await.iter().all(Result::is_ok));
    third.let_go().await;
    wait::until("four left", async || count(&s, &counter).await == 4).await;
    assert_eq!(db.pool_stats().size, 4);
    assert!(peak.end() <= 5, "never past max + 1");
}

// covers: R-0981, R-0975, T-0311
#[tokio::test]
async fn after_the_replace_action_a_checkout_waits_for_an_old_process_to_end() {
    let s = setup("replace").await;
    let counter = s.client().await;
    let db = s.db("max = 4\nmin = 4\nwait_timeout = \"60s\"\n").await;
    let mut old = held(&s, &db, 4).await;
    let peak = Peak::watch(&s).await;
    db.__raise_generation();
    // One call finds all four stale and closes them; it opens its new
    // connection only once one of their processes has ended. Dropped
    // meanwhile, it leaves the next call to wait the same.
    wait::dropped_once(pid(&db), async {
        for exit in &old {
            exit.begun().await;
        }
    })
    .await;
    let mut new = Vec::new();
    for left in (0..4).rev() {
        // As many calls at once as connections there will be: those open
        // and one more.
        let gate = Gate::new(s.client().await);
        gate.close().await;
        let sql = format!("SELECT pg_backend_pid() FROM {}", Gate::WAIT);
        let calls = futures_util::future::join_all((left..4).map(|_| session::rows(&db, &sql)));
        let mut calls = std::pin::pin!(calls);
        tokio::select! {
            r = &mut calls => panic!("before the gate: {r:?}"),
            () = gate.reached(3 - left) => {}
        }
        still_waits("one more checkout", calls.as_mut()).await;
        assert_eq!(count(&s, &counter).await, 4, "max");
        let exit = old.pop().unwrap();
        tokio::join!(exit.let_go(), async {
            tokio::select! {
                r = &mut calls => panic!("before the gate: {r:?}"),
                () = gate.reached(4 - left) => {}
            }
        });
        gate.open().await;
        new = calls
            .await
            .into_iter()
            .map(|r| r.unwrap()[0].get::<_, i32>(0))
            .collect();
    }
    new.sort_unstable();
    new.dedup();
    assert_eq!(new.len(), 4);
    assert_eq!(db.pool_stats().replaced_stale_generation, 4);
    assert!(peak.end() <= 4, "never past max");
}

// covers: R-0981, R-0636, R-0637, R-0640, T-0311
#[tokio::test]
async fn a_connection_retired_at_a_limit_counts_until_its_process_has_ended() {
    let s = setup("limits").await;
    let counter = s.client().await;
    for (name, pool, old_after) in [
        ("max_queries", "max_queries = 1\n", Duration::ZERO),
        (
            "max_lifetime",
            "max_lifetime = \"100ms\"\n",
            Duration::from_millis(150),
        ),
        ("recycle_when", "", Duration::ZERO),
    ] {
        s.file(&s.config(&format!("max = 1\nwait_timeout = \"60s\"\n{pool}")));
        let options = if name == "recycle_when" {
            Db::options().recycle_when(|c| c.queries >= 1)
        } else {
            Db::options()
        };
        let db = options.connect().await.unwrap();
        {
            // The pool's connection gets its exit held while its one statement
            // runs, and goes over its limit as that ends.
            let gate = Gate::new(s.client().await);
            gate.close().await;
            let sql = Exit::stopping_at(Gate::WAIT);
            let mut busy = std::pin::pin!(session::rows(&db, &sql));
            tokio::select! {
                r = &mut busy => panic!("{name}: before the gate: {r:?}"),
                () = gate.reached(1) => {}
            }
            let pid_of = stopped(&counter).await;
            let exit = Exit::held(s.client().await, pid_of).await;
            tokio::time::sleep(old_after).await;
            gate.open().await;
            busy.await.unwrap();
            exit.begun().await;
            let mut next = std::pin::pin!(pid(&db));
            still_waits(name, next.as_mut()).await;
            assert_eq!(count(&s, &counter).await, 1, "{name}: max");
            let (new, ()) = tokio::join!(next, exit.let_go());
            assert_ne!(new.unwrap(), pid_of, "{name}");
        }
        drop(db);
        wait::until("the pool closed", async || count(&s, &counter).await == 0).await;
    }
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn with_quick_exits_the_bound_holds_in_every_branch() {
    let s = setup("quick").await;
    let db = s.db("max = 4\nmin = 4\nmax_queries = 5\n").await;
    // Retired at a limit and by the replace action: never past max.
    let peak = Peak::watch(&s).await;
    let calls = async |db: &Db, n: usize, sql: &str| {
        futures_util::future::join_all((0..8).map(|_| async {
            for _ in 0..n {
                let _ = session::query(db, sql, &(), Cache::Statement).await;
            }
        }))
        .await;
    };
    for _ in 0..10 {
        calls(&db, 5, "SELECT 1").await;
        db.__raise_generation();
    }
    assert!(peak.end() <= 4, "max");
    drop(db);
    let counter = s.client().await;
    wait::until("the pool closed", async || count(&s, &counter).await == 0).await;
    // And by stale sessions' replacements: never past max + 1. None reaches
    // a limit, so each round finds old connections.
    let db = s.db("max = 4\nmin = 4\nstale_cooldown = \"60s\"\n").await;
    let peak = Peak::watch(&s).await;
    let clock = session::stop_clock(&db);
    for _ in 0..10 {
        calls(&db, 5, "SELECT f_bad()").await;
        // The next epoch, in which every connection open now is old.
        clock.advance(Duration::from_secs(60));
    }
    assert!(peak.end() <= 5, "max + 1");
    assert!(db.pool_stats().stale_replacements > 0);
}

// covers: R-0981, R-0643, T-0311
#[tokio::test]
async fn an_exit_longer_than_wait_timeout_is_waited_for_no_longer() {
    let s = setup("longer").await;
    let counter = s.client().await;
    let wait = Duration::from_millis(500);
    // At a checkout: the one that closed the old connection opens a new one
    // once wait_timeout has passed, past max, as R-0981 says.
    let db = s.db("max = 1\nwait_timeout = \"500ms\"\n").await;
    let exit = held(&s, &db, 1).await.pop().unwrap();
    db.__raise_generation();
    let start = Instant::now();
    let new = pid(&db).await.unwrap();
    assert!(start.elapsed() >= wait, "{:?}", start.elapsed());
    assert!(exit.has_begun().await);
    assert_ne!(new, exit.pid);
    assert_eq!(count(&s, &counter).await, 2, "past max by the slow one");
    exit.let_go().await;
    drop(db);
    // A replacement beside its old connection: the call doesn't wait, and the
    // extra goes back once wait_timeout has passed.
    let db = s
        .db("max = 1\nwait_timeout = \"500ms\"\nstale_cooldown = \"60s\"\nprocesses = 1\n")
        .await;
    let exit = held(&s, &db, 1).await.pop().unwrap();
    let free = room(&db);
    let start = Instant::now();
    session::query(&db, "SELECT f_bad()", &(), Cache::Statement)
        .await
        .unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 1);
    wait::until("the extra given back", async || room(&db) == free).await;
    let after = start.elapsed();
    assert!((wait..wait * 40).contains(&after), "{after:?}");
    assert!(exit.has_begun().await, "its process still on its way out");
    exit.let_go().await;
}

// covers: R-0981, R-0643, T-0311
#[tokio::test]
async fn a_checkouts_waits_for_its_slot_and_for_an_old_process_are_one_wait_timeout() {
    let s = setup("one_wait").await;
    let db = s
        .db("max = 1\nmax_queries = 1\nwait_timeout = \"30s\"\n")
        .await;
    let gate = Gate::new(s.client().await);
    gate.close().await;
    let sql = Exit::stopping_at(Gate::WAIT);
    let mut busy = std::pin::pin!(session::rows(&db, &sql));
    tokio::select! {
        r = &mut busy => panic!("before the gate: {r:?}"),
        () = gate.reached(1) => {}
    }
    let old = stopped(&s.client().await).await;
    let exit = Exit::held(s.client().await, old).await;
    // A call waits a second for the one slot, then for the process of the
    // connection that was in it.
    let start = tokio::time::Instant::now();
    let mut next = std::pin::pin!(pid(&db));
    let waited = tokio::time::timeout(Duration::from_secs(1), next.as_mut()).await;
    assert!(waited.is_err(), "no slot free");
    gate.open().await;
    busy.await.unwrap();
    tokio::select! {
        r = &mut next => panic!("the old process hasn't ended: {r:?}"),
        () = exit.begun() => {}
    }
    // On tokio's clock stopped, which only moves to the next timer.
    tokio::time::pause();
    let r = next.await;
    let waited = start.elapsed();
    tokio::time::resume();
    assert!(matches!(r, Err(Error::PoolBusy)), "{r:?}");
    assert!(
        (Duration::from_secs(30)..Duration::from_millis(30_010)).contains(&waited),
        "{waited:?}"
    );
    exit.let_go().await;
    pid(&db).await.unwrap();
}

// covers: R-0981, R-0650, R-1304, T-0311
#[tokio::test]
async fn a_closed_pool_keeps_the_extra_and_its_share_until_the_old_process_has_ended() {
    let s = setup("closed").await;
    // A budget of 3 for this process.
    let processes = processes(&s.client().await, 3).await;
    let a = s
        .db(&format!(
            "max = 1\nprocesses = {processes}\nwait_timeout = \"60s\"\n\n[pools.b]\nmax = 1\nmin = 1\n"
        ))
        .await;
    let b = a.pool("b").await.unwrap();
    let take = || morm::__private::take_extra(&b);
    let give = || morm::__private::give_extra(&b);
    let exit = held(&s, &a, 1).await.pop().unwrap();
    session::query(&a, "SELECT f_bad()", &(), Cache::Statement)
        .await
        .unwrap_err();
    exit.begun().await;
    assert!(!take(), "a, its extra and b: three of three");
    // Closed, a keeps both, its new connection gone.
    drop(a);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!take(), "the old process hasn't ended");
    exit.let_go().await;
    wait::until("a's extra and share given back", async || {
        let (one, two) = (take(), take());
        for _ in 0..u8::from(one) + u8::from(two) {
            give();
        }
        one && two
    })
    .await;
    // db.close() ends a checkout's wait for an old process.
    let exit = held(&s, &b, 1).await.pop().unwrap();
    b.__raise_generation();
    let mut next = std::pin::pin!(pid(&b));
    tokio::select! {
        r = &mut next => panic!("the old process hasn't ended: {r:?}"),
        () = exit.begun() => {}
    }
    wait::within("db.close()", b.close()).await;
    let r = wait::within("the waiting checkout", next).await;
    assert!(matches!(r, Err(Error::PoolClosed)), "{r:?}");
    exit.let_go().await;
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn an_open_dropped_after_its_login_counts_for_wait_timeout_at_most() {
    let s = setup("open_dropped").await;
    let counter = s.client().await;
    let wait = Duration::from_millis(500);
    // In a pool that reaches several servers each new connection reads <n>
    // before its call gets it, which a lock on pg_description stops.
    let lock = s.client().await;
    let close = "BEGIN; LOCK TABLE pg_catalog.pg_description IN ACCESS EXCLUSIVE MODE";
    let read_stopped = || {
        wait::until("its read of <n> stopped", async || {
            reads_stopped(&counter).await > 0
        })
    };
    let db = s
        .db("max = 1\nservers = \"several\"\nwait_timeout = \"500ms\"\n")
        .await;
    let old = pid(&db).await.unwrap();
    db.__raise_generation();
    morm_tests::simple_rows(&lock, close).await;
    wait::dropped_once(pid(&db), read_stopped()).await;
    let start = Instant::now();
    wait::until("the old process gone", async || {
        count(&s, &counter).await == 1
    })
    .await;
    // That open's process hasn't answered and doesn't: it still counts, and
    // then no longer, and a call opens beside it.
    {
        let mut next = std::pin::pin!(async {
            loop {
                match pid(&db).await {
                    Err(Error::PoolBusy) => {}
                    r => break r,
                }
            }
        });
        tokio::select! {
            r = &mut next => panic!("its read is stopped too: {r:?}"),
            () = wait::until("a call past the stuck open", async || {
                count(&s, &counter).await == 2
            }) => {}
        }
        assert!(start.elapsed() >= wait, "{:?}", start.elapsed());
        morm_tests::simple_rows(&lock, "COMMIT").await;
        assert_ne!(next.await.unwrap(), old);
    }
    drop(db);
    // The same with the extra: a replacement's call dropped during that read.
    let db = s
        .db("max = 1\nservers = \"several\"\nwait_timeout = \"500ms\"\n\
             stale_cooldown = \"60s\"\n")
        .await;
    let pause = morm::__private::pause_extra_open(&db);
    let free = room(&db);
    {
        let mut call = Box::pin(session::query(&db, "SELECT f_bad()", &(), Cache::Statement));
        tokio::select! {
            r = &mut call => panic!("before its replacement opened: {r:?}"),
            () = pause.reached() => {}
        }
        assert_eq!(room(&db), free - 1, "the extra taken");
        morm_tests::simple_rows(&lock, close).await;
        pause.release();
        wait::dropped_once(call, read_stopped()).await;
    }
    let start = Instant::now();
    assert_eq!(room(&db), free - 1, "its process hasn't ended");
    wait::until("the extra given back", async || room(&db) == free).await;
    let after = start.elapsed();
    assert!((wait..wait * 40).contains(&after), "{after:?}");
    read_stopped().await;
    morm_tests::simple_rows(&lock, "COMMIT").await;
    pid(&db).await.unwrap();
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn a_login_cut_off_counts_until_its_process_has_ended() {
    let s = setup("login").await;
    let counter = s.client().await;
    let door = Door::new().await;
    // `wait_timeout` is far longer than the test waits for anything, so what
    // ends here does because its process has ended.
    let pool = "max = 1\nwait_timeout = \"5m\"\nstale_cooldown = \"60s\"\n";
    s.file(&door.config(&config(&s, "1s", pool)));
    let db = Db::connect().await.unwrap();
    db.__raise_generation();
    door.shut();
    // Cut off by connect_timeout: its server process is still there.
    let r = pid(&db).await;
    assert!(matches!(r, Err(Error::Connect(_))), "{r:?}");
    door.holds_one().await;
    assert_eq!(count(&s, &counter).await, 1);
    // Calls after it wait for that process; none starts another.
    let mut next = Box::pin(pid(&db));
    for _ in 0..3 {
        let r = tokio::time::timeout(Duration::from_millis(400), pid(&db)).await;
        assert!(r.is_err(), "{r:?}");
    }
    still_waits("a call after it", next.as_mut()).await;
    assert_eq!(count(&s, &counter).await, 1, "max");
    // It ends once it can go on, its socket closed on morm's side.
    door.open();
    wait::within("the next call", next).await.unwrap();
    drop(db);
    // Cut off as its call is dropped: a checkout's, then a replacement's,
    // which has the extra.
    s.file(&door.config(&config(&s, "60s", pool)));
    let db = Db::connect().await.unwrap();
    db.__raise_generation();
    door.shut();
    wait::dropped_once(pid(&db), door.holds_one()).await;
    let mut next = Box::pin(pid(&db));
    still_waits("a call after it", next.as_mut()).await;
    assert_eq!(count(&s, &counter).await, 1, "max");
    door.open();
    wait::within("the next call", next).await.unwrap();
    let pause = morm::__private::pause_extra_open(&db);
    let free = room(&db);
    {
        let mut call = Box::pin(session::query(&db, "SELECT f_bad()", &(), Cache::Statement));
        tokio::select! {
            r = &mut call => panic!("before its replacement opened: {r:?}"),
            () = pause.reached() => {}
        }
        door.shut();
        pause.release();
        wait::dropped_once(call, door.holds_one()).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(room(&db), free - 1, "the extra's process is in its login");
    door.open();
    wait::until("the extra given back", async || room(&db) == free).await;
}

// covers: R-0643, R-0650, R-0637, T-0311
#[tokio::test]
async fn a_checkout_waiting_for_an_old_process_takes_a_connection_that_comes_back() {
    let s = setup("comes_back").await;
    // Four old processes slow to exit, one of which ends: its successor
    // serves all four calls, one after another.
    let db = s.db("max = 4\nmin = 4\nwait_timeout = \"60s\"\n").await;
    let mut old = held(&s, &db, 4).await;
    let peak = Peak::watch(&s).await;
    db.__raise_generation();
    let mut four = Box::pin(futures_util::future::join_all((0..4).map(|_| pid(&db))));
    tokio::select! {
        r = &mut four => panic!("no old process has ended: {r:?}"),
        () = async { for exit in &old { exit.begun().await } } => {}
    }
    let one = old.pop().unwrap();
    let (pids, ()) = tokio::join!(
        wait::within("four calls on one connection", four),
        one.let_go()
    );
    let pids: Vec<i32> = pids.into_iter().map(Result::unwrap).collect();
    assert!(pids.iter().all(|pid| *pid == pids[0]), "{pids:?}");
    for exit in old {
        assert!(exit.has_begun().await, "still on its way out");
        exit.let_go().await;
    }
    assert!(peak.end() <= 4, "never past max");
    drop(db);
    // One that comes back while a call waits goes to it at once, in place of
    // the one it was to open, and keeps its age.
    s.file(&s.config("max = 2\nmin = 2\nwait_timeout = \"60s\"\n"));
    let ages = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&ages);
    let db = Db::options()
        .recycle_when(move |c| {
            seen.lock().unwrap().push(c.age);
            false
        })
        .connect()
        .await
        .unwrap();
    let exit = {
        let hold = db.hold().await.unwrap();
        let pid = session::rows(&hold, "SELECT pg_backend_pid(), hold_exit()")
            .await
            .unwrap()[0]
            .get(0);
        Exit::held(s.client().await, pid).await
    };
    exit.begun().await;
    let gate = Gate::new(s.client().await);
    let sql = format!("SELECT pg_backend_pid() FROM {}", Gate::WAIT);
    let mut used = Vec::new();
    for stale in [false, true] {
        gate.close().await;
        let mut busy = Box::pin(session::rows(&db, &sql));
        tokio::select! {
            r = &mut busy => panic!("before the gate: {r:?}"),
            () = gate.reached(1) => {}
        }
        let mut next = Box::pin(pid(&db));
        still_waits("a call with both in use", next.as_mut()).await;
        if stale {
            // Behind the generation as it comes back, it's replaced.
            db.__raise_generation();
        }
        gate.open().await;
        let came_back: i32 = busy.await.unwrap()[0].get(0);
        let next = wait::within("the waiting call", next).await.unwrap();
        assert_eq!(next != came_back, stale);
        used.push(came_back);
    }
    assert_eq!(used[0], used[1]);
    assert_eq!(db.pool_stats().replaced_stale_generation, 1);
    assert!(exit.has_begun().await, "still on its way out");
    exit.let_go().await;
    let ages = ages.lock().unwrap();
    assert!(ages.len() >= 3 && ages[..3].is_sorted(), "{ages:?}");
}

/// A call checks out a second time while another waits for a place: dropped as
/// its new connection opens, or with that one open.
async fn second_checkout(name: &str, dropped: bool) {
    let s = setup(name).await;
    let counter = s.client().await;
    let door = Door::new().await;
    s.file(&door.config(&s.config("max = 3\nwait_timeout = \"5m\"\n")));
    let db = Db::connect().await.unwrap();
    warm(&s, &db, 3).await;
    // One connection's process is slow to exit and keeps its place.
    let exit = {
        let hold = db.hold().await.unwrap();
        let rows = session::rows(&hold, "SELECT pg_backend_pid()").await;
        let pid = rows.unwrap()[0].get(0);
        Exit::held(s.client().await, pid).await
    };
    exit.begun().await;
    // Of the two left, the one a call takes second has died, so it opens
    // another in its place, and that login is held up.
    let first = pid(&db).await.unwrap();
    let dead = format!(
        "SELECT pid FROM pg_stat_activity WHERE datname = current_database() \
         AND backend_type = 'client backend' AND application_name <> '{PLAIN}' \
         AND pid NOT IN ({first}, {})",
        exit.pid
    );
    let dead = morm_tests::simple_rows(&counter, &dead).await;
    assert_eq!(dead.len(), 1);
    let through = door.through.load(Ordering::SeqCst);
    wait::end_backend(&counter, dead[0].get(0).unwrap().parse().unwrap()).await;
    wait::until("the dead connection's socket closed", async || {
        door.through.load(Ordering::SeqCst) < through
    })
    .await;
    // That close is in morm's socket: a turn for the task that reads it.
    tokio::time::sleep(Duration::from_millis(20)).await;
    door.shut();
    let mut again = Box::pin(morm::__private::checkout_again(&db));
    tokio::select! {
        r = &mut again => panic!("before its login was held up: {r:?}"),
        () = door.holds_one() => {}
    }
    // All three places are taken, so the next call waits.
    let mut waiting = Box::pin(pid(&db));
    still_waits("a call with no place", waiting.as_mut()).await;
    let gate = Gate::new(s.client().await);
    gate.close().await;
    let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
    let mut later = Box::pin(session::rows(&db, &sql));
    // Dropped then, or once it has the new one, the first call gives back the
    // connection it held. A later call that asks at once doesn't get it ahead
    // of the waiting one.
    if dropped {
        drop(again);
    } else {
        door.open();
        wait::within("the second checkout", again).await.unwrap();
    }
    tokio::select! {
        biased;
        r = &mut later => panic!("before the gate: {r:?}"),
        r = wait::within("the waiting call", &mut waiting) => assert_eq!(r.unwrap(), first),
        // Once the first call has finished, its new connection is free too,
        // and the later call may have that one before this one's done.
        () = gate.reached(1), if dropped => panic!("a later call got it"),
    }
    gate.open().await;
    wait::within("the later call", later).await.unwrap();
    door.open();
    exit.let_go().await;
}

// covers: R-0643, R-0650, R-1246
#[tokio::test]
async fn a_second_checkout_dropped_as_it_opens_gives_its_connection_to_the_waiting_call() {
    second_checkout("second_dropped", true).await;
}

// covers: R-0643, R-0650, R-1246
#[tokio::test]
async fn a_second_checkout_that_opens_another_gives_the_first_to_the_waiting_call() {
    second_checkout("second_opened", false).await;
}

// covers: R-0650, R-0981, R-0652, T-0311
#[tokio::test]
async fn a_pool_opened_again_waits_for_the_closed_ones_share_and_gets_its_max() {
    let s = setup("reopened").await;
    let counter = s.client().await;
    let processes = processes(&counter, 6).await;
    let settings = |wait: &str| {
        format!(
            "max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n\
             stale_cooldown = \"60s\"\n"
        )
    };
    // Four and the extra of a budget of 6: one is left while the old process
    // is on its way out.
    let replaced = async |db: &Db| {
        let exit = held(&s, db, 1).await.pop().unwrap();
        session::query(db, "SELECT f_bad()", &(), Cache::Statement)
            .await
            .unwrap_err();
        exit.begun().await;
        exit
    };
    for dropped in [true, false] {
        let old = s.db(&settings("60s")).await;
        let exit = replaced(&old).await;
        // db.close() gives the share back too, with the Db still there.
        old.close().await;
        let old = (!dropped).then_some(old);
        let capture = Capture::start();
        let mut again = Box::pin(Db::connect());
        still_waits("the pool opened again", again.as_mut()).await;
        let (db, ()) = tokio::join!(wait::within("its start", again), exit.let_go());
        assert_eq!(db.unwrap().__limits().1, 4);
        assert_eq!(capture.finish(), Vec::<String>::new());
        drop(old);
    }
    // An exit longer than the closed pool's wait_timeout is waited for no
    // longer than that.
    let old = s.db(&settings("500ms")).await;
    let exit = replaced(&old).await;
    drop(old);
    s.file(&s.config(&settings("60s")));
    let db = wait::within("its start", Db::connect()).await.unwrap();
    assert_eq!(db.__limits().1, 4);
    assert!(exit.has_begun().await, "its process still on its way out");
    exit.let_go().await;
}

// covers: R-0643, R-0653, T-0311
#[tokio::test]
async fn too_many_clients_is_retried_within_the_same_wait_timeout_or_until_one_comes_back() {
    let s = setup("one_wait_53300").await;
    let admin = s.client().await;
    let role = "morm_exits_limited";
    for sql in [
        format!("DROP ROLE IF EXISTS {role}"),
        format!("CREATE ROLE {role} LOGIN"),
    ] {
        morm_tests::simple_rows(&admin, &sql).await;
    }
    let user = format!("user = \"{}\"", morm_tests::endpoints().user);
    let connect = async |pool: &str| {
        let config = s.config(pool);
        s.file(&config.replace(&user, &format!("user = \"{role}\"")));
        Db::connect().await.unwrap()
    };
    let db = connect("max = 1\nmax_queries = 1\nwait_timeout = \"4s\"\n").await;
    let gate = Gate::new(s.client().await);
    gate.close().await;
    let sql = format!("SELECT 1 FROM {}", Gate::WAIT);
    let mut busy = Box::pin(session::rows(&db, &sql));
    tokio::select! {
        r = &mut busy => panic!("before the gate: {r:?}"),
        () = gate.reached(1) => {}
    }
    let limit = format!("ALTER ROLE {role} CONNECTION LIMIT 0");
    morm_tests::simple_rows(&admin, &limit).await;
    // Three of its four seconds go by for its slot, and the server then has
    // room for none: with four more for that it would take seven.
    let start = Instant::now();
    let mut next = Box::pin(pid(&db));
    let r = tokio::time::timeout(Duration::from_secs(3), next.as_mut()).await;
    assert!(r.is_err(), "no slot free: {r:?}");
    gate.open().await;
    busy.await.unwrap();
    let r = next.await;
    let waited = start.elapsed();
    let Err(Error::Connect(e)) = &r else {
        panic!("{r:?}");
    };
    assert_eq!(e.code().map(|c| c.code()), Some("53300"), "{e}");
    assert!(waited < Duration::from_secs(7), "{waited:?}");
    drop(db);
    // While it retries, it takes a connection that comes back.
    let limit = format!("ALTER ROLE {role} CONNECTION LIMIT 1");
    morm_tests::simple_rows(&admin, &limit).await;
    wait::until("the role's sessions gone", async || {
        count(&s, &admin).await == 0
    })
    .await;
    let db = connect("max = 2\nwait_timeout = \"60s\"\n").await;
    gate.close().await;
    let sql = format!("SELECT pg_backend_pid() FROM {}", Gate::WAIT);
    let mut busy = Box::pin(session::rows(&db, &sql));
    tokio::select! {
        r = &mut busy => panic!("before the gate: {r:?}"),
        () = gate.reached(1) => {}
    }
    let mut next = Box::pin(pid(&db));
    still_waits("a call with no room on the server", next.as_mut()).await;
    gate.open().await;
    let came_back: i32 = busy.await.unwrap()[0].get(0);
    assert_eq!(wait::within("it", next).await.unwrap(), came_back);
    drop(db);
    wait::until("the role's sessions gone", async || {
        count(&s, &admin).await == 0
    })
    .await;
    morm_tests::simple_rows(&admin, &format!("DROP ROLE {role}")).await;
}

// covers: R-0981, R-0650, T-0311
#[tokio::test]
async fn a_replacement_in_its_slot_keeps_its_place_ahead_of_waiting_calls() {
    let s = setup("in_slot").await;
    let db = s
        .db("max = 2\nmin = 2\nwait_timeout = \"5m\"\nstale_cooldown = \"60s\"\n")
        .await;
    // One connection is released and slow to exit, and the extra is taken by
    // the other's first replacement, whose process is slow to exit too.
    let (hold, released) = {
        let hold = db.hold().await.unwrap();
        let pid = session::rows(&hold, "SELECT pg_backend_pid(), hold_exit()")
            .await
            .unwrap()[0]
            .get(0);
        (hold, Exit::held(s.client().await, pid).await)
    };
    let clock = session::stop_clock(&db);
    let first = held(&s, &db, 1).await.pop().unwrap();
    let call = || session::query(&db, "SELECT f_bad()", &(), Cache::Statement);
    call().await.unwrap_err();
    first.begun().await;
    drop(hold);
    released.begun().await;
    // The next epoch, in which the new connection is old too. Its call stops
    // at a gate, and another call waits for a place meanwhile.
    clock.advance(Duration::from_secs(60));
    let gate = Gate::numbered(s.client().await, 1);
    gate.close().await;
    let sql = format!("SELECT f_bad() FROM {}", Gate::wait_at(1));
    let mut stale = Box::pin(session::query(&db, &sql, &(), Cache::Statement));
    tokio::select! {
        r = &mut stale => panic!("before the gate: {r:?}"),
        () = gate.reached(1) => {}
    }
    let second = Gate::numbered(s.client().await, 2);
    second.close().await;
    let sql = format!("SELECT 1 FROM {}", Gate::wait_at(2));
    let mut waiting = Box::pin(session::rows(&db, &sql));
    still_waits("a call with no place", waiting.as_mut()).await;
    gate.open().await;
    // Its old process ends at once and it opens in that place: the other
    // call, which would stop at its gate, doesn't get it.
    tokio::select! {
        r = &mut waiting => panic!("before its gate: {r:?}"),
        r = wait::within("the replacement in its slot", stale) => drop(r.unwrap_err()),
    }
    assert_eq!(db.pool_stats().stale_replacements, 2);
    second.open().await;
    wait::within("the waiting call", waiting).await.unwrap();
    first.let_go().await;
    released.let_go().await;
}

// covers: R-0650, R-0981
#[tokio::test]
async fn a_connection_opened_in_its_old_ones_slot_counts_as_any_other_from_then_on() {
    let wait = Duration::from_millis(500);
    let s = setup("slot_again").await;
    // A budget of 1 has no room for an extra, so the replacement goes in its
    // old connection's slot.
    let processes = processes(&s.client().await, 1).await;
    let db = s
        .db(&format!(
            "max = 1\nprocesses = {processes}\nwait_timeout = \"500ms\"\n\
             stale_cooldown = \"60s\"\n"
        ))
        .await;
    let old = pid(&db).await.unwrap();
    session::query(&db, "SELECT f_bad()", &(), Cache::Statement)
        .await
        .unwrap_err();
    assert_eq!(db.pool_stats().stale_replacements, 1);
    // Past the time its old connection would have counted for at most.
    tokio::time::sleep(wait).await;
    // It closes, and its own process is slow to exit: that counts for a whole
    // `wait_timeout` again.
    let hold = db.hold().await.unwrap();
    let new: i32 = session::rows(&hold, "SELECT pg_backend_pid(), hold_exit()")
        .await
        .unwrap()[0]
        .get(0);
    assert_ne!(new, old);
    let exit = Exit::held(s.client().await, new).await;
    let start = Instant::now();
    drop(hold);
    exit.begun().await;
    pid(&db).await.unwrap();
    assert!(
        start.elapsed() >= wait,
        "opened after {:?}",
        start.elapsed()
    );
    exit.let_go().await;
}

// covers: R-0650, R-0692, R-0693, R-0634, R-0629, T-0311
#[tokio::test]
async fn a_hold_an_idle_close_and_a_cancelled_statement_count_until_the_process_has_ended() {
    let s = setup("ways_out").await;
    let counter = s.client().await;
    let gate = Gate::new(s.client().await);
    for way in ["released", "dropped", "idle", "cancelled"] {
        let idle = if way == "idle" {
            "idle_timeout = \"50ms\"\nlast_idle_timeout = \"50ms\"\n"
        } else {
            ""
        };
        let db = s
            .db(&format!("max = 1\nwait_timeout = \"60s\"\n{idle}"))
            .await;
        gate.close().await;
        let sql = Exit::stopping_at(Gate::WAIT);
        // Its exit is held while its statement still runs.
        let exit = if way == "released" || way == "dropped" {
            let hold = db.hold().await.unwrap();
            let exit = {
                let mut busy = Box::pin(session::rows(&hold, &sql));
                let exit = tokio::select! {
                    r = &mut busy => panic!("{way}: before the gate: {r:?}"),
                    exit = in_use(&s, &gate) => exit,
                };
                gate.open().await;
                busy.await.unwrap();
                exit
            };
            if way == "released" {
                hold.release().await;
            } else {
                drop(hold);
            }
            exit
        } else {
            let mut busy = Box::pin(session::rows(&db, &sql));
            let exit = tokio::select! {
                r = &mut busy => panic!("{way}: before the gate: {r:?}"),
                exit = in_use(&s, &gate) => exit,
            };
            if way == "idle" {
                gate.open().await;
                busy.await.unwrap();
            } else {
                drop(busy);
            }
            exit
        };
        exit.begun().await;
        let mut next = Box::pin(pid(&db));
        still_waits(way, next.as_mut()).await;
        assert_eq!(count(&s, &counter).await, 1, "{way}: max");
        let old = exit.pid;
        let (new, ()) = tokio::join!(wait::within(way, next), exit.let_go());
        assert_ne!(new.unwrap(), old, "{way}");
        if way == "cancelled" {
            gate.open().await;
        }
        drop(db);
        wait::until("the pool closed", async || count(&s, &counter).await == 0).await;
    }
}

// covers: R-0981, R-1304, T-0311
#[tokio::test]
async fn dropping_the_pool_ends_a_holds_wait_for_an_old_process() {
    let s = setup("pool_dropped").await;
    let db = s.db("max = 1\nwait_timeout = \"60s\"\n").await;
    let hold = db.hold().await.unwrap();
    let pid: i32 = session::rows(&hold, "SELECT pg_backend_pid(), hold_exit()")
        .await
        .unwrap()[0]
        .get(0);
    let exit = Exit::held(s.client().await, pid).await;
    let end = format!("SELECT pg_terminate_backend({pid})");
    s.sql(&end).await;
    let r = wait::within("the loss", session::rows(&hold, "SELECT 1")).await;
    assert!(matches!(r, Err(Error::ConnectionLost { .. })), "{r:?}");
    // Its next use opens a new one, once the old process has ended.
    let mut next = Box::pin(session::rows(&hold, "SELECT 1"));
    still_waits("the hold's next use", next.as_mut()).await;
    drop(db);
    let r = wait::within("the hold's next use", next).await;
    assert!(matches!(r, Err(Error::PoolClosed)), "{r:?}");
    exit.let_go().await;
}

/// How a closed pool's connection was in use, with its exit held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Use {
    Idle,
    /// Its statement still runs as `db.close()` runs out its
    /// `shutdown_timeout`.
    Busy,
    /// Its call was dropped, and its statement cancelled.
    Cancelled,
    /// The pool is dropped with it idle, and no `db.close()`.
    Dropped,
}

/// Closes `db`, whose one connection is in use so, with its exit held. The
/// process is still there, a busy one at `gate`, which [`let_end`] opens.
async fn closed(s: &Scene, db: Db, used: Use, gate: &Gate) -> Exit {
    let exit = match used {
        Use::Idle => {
            let exit = held(s, &db, 1).await.pop().unwrap();
            wait::within("db.close()", db.close()).await;
            exit
        }
        Use::Dropped => held(s, &db, 1).await.pop().unwrap(),
        Use::Busy | Use::Cancelled => {
            gate.close().await;
            let sql = Exit::stopping_at(Gate::WAIT);
            let mut call = Box::pin(session::rows(&db, &sql));
            let exit = tokio::select! {
                r = &mut call => panic!("{used:?}: before the gate: {r:?}"),
                exit = in_use(s, gate) => exit,
            };
            if used == Use::Busy {
                wait::within("db.close()", db.close()).await;
                let r = wait::within("the busy call", call).await;
                assert!(r.is_err(), "its connection closed at once");
            } else {
                drop(call);
                wait::within("db.close()", db.close()).await;
            }
            exit
        }
    };
    drop(db);
    if used != Use::Busy {
        exit.begun().await;
    }
    exit
}

/// Has the process of `exit` on its way out, and `gate` open again: a busy
/// one's statement ends.
async fn let_end(used: Use, gate: &Gate, exit: &Exit) {
    if matches!(used, Use::Busy | Use::Cancelled) {
        gate.open().await;
    }
    exit.begun().await;
}

const USES: [Use; 4] = [Use::Idle, Use::Busy, Use::Cancelled, Use::Dropped];

// covers: R-0650, R-0701
#[tokio::test]
async fn a_closed_pool_keeps_its_share_until_every_process_has_ended() {
    let s = setup("share_closed").await;
    let counter = s.client().await;
    let processes = processes(&counter, 4).await;
    let gate = Gate::new(s.client().await);
    for used in USES {
        let old = s
            .db(&format!(
                "max = 4\nprocesses = {processes}\nwait_timeout = \"5m\"\n\
                 shutdown_timeout = \"100ms\"\n"
            ))
            .await;
        let exit = closed(&s, old, used, &gate).await;
        let capture = Capture::start();
        let mut again = Box::pin(Db::connect());
        still_waits("the pool opened again", again.as_mut()).await;
        let_end(used, &gate, &exit).await;
        still_waits("the pool opened again", again.as_mut()).await;
        // It has none open yet: the budget has no room for one.
        assert_eq!(count(&s, &counter).await, 1, "{used:?}");
        let (db, ()) = tokio::join!(wait::within("its start", again), exit.let_go());
        assert_eq!(db.unwrap().__limits().1, 4, "{used:?}");
        assert_eq!(capture.finish(), Vec::<String>::new(), "{used:?}");
        wait::until("the pool closed", async || count(&s, &counter).await == 0).await;
    }
}

// covers: R-0650, R-0701
#[tokio::test]
async fn a_closed_pool_keeps_its_share_for_wait_timeout_at_most() {
    let s = setup("share_limit").await;
    let processes = processes(&s.client().await, 4).await;
    let gate = Gate::new(s.client().await);
    let settings = |wait: &str| {
        format!(
            "max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n\
             shutdown_timeout = \"100ms\"\n"
        )
    };
    for used in USES {
        let old = s.db(&settings("700ms")).await;
        s.file(&s.config(&settings("5m")));
        let exit = closed(&s, old, used, &gate).await;
        // What's left over: the process is still there, its statement running
        // or its exit slow, and isn't counted any more.
        let db = wait::within("its start", Db::connect()).await.unwrap();
        assert_eq!(db.__limits().1, 4, "{used:?}");
        let_end(used, &gate, &exit).await;
        exit.let_go().await;
    }
}

// covers: R-0650, R-0693
#[tokio::test]
async fn a_hold_that_outlives_its_pool_keeps_the_share_until_its_process_has_ended() {
    let s = setup("share_hold").await;
    let processes = processes(&s.client().await, 4).await;
    let settings =
        |wait: &str| format!("max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n");
    let hold = async |db: &Db| {
        let hold = db.hold().await.unwrap();
        let sql = "SELECT pg_backend_pid(), hold_exit()";
        let pid: i32 = session::rows(&hold, sql).await.unwrap()[0].get(0);
        (hold, pid)
    };
    // However long the hold goes on.
    let old = s.db(&settings("100ms")).await;
    let (held, _) = hold(&old).await;
    drop(old);
    s.file(&s.config(&settings("5m")));
    let mut again = Box::pin(Db::connect());
    let r = tokio::time::timeout(Duration::from_millis(500), again.as_mut()).await;
    assert!(r.is_err(), "the hold has its connection still");
    session::rows(&held, "SELECT 1").await.unwrap();
    drop(held);
    let old = wait::within("its start", again).await.unwrap();
    assert_eq!(old.__limits().1, 4);
    // Then until its process has ended.
    let (held, pid) = hold(&old).await;
    let exit = Exit::held(s.client().await, pid).await;
    drop(old);
    drop(held);
    exit.begun().await;
    let mut again = Box::pin(Db::connect());
    still_waits("the pool opened again", again.as_mut()).await;
    let (db, ()) = tokio::join!(wait::within("its start", again), exit.let_go());
    assert_eq!(db.unwrap().__limits().1, 4);
    // At most wait_timeout, also when it's dropped mid-statement.
    let old = s.db(&settings("300ms")).await;
    s.file(&s.config(&settings("5m")));
    let held = old.hold().await.unwrap();
    drop(old);
    let gate = Gate::new(s.client().await);
    gate.close().await;
    let sql = Exit::stopping_at(Gate::WAIT);
    let mut call = Box::pin(session::rows(&held, &sql));
    let exit = tokio::select! {
        r = &mut call => panic!("before the gate: {r:?}"),
        exit = in_use(&s, &gate) => exit,
    };
    drop(call);
    drop(held);
    let db = wait::within("its start", Db::connect()).await.unwrap();
    assert_eq!(db.__limits().1, 4);
    gate.open().await;
    exit.let_go().await;
}

// covers: R-0650, R-0701, R-1304
#[tokio::test]
async fn a_connection_opening_as_its_pool_closes_counts_too_and_is_closed() {
    let s = setup("share_opening").await;
    let counter = s.client().await;
    let processes = processes(&counter, 4).await;
    let door = Door::new().await;
    let settings = format!(
        "max = 4\nprocesses = {processes}\nwait_timeout = \"5m\"\n\
         shutdown_timeout = \"100ms\"\n"
    );
    for hold in [false, true] {
        s.file(&door.config(&config(&s, "5m", &settings)));
        let old = Db::connect().await.unwrap();
        wait::end_backend(&counter, pid(&old).await.unwrap()).await;
        door.shut();
        let mut call = Box::pin(async {
            if hold {
                old.hold().await.map(drop)
            } else {
                pid(&old).await.map(drop)
            }
        });
        tokio::select! {
            r = &mut call => panic!("before its login was held up: {r:?}"),
            () = door.holds_one() => {}
        }
        wait::within("db.close()", old.close()).await;
        s.file(&s.config(&settings));
        let mut again = Box::pin(Db::connect());
        still_waits("the pool opened again", again.as_mut()).await;
        door.open();
        let r = wait::within("the call", call).await;
        assert!(matches!(r, Err(Error::PoolClosed)), "{r:?}");
        let db = wait::within("its start", again).await.unwrap();
        assert_eq!(db.__limits().1, 4);
        assert_eq!(count(&s, &counter).await, 1, "the new pool's");
    }
}

// covers: R-0981, R-0701
#[tokio::test]
async fn closing_the_pool_ends_a_replacements_wait_in_its_slot() {
    let s = setup("close_in_slot").await;
    // A budget of 1 has no room for the extra.
    let processes = processes(&s.client().await, 1).await;
    let db = s
        .db(&format!(
            "max = 1\nprocesses = {processes}\nwait_timeout = \"5m\"\n\
             shutdown_timeout = \"100ms\"\n"
        ))
        .await;
    let exit = held(&s, &db, 1).await.pop().unwrap();
    let mut call = Box::pin(session::query(&db, "SELECT f_bad()", &(), Cache::Statement));
    tokio::select! {
        r = &mut call => panic!("the old process hasn't ended: {r:?}"),
        () = exit.begun() => {}
    }
    wait::within("db.close()", db.close()).await;
    let r = wait::within("the call", call).await;
    assert!(matches!(r, Err(Error::Postgres(_))), "its own error: {r:?}");
    exit.let_go().await;
}

// covers: R-0701, R-1303
#[tokio::test]
async fn a_hold_learns_at_once_that_the_pool_closed_its_connection() {
    let s = setup("close_listener").await;
    let db = s
        .db("max = 4\nwait_timeout = \"5m\"\nshutdown_timeout = \"100ms\"\n")
        .await;
    let hold = db.hold().await.unwrap();
    hold.listen("news").await.unwrap();
    let sql = "SELECT pg_backend_pid(), hold_exit()";
    let pid: i32 = session::rows(&hold, sql).await.unwrap()[0].get(0);
    let exit = Exit::held(s.client().await, pid).await;
    let listens = hold.notification();
    let (r, ()) = tokio::join!(wait::within("the listener", listens), db.close());
    assert!(matches!(r, Err(Error::ConnectionLost { .. })), "{r:?}");
    exit.begun().await;
    exit.let_go().await;
}

// covers: R-0650
#[tokio::test]
async fn a_starting_pools_first_connection_is_in_the_budget_and_none_waits_for_another() {
    let s = setup("starting").await;
    let counter = s.client().await;
    let processes = processes(&counter, 4).await;
    let settings =
        |max: u32| format!("max = {max}\nprocesses = {processes}\nwait_timeout = \"5m\"\n");
    let old = s.db(&settings(2)).await;
    let exit = held(&s, &old, 1).await.pop().unwrap();
    old.close().await;
    exit.begun().await;
    // Two of four taken: this one has room to connect, and waits for its max.
    s.file(&s.config(&settings(4)));
    let mut first = Box::pin(Db::connect());
    still_waits("the first", first.as_mut()).await;
    assert_eq!(count(&s, &counter).await, 2, "the old process and its own");
    // The fourth, which it doesn't wait for, the first's connection counted.
    s.file(&s.config(&settings(1)));
    let small = wait::within("the small one", Db::connect()).await.unwrap();
    assert_eq!(small.__limits().1, 1);
    assert!(!morm::__private::take_extra(&small), "four of four");
    // Two more have no room, so they have no connection.
    s.file(&s.config(&settings(4)));
    let mut more = Box::pin(async { tokio::join!(Db::connect(), Db::connect()) });
    tokio::select! {
        _ = &mut more => panic!("four of four"),
        () = still_waits("the first", first.as_mut()) => {}
    }
    assert_eq!(count(&s, &counter).await, 3);
    // Once the old process ends, all go on, however they fall: each has at
    // least one, and the budget is passed by the one pool that may.
    let all = async { tokio::join!(first, more) };
    let ((first, (b, c)), ()) = tokio::join!(wait::within("their starts", all), exit.let_go());
    let mut total = small.__limits().1 + first.unwrap().__limits().1;
    for db in [b, c] {
        match db {
            Ok(db) => total += db.__limits().1,
            Err(e) => assert!(matches!(e, Error::Config { .. }), "{e:?}"),
        }
    }
    assert!((4..=5).contains(&total), "{total}");
}

// covers: R-0650, R-0643
#[tokio::test]
async fn a_starting_pools_waits_are_one_wait_timeout_together() {
    let s = setup("starting_limit").await;
    let processes = processes(&s.client().await, 4).await;
    let settings =
        |wait: &str| format!("max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n");
    let old = s.db(&settings("5m")).await;
    let exit = held(&s, &old, 1).await.pop().unwrap();
    drop(old);
    s.file(&s.config(&settings("5s")));
    let start = Instant::now();
    let db = wait::within("its start", Db::connect()).await.unwrap();
    let took = start.elapsed();
    assert!(took >= Duration::from_secs(5), "{took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert_eq!(db.__limits().1, 1, "sized with the old share taken");
    exit.let_go().await;
}

// covers: R-0650
#[tokio::test]
async fn a_pool_is_sized_beside_one_still_in_its_first_login() {
    let s = setup("starting_login").await;
    let processes = processes(&s.client().await, 4).await;
    let settings =
        |wait: &str| format!("max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n");
    for dropped in [false, true] {
        let door = Door::new().await;
        let first = in_login(&s, &door, &settings("5m")).await;
        // One of the four may be the login's, which may be on another server.
        s.file(&s.config(&settings("5m")));
        let second = wait::within("its start", Db::connect()).await.unwrap();
        assert_eq!(second.__limits(), (1, 3), "{dropped}");
        if dropped {
            // It gets that one too once the login's process has ended.
            drop(first);
            door.open();
            wait::until("its whole max", async || second.__limits().1 == 4).await;
            warm(&s, &second, 4).await;
            continue;
        }
        // The login is on the same server, and keeps it.
        door.open();
        let first = wait::within("its login", first).await.unwrap();
        assert_eq!((first.__limits().1, second.__limits().1), (1, 3));
    }
    // Or once `wait_timeout` has passed since the login was dropped, as its
    // process hangs on.
    let door = Door::new().await;
    drop(in_login(&s, &door, &settings("700ms")).await);
    s.file(&s.config(&settings("5m")));
    let second = wait::within("its start", Db::connect()).await.unwrap();
    wait::until("its whole max", async || second.__limits().1 == 4).await;
    drop((door, second));
    // With nothing left whatever that login reaches, no pool waits for it.
    let _live = s.db(&settings("5m")).await;
    let door = Door::new().await;
    let first = in_login(&s, &door, &settings("5m")).await;
    s.file(&s.config(&settings("5m")));
    let over = wait::within("its start", Db::connect()).await.unwrap();
    assert_eq!(over.__limits().1, 1);
    door.open();
    let refused = wait::within("its login", first).await;
    assert!(matches!(refused, Err(Error::Config { .. })), "{refused:?}");
}

/// A start through `door`, held up in its first login.
async fn in_login(
    s: &Scene,
    door: &Door,
    settings: &str,
) -> Pin<Box<dyn Future<Output = morm::Result<Db>>>> {
    s.file(&door.config(&config(s, "5m", settings)));
    door.shut();
    let mut start: Pin<Box<dyn Future<Output = _>>> = Box::pin(Db::connect());
    tokio::select! {
        r = &mut start => panic!("before its login was held up: {r:?}"),
        () = door.holds_one() => {}
    }
    start
}

// covers: R-0650
#[tokio::test]
async fn a_start_dropped_in_its_login_counts_until_its_process_has_ended() {
    let s = setup("starting_dropped").await;
    let counter = s.client().await;
    let processes = processes(&counter, 4).await;
    let settings =
        |max: u32| format!("max = {max}\nprocesses = {processes}\nwait_timeout = \"5m\"\n");
    let _live = s.db(&settings(3)).await;
    let before = count(&s, &counter).await;
    let door = Door::new().await;
    drop(in_login(&s, &door, &settings(4)).await);
    // The login may be on the live pool's server, which it then fills.
    s.file(&s.config(&settings(4)));
    let mut next = Box::pin(Db::connect());
    still_waits("the next pool", next.as_mut()).await;
    assert_eq!(count(&s, &counter).await, before + 1, "the login cut off");
    door.open();
    let db = wait::within("its start", next).await.unwrap();
    assert_eq!(db.__limits().1, 1);
}

// covers: R-0650
#[tokio::test]
async fn a_pool_with_nothing_left_waits_for_a_start_dropped_in_its_login() {
    let s = setup("starting_last").await;
    let processes = processes(&s.client().await, 4).await;
    let settings =
        |max: u32| format!("max = {max}\nprocesses = {processes}\nwait_timeout = \"5m\"\n");
    let (door, other) = (Door::new().await, Door::new().await);
    let mut last = in_login(&s, &door, &settings(4)).await;
    let _live = s.db(&settings(3)).await;
    drop(in_login(&s, &other, &settings(4)).await);
    // The live pool's three and that login leave it nothing.
    let capture = Capture::start();
    door.open();
    still_waits("the last pool", Pin::new(&mut last)).await;
    other.open();
    let last = wait::within("its start", last).await.unwrap();
    assert_eq!(last.__limits().1, 1);
    // It's within the budget, so the next one is the one over it.
    let warnings = capture.finish();
    assert!(
        warnings.iter().all(|w| !w.contains("over the connection")),
        "{warnings:?}"
    );
}

// covers: R-0650
#[tokio::test]
async fn a_server_that_never_answers_holds_up_no_other_pools_start() {
    let s = setup("starting_hung").await;
    let processes = processes(&s.client().await, 4).await;
    let settings = format!("max = 4\nprocesses = {processes}\nwait_timeout = \"5m\"\n");
    let mut doors = Vec::new();
    let mut hung = None;
    // One login hangs, then another is dropped, then one fails. Each counts.
    for (login, max) in [("hangs", 3), ("dropped", 2), ("failed", 1)] {
        let door = Door::new().await;
        if login == "failed" {
            s.file(&door.config(&config(&s, "300ms", &settings)));
            door.shut();
            let failed = wait::within("its connect_timeout", Db::connect()).await;
            failed.expect_err("no answer");
        } else {
            let start = in_login(&s, &door, &settings).await;
            hung = hung.or((login == "hangs").then_some(start));
        }
        doors.push(door);
        s.file(&s.config(&settings));
        let db = wait::within(login, Db::connect()).await.unwrap();
        assert_eq!(db.__limits().1, max, "{login}");
        db.close().await;
    }
}

// covers: R-0650
#[tokio::test]
async fn a_start_waits_no_longer_than_a_closed_pools_part_of_the_budget_counts() {
    let s = setup("share_part_limit").await;
    let processes = processes(&s.client().await, 4).await;
    let settings = |max: u32, wait: &str| {
        format!("max = {max}\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n")
    };
    let old = s.db(&settings(2, "700ms")).await;
    let exit = held(&s, &old, 1).await.pop().unwrap();
    drop(old);
    // There is room to connect, and for a `max` of 2.
    s.file(&s.config(&settings(4, "5m")));
    let db = wait::within("its start", Db::connect()).await.unwrap();
    assert_eq!(db.__limits().1, 4);
    exit.let_go().await;
}

// covers: R-1304, R-0981
#[tokio::test]
async fn a_replacement_still_in_its_login_as_the_pool_closes_runs_no_statement() {
    let s = setup("close_replacement").await;
    let counter = s.client().await;
    morm_tests::simple_rows(&counter, "CREATE SEQUENCE ran").await;
    let ran = async || {
        let rows = morm_tests::simple_rows(&counter, "SELECT last_value FROM ran").await;
        rows[0].get(0).unwrap().to_owned()
    };
    let door = Door::new().await;
    let settings = "max = 2\nwait_timeout = \"5m\"\nshutdown_timeout = \"100ms\"\n";
    s.file(&door.config(&config(&s, "5m", settings)));
    let db = Db::connect().await.unwrap();
    warm(&s, &db, 1).await;
    door.shut();
    let sql = "SELECT nextval('ran'), f_bad()";
    let mut call = Box::pin(session::query(&db, sql, &(), Cache::Statement));
    tokio::select! {
        r = &mut call => panic!("before its login was held up: {r:?}"),
        () = door.holds_one() => {}
    }
    // It ran once, on the connection being replaced.
    let once = ran().await;
    wait::within("db.close()", db.close()).await;
    door.open();
    let r = wait::within("the call", call).await;
    assert!(r.is_err(), "{r:?}");
    assert_eq!(ran().await, once, "after db.close()");
}

// covers: R-0650
#[tokio::test]
async fn pools_opened_again_at_once_each_get_their_part_of_the_budget() {
    let s = setup("share_two").await;
    let processes = processes(&s.client().await, 4).await;
    let settings = format!("max = 2\nprocesses = {processes}\nwait_timeout = \"5m\"\n");
    let mut exits = Vec::new();
    let (a, b) = (s.db(&settings).await, s.db(&settings).await);
    for db in [a, b] {
        exits.extend(held(&s, &db, 1).await);
        db.close().await;
    }
    let capture = Capture::start();
    let mut again = Box::pin(async { tokio::join!(Db::connect(), Db::connect()) });
    still_waits("both pools", again.as_mut()).await;
    // One share comes back: one of them has it, and the other still waits.
    tokio::select! {
        _ = &mut again => panic!("the other share isn't back"),
        () = exits.remove(0).let_go() => {}
    }
    still_waits("the other pool", again.as_mut()).await;
    let ((a, b), ()) = tokio::join!(wait::within("both", again), exits.remove(0).let_go());
    assert_eq!((a.unwrap().__limits().1, b.unwrap().__limits().1), (2, 2));
    assert_eq!(capture.finish(), Vec::<String>::new());
}

fn new_runtime() -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_all().build().unwrap()
}

// covers: R-0650, R-0701
#[tokio::test]
async fn a_closed_pool_leaves_no_task_behind_and_holds_up_no_runtime() {
    let s = setup("share_runtime").await;
    let processes = processes(&s.client().await, 4).await;
    let gate = Gate::new(s.client().await);
    let settings = |wait: &str| {
        format!(
            "max = 4\nprocesses = {processes}\nwait_timeout = \"{wait}\"\n\
             shutdown_timeout = \"100ms\"\n"
        )
    };
    let gets_its_max = async |what: &str| {
        s.file(&s.config(&settings("5m")));
        let db = wait::within(what, Db::connect()).await.unwrap();
        assert_eq!(db.__limits().1, 4, "{what}");
    };
    let table = "SELECT pg_backend_pid(), hold_exit()";
    for used in USES {
        for shut_down in [false, true] {
            // The pool has a runtime of its own, which the clients that hold
            // its process have no part in.
            let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
            let own = new_runtime();
            let runtime = own.handle().clone();
            let thread = std::thread::spawn(move || drop(own.block_on(stopped)));
            s.file(&s.config(&settings(if shut_down { "5m" } else { "300ms" })));
            let old = Arc::new(runtime.spawn(Db::connect()).await.unwrap().unwrap());
            let mut busy = None;
            let exit = if matches!(used, Use::Idle | Use::Dropped) {
                let db = Arc::clone(&old);
                let call = runtime.spawn(async move { session::rows(&*db, table).await });
                let pid = call.await.unwrap().unwrap()[0].get(0);
                Exit::held(s.client().await, pid).await
            } else {
                gate.close().await;
                let db = Arc::clone(&old);
                let sql = Exit::stopping_at(Gate::WAIT);
                let call = runtime.spawn(async move { session::rows(&*db, &sql).await });
                let exit = in_use(&s, &gate).await;
                if used == Use::Cancelled {
                    call.abort();
                    assert!(call.await.unwrap_err().is_cancelled());
                } else {
                    busy = Some(call);
                }
                exit
            };
            if used != Use::Dropped {
                let db = Arc::clone(&old);
                let close = runtime.spawn(async move { db.close().await });
                wait::within("db.close()", close).await.unwrap();
            }
            if let Some(call) = busy {
                let r = wait::within("the busy call", call).await.unwrap();
                assert!(r.is_err(), "its connection closed at once");
            }
            drop(Arc::into_inner(old).expect("no call has it"));
            let no_task = async || {
                wait::until("no task left", async || {
                    runtime.metrics().num_alive_tasks() == 0
                })
                .await;
            };
            if shut_down {
                // At once, and the share is back at once too.
                drop(stop);
                let down = tokio::task::spawn_blocking(move || thread.join());
                let down = wait::within("the runtime's end", down).await;
                down.unwrap().unwrap();
                gets_its_max("a runtime shut down").await;
                let_end(used, &gate, &exit).await;
                exit.let_go().await;
            } else {
                if used == Use::Busy {
                    // None waits for a statement longer than wait_timeout.
                    no_task().await;
                }
                let_end(used, &gate, &exit).await;
                exit.let_go().await;
                no_task().await;
                drop(stop);
            }
        }
    }
    // A runtime nobody runs any more keeps the connection open, but the share
    // no longer than any other.
    s.file(&s.config(&settings("300ms")));
    let idle = tokio::task::spawn_blocking(move || {
        let runtime = new_runtime();
        runtime.block_on(async {
            let old = Db::connect().await.unwrap();
            session::rows(&old, "SELECT 1").await.unwrap();
            old.close().await;
        });
        runtime
    });
    let runtime = idle.await.unwrap();
    gets_its_max("a runtime not run").await;
    runtime.shutdown_background();
}
