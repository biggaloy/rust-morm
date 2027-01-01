//! A pool's bound on its server processes, `max`, and one more while a stale
//! session's replacement is open beside it (R-0981, R-0650), with processes
//! that end only when the test says ([`Exit`]) and with quick ones.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use morm::{Cache, Db, Error};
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

/// The most of them seen at once, counted again and again until it ends. A
/// process leaves `pg_stat_activity` before its socket closes, so a count is
/// never above what the pool knows of.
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
            "SELECT count(*) FROM pg_stat_activity WHERE datname = '{name}' \
             AND backend_type = 'client backend' AND application_name <> '{PLAIN}'"
        );
        let task = tokio::spawn(async move {
            loop {
                let rows = morm_tests::simple_rows(&client, &sql).await;
                seen.fetch_max(rows[0].get(0).unwrap().parse().unwrap(), Ordering::SeqCst);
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
    let db = s
        .db("max = 4\nmin = 4\nmax_queries = 5\nstale_cooldown = \"60s\"\n")
        .await;
    // Retired at a limit and by the replace action: never past max.
    let peak = Peak::watch(&s).await;
    let calls = async |n: usize, sql: &str| {
        futures_util::future::join_all((0..8).map(|_| async {
            for _ in 0..n {
                let _ = session::query(&db, sql, &(), Cache::Statement).await;
            }
        }))
        .await;
    };
    for _ in 0..10 {
        calls(5, "SELECT 1").await;
        db.__raise_generation();
    }
    assert!(peak.end() <= 4, "max");
    // And by stale sessions' replacements: never past max + 1.
    let peak = Peak::watch(&s).await;
    let clock = session::stop_clock(&db);
    for _ in 0..10 {
        calls(5, "SELECT f_bad()").await;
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
    assert!(start.elapsed() >= wait, "{:?}", start.elapsed());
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
    let rows = morm_tests::simple_rows(
        &s.client().await,
        "SELECT (current_setting('max_connections')::int \
         - current_setting('superuser_reserved_connections')::int \
         - coalesce(current_setting('reserved_connections', true), '0')::int - 5) / 3",
    )
    .await;
    let processes = rows[0].get(0).unwrap();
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
