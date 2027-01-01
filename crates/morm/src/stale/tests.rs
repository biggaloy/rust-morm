//! T-0318: the stale-session machine, rows A, C and E, with a test clock and
//! no Postgres.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::*;

/// A clock the test moves.
#[derive(Clone, Default)]
struct TestClock(Arc<AtomicU64>);

impl TestClock {
    fn advance(&self, d: Duration) {
        self.0.fetch_add(d.as_nanos() as u64, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.0.load(Ordering::SeqCst))
    }
}

const W: Duration = Duration::from_secs(60);

/// What another thread sends once it gets where this one waits for it. When
/// a fault keeps it from getting there, the test fails instead of hanging.
fn got<T>(rx: &std::sync::mpsc::Receiver<T>) -> T {
    rx.recv_timeout(Duration::from_secs(30))
        .expect("the other thread never got there")
}

fn cfg(pooled: bool, several: bool) -> Cfg {
    Cfg {
        pooled,
        marker: pooled,
        several,
        cooldown: W,
        cooldown_max: 64,
        pending_expiry: Some(W),
        pending_max: 64,
    }
}

/// A started machine: its start read found `n`.
fn machine(pooled: bool, several: bool, n: u64) -> (Machine, TestClock) {
    let clock = TestClock::default();
    clock.advance(Duration::from_secs(1));
    let m = Machine::with_clock(cfg(pooled, several), Box::new(clock.clone()));
    let t = m.ticket();
    assert!(!m.arrive(t, Some(&read(n))), "the start read moves nothing");
    (m, clock)
}

fn read(n: u64) -> Read {
    Read {
        n,
        xmin: Some(700 + n as u32),
        lowest: 1000,
        next: 1000,
    }
}

fn sig(code: &str, routine: &str, message: &str) -> Signal {
    Signal::new(code, routine, message)
}

const CACHED: Ctx = Ctx {
    cached: true,
    casts_custom: false,
    param_retired: false,
    held: false,
};
const FRESH: Ctx = Ctx {
    cached: false,
    casts_custom: false,
    param_retired: false,
    held: false,
};

// ---- R-1245's rows and their order -----------------------------------------

// covers: R-1245, T-0318
#[test]
fn each_signal_takes_its_row_in_any_language() {
    let enum_in = |m: &str| sig("22P02", "enum_in", m);
    // The first row: 0A000 from RevalidateCachedQuery, its English message a
    // second signal, never Postgres 18's sql_postrewrite_callback.
    assert_eq!(
        class(
            &sig("0A000", "RevalidateCachedQuery", "gecachter Plan ..."),
            &CACHED
        ),
        Class::Statement
    );
    assert_eq!(
        class(
            &sig("0A000", "", "cached plan must not change result type"),
            &CACHED
        ),
        Class::Statement
    );
    assert_eq!(
        class(
            &sig(
                "0A000",
                "sql_postrewrite_callback",
                "cached plan must not change result type"
            ),
            &CACHED
        ),
        Class::None
    );
    // The second: every cached statement's 22P02 from enum_in, whatever its
    // message holds and whatever the statement casts.
    for message in [
        "",
        "invalid input value for enum st: \"zz\"",
        "ungültiger Eingabewert für Enum st: »zz«",
        "st",
        "invalid input value for enum kind: \"x\"",
    ] {
        for casts_custom in [false, true] {
            let ctx = Ctx {
                casts_custom,
                ..CACHED
            };
            assert_eq!(
                class(&enum_in(message), &ctx),
                Class::Statement,
                "{message}"
            );
            // From a fresh run or a statement that isn't cached: not taken.
            let fresh = Ctx {
                casts_custom,
                ..FRESH
            };
            assert_eq!(class(&enum_in(message), &fresh), Class::None, "{message}");
        }
    }
    // Only enum_in: not a function's RAISE, nor an integer's routine.
    for routine in ["exec_stmt_raise", "pg_strtoint32_safe", "boolin"] {
        assert_eq!(
            class(
                &sig("22P02", routine, "invalid input value for enum st: \"zz\""),
                &CACHED
            ),
            Class::None,
            "{routine}"
        );
    }
    // The third: any other error from a cached statement that casts a
    // parameter to a type that isn't built in, such as 23505.
    let custom = Ctx {
        casts_custom: true,
        ..CACHED
    };
    assert_eq!(
        class(&sig("23505", "_bt_check_unique", "dup"), &custom),
        Class::Statement
    );
    assert_eq!(
        class(&sig("23505", "_bt_check_unique", "dup"), &CACHED),
        Class::None
    );
    // But never a lost connection's or the no-confirm list's.
    for code in [
        "08006", "40001", "40P01", "53300", "57014", "55P03", "25P02",
    ] {
        assert_eq!(class(&sig(code, "x", "m"), &custom), Class::None, "{code}");
    }
    // The fourth and fifth: XX000 cache lookup, statement first from a cached
    // statement, session class from a fresh run or one not cached.
    let lookup = sig(
        "XX000",
        "getTypeInputInfo",
        "cache lookup failed for type 16390",
    );
    assert_eq!(class(&lookup, &CACHED), Class::Statement);
    assert_eq!(class(&lookup, &FRESH), Class::Session);
    // The sixth: 42804 from plpgsql's three routines, or its English
    // message.
    for routine in [
        "plpgsql_param_eval_recfield",
        "plpgsql_param_eval_generic",
        "plpgsql_param_eval_generic_ro",
    ] {
        let s = sig(
            "42804",
            routine,
            "Typ von Parameter 4 (bigint) stimmt nicht ...",
        );
        assert_eq!(class(&s, &CACHED), Class::Session, "{routine}");
        assert_eq!(class(&s, &FRESH), Class::Session, "{routine}");
    }
    let english = sig(
        "42804",
        "renamed_routine",
        "type of parameter 4 (bigint) does not match that when preparing the plan (integer)",
    );
    assert_eq!(class(&english, &FRESH), Class::Session);
    assert_eq!(
        class(&sig("42804", "transformAExprOp", "x"), &FRESH),
        Class::None
    );
    // The seventh: 22P02 holding _morm_retired_, from any statement.
    let retired = enum_in("invalid input value for enum app._morm_retired_ab12_st: \"d\"");
    assert_eq!(
        class(&retired, &CACHED),
        Class::Session,
        "before the second"
    );
    assert_eq!(class(&retired, &FRESH), Class::Session);
    // The eighth: the parameter test, only when the call's own text holds it.
    let own = Ctx {
        param_retired: true,
        ..CACHED
    };
    assert!(param_test(&retired, &own));
    assert_eq!(class(&retired, &own), Class::None);
    assert_eq!(first(&retired, &own), First::AsIs);
    // ... and it takes nothing else: a stale cast's 22P02 naming no retired
    // type still gets its fresh run whatever the call binds.
    assert_eq!(
        first(&enum_in("invalid input value for enum st"), &own),
        First::Fresh
    );
    // The ninth: the transient XX000, retried on the same connection.
    let transient = sig(
        "XX000",
        "relation_open",
        "could not open relation with OID 16999",
    );
    assert_eq!(first(&transient, &CACHED), First::RetrySame);
    assert_eq!(first(&transient, &FRESH), First::RetrySame);
}

// covers: R-1245, R-0718, T-0318
#[test]
fn a_confirmation_and_the_no_confirm_list() {
    assert!(Outcome::Ok.confirms("22P02"));
    assert!(Outcome::Error(sig("23505", "", "")).confirms("22P02"));
    assert!(!Outcome::Error(sig("22P02", "enum_in", "")).confirms("22P02"));
    for code in [
        "08006", "40001", "40P01", "53300", "57014", "55P03", "25P02",
    ] {
        let o = Outcome::Error(sig(code, "", ""));
        assert!(!o.confirms("22P02"), "{code}");
        assert!(o.on_no_confirm(), "{code}");
    }
    assert!(!Outcome::Lost.confirms("22P02"));
    assert!(Outcome::Lost.on_no_confirm());
}

// covers: R-1245, R-0434, T-0318
#[test]
fn an_error_that_ends_the_session_is_a_lost_connection_never_a_signal() {
    // Review 1's S14-6: `transaction_timeout`'s `25P04`, and any other code
    // sent as `FATAL`, from a cached statement that casts to an enum, is
    // returned as it is, so the caller gets its own typed error, and as a
    // fresh run's outcome it's on the no-confirm list.
    for code in ["25P04", "57P01", "42883", "22P02", "XX000"] {
        let f = Signal::fatal(code, "terminating connection");
        for ctx in [CACHED, FRESH] {
            let ctx = Ctx {
                casts_custom: true,
                ..ctx
            };
            assert_eq!(first(&f, &ctx), First::AsIs, "{code}");
            assert_eq!(class(&f, &ctx), Class::None, "{code}");
        }
        let o = Outcome::Error(f.clone());
        assert!(!o.confirms("22P02"), "{code}");
        assert!(o.on_no_confirm(), "{code}");
        assert!(!o.same(code), "{code}");
        let first_22p02 = sig("22P02", "enum_in", "invalid input value for enum st");
        assert_eq!(
            after_fresh(&cfg(false, false), &first_22p02, &o, &CACHED),
            (FreshRequest::None, AfterFresh::Fresh),
            "{code}"
        );
    }
    // The same codes sent as ERROR still take their rows.
    let e = Ctx {
        casts_custom: true,
        ..CACHED
    };
    assert_eq!(first(&sig("25P04", "", ""), &e), First::Fresh);
}

// covers: R-0718, R-0981, R-1246, T-0318
#[test]
fn a_fresh_runs_outcome_requests_and_goes_on_to_a_stale_session() {
    let direct = cfg(false, false);
    let pooled = cfg(true, false);
    let first_22p02 = sig("22P02", "enum_in", "invalid input value for enum st");
    let first_0a000 = sig("0A000", "RevalidateCachedQuery", "");
    // A 22P02 requests only when the fresh run confirms.
    assert_eq!(
        after_fresh(&direct, &first_22p02, &Outcome::Ok, &CACHED),
        (FreshRequest::Clear { unread: true }, AfterFresh::Fresh)
    );
    assert_eq!(
        after_fresh(
            &direct,
            &first_22p02,
            &Outcome::Error(first_22p02.clone()),
            &CACHED
        ),
        (FreshRequest::None, AfterFresh::Fresh)
    );
    // A 0A000 requests at the failure, whatever the fresh run returns.
    assert_eq!(
        after_fresh(
            &direct,
            &first_0a000,
            &Outcome::Error(first_0a000.clone()),
            &CACHED
        )
        .0,
        FreshRequest::Clear { unread: true }
    );
    // Behind PgBouncer: a read, then a salt unless <n> moved.
    assert_eq!(
        after_fresh(&pooled, &first_0a000, &Outcome::Ok, &CACHED).0,
        FreshRequest::ReadThenSalt
    );
    // On a held connection the request never reads.
    let held = Ctx {
        held: true,
        ..CACHED
    };
    assert_eq!(
        after_fresh(&direct, &first_0a000, &Outcome::Ok, &held).0,
        FreshRequest::Clear { unread: false }
    );
    // A fresh run's 25P02 neither confirms nor fails: the original error.
    let aborted = Outcome::Error(sig("25P02", "", ""));
    assert_eq!(
        after_fresh(&direct, &first_22p02, &aborted, &held),
        (FreshRequest::None, AfterFresh::Original)
    );
    assert_eq!(
        after_fresh(&direct, &first_0a000, &aborted, &held),
        (FreshRequest::Clear { unread: false }, AfterFresh::Original)
    );
    // Its 42804, XX000 or retired 22P02 goes on to the session rows, after
    // any first error of the statement class.
    let sessions = [
        sig("42804", "plpgsql_param_eval_recfield", ""),
        sig(
            "XX000",
            "getTypeInputInfo",
            "cache lookup failed for type 1",
        ),
        sig("22P02", "enum_in", "for enum _morm_retired_x_st"),
    ];
    let firsts = [
        first_0a000.clone(),
        sig(
            "XX000",
            "getTypeInputInfo",
            "cache lookup failed for type 1",
        ),
        first_22p02.clone(),
        sig("23505", "", ""),
    ];
    for f in &firsts {
        for s in &sessions {
            let ctx = Ctx {
                casts_custom: true,
                ..CACHED
            };
            let (_, after) = after_fresh(&direct, f, &Outcome::Error(s.clone()), &ctx);
            assert_eq!(after, AfterFresh::Session, "{f:?} then {s:?}");
            let (_, after) = after_fresh(&pooled, f, &Outcome::Error(s.clone()), &ctx);
            assert_eq!(after, AfterFresh::Session, "{f:?} then {s:?}");
        }
    }
    // ... unless its call's own text holds _morm_retired_.
    let own = Ctx {
        param_retired: true,
        ..CACHED
    };
    assert_eq!(
        after_fresh(
            &direct,
            &first_22p02,
            &Outcome::Error(sessions[2].clone()),
            &own
        )
        .1,
        AfterFresh::Fresh
    );
}

// covers: R-0981, T-0318
#[test]
fn session_decisions_on_old_new_and_held_connections() {
    let (m, _) = machine(false, false, 1);
    let s22 = sig("22P02", "enum_in", "_morm_retired_x");
    let s42 = sig("42804", "plpgsql_param_eval_recfield", "");
    let sxx = sig("XX000", "x", "cache lookup failed for type 1");
    assert_eq!(
        session_decision(&m, &s22, &FRESH, true, true),
        SessionDecision::Replace { sure: false }
    );
    assert_eq!(
        session_decision(&m, &s42, &FRESH, true, true),
        SessionDecision::Replace { sure: true }
    );
    assert_eq!(
        session_decision(&m, &sxx, &FRESH, true, true),
        SessionDecision::Replace { sure: true }
    );
    // A4: held.
    let held = Ctx {
        held: true,
        ..FRESH
    };
    assert_eq!(
        session_decision(&m, &s42, &held, true, false),
        SessionDecision::Held {
            request_replace: true
        }
    );
    assert_eq!(
        session_decision(&m, &s22, &held, true, false),
        SessionDecision::Held {
            request_replace: false
        }
    );
    // Not old: as it is (A3), and on a held one too.
    assert_eq!(
        session_decision(&m, &s22, &held, false, false),
        SessionDecision::AsIs { end_read: false }
    );
    // In a pool that reaches several servers, with no read: the read at the
    // call's end.
    let (several, _) = machine(false, true, 1);
    assert_eq!(
        session_decision(&several, &s22, &FRESH, false, false),
        SessionDecision::AsIs { end_read: true }
    );
    assert_eq!(
        session_decision(&several, &s22, &FRESH, false, true),
        SessionDecision::AsIs { end_read: false }
    );
}

// ---- The gate (R-0982) ------------------------------------------------------

// covers: R-0982, R-0981, R-1246, T-0318
#[test]
fn a_window_an_epoch_and_a_cool_down_end_in_real_time_on_a_pools_own_clock() {
    // The integration tests move a stopped clock instead, so this one runs a
    // machine as a pool makes it. It asserts nothing before the end, which a
    // slow machine could pass; the bound on the clock itself holds on any.
    let m = Machine::new(Cfg {
        cooldown: Duration::from_millis(50),
        ..cfg(true, false)
    });
    let conn = m.conn_state(None);
    assert_eq!(m.request(Action::Salt, false), Req::Taken);
    let (_, epoch) = m.old(&conn, None, None);
    m.cooldown(7);
    let around = Instant::now();
    let before = m.now();
    std::thread::sleep(Duration::from_millis(60));
    assert!(!m.in_cooldown(7), "the cool-down ended");
    assert_ne!(m.old(&conn, None, None).1, epoch, "the epoch ended");
    assert_eq!(m.request(Action::Salt, false), Req::Taken, "the window too");
    let took = m.now() - before;
    assert!(took >= Duration::from_millis(60), "{took:?}");
    assert!(
        took <= around.elapsed(),
        "no faster than real time: {took:?}"
    );
}

// covers: R-0982, R-0975, T-0318
#[test]
fn two_requests_inside_a_window_take_one_action_and_leave_the_other_due() {
    let (m, clock) = machine(false, false, 1);
    let mut conn = m.conn_state(None);
    assert_eq!(m.request(Action::Clear, false), Req::Taken);
    assert_eq!(m.checkout(&mut conn), Checkout::Clear);
    assert_eq!(m.checkout(&mut conn), Checkout::Keep, "once each");
    // Inside the window, <n> unmoved: due, the window's <n> unchanged.
    assert_eq!(m.request(Action::Clear, false), Req::Due);
    assert_eq!(m.request(Action::Replace, false), Req::Due);
    assert_eq!(
        word::due(m.word()),
        Action::Replace as u8,
        "replace outranks"
    );
    // An unread request straight to Postgres reads first.
    assert_eq!(m.request(Action::Clear, true), Req::Read);
    let t = m.ticket();
    assert_eq!(
        m.request_read(Action::Clear, t, Some(&read(1))),
        (false, Req::Due)
    );
    assert_eq!(
        m.checkout(&mut conn),
        Checkout::Keep,
        "nothing before the end"
    );
    // The first checkout after the window ends takes the due action.
    clock.advance(W);
    assert_eq!(m.checkout(&mut conn), Checkout::Replace);
    assert_eq!(word::due(m.word()), 0);
    let stats = (
        Counters::get(&m.counters.actions_taken),
        Counters::get(&m.counters.actions_deferred),
    );
    assert_eq!(stats, (2, 3));
    // A request made right after is due under the window that checkout
    // started.
    assert_eq!(m.request(Action::Clear, false), Req::Due);
}

// covers: R-0982, R-1270, T-0318
#[test]
fn a_moved_n_takes_a_request_through_a_closed_window_and_starts_a_new_epoch() {
    let (m, clock) = machine(false, false, 1);
    let conn = m.conn_state(None);
    assert_eq!(m.request(Action::Clear, false), Req::Taken);
    // A request whose own read finds <n> moved takes its action at once,
    // removing every pending entry.
    m.entry(42, 7, false, false);
    assert_eq!(m.table_sizes().0, 1);
    assert_eq!(m.request(Action::Clear, true), Req::Read);
    let t = m.ticket();
    assert_eq!(
        m.request_read(Action::Clear, t, Some(&read(2))),
        (true, Req::Taken)
    );
    assert_eq!(m.table_sizes().0, 0, "the move removes every entry");
    assert_eq!(word::count(m.word()), 0);
    // The next request inside that window reads the same <n>: due.
    assert_eq!(m.request(Action::Clear, true), Req::Read);
    let t = m.ticket();
    assert_eq!(
        m.request_read(Action::Clear, t, Some(&read(2))),
        (false, Req::Due)
    );
    // An epoch: started under <n> 2, the connection opened before it old.
    clock.advance(Duration::from_secs(1));
    let (old, e1) = m.old(&conn, None, None);
    assert!(old);
    // A raised <n> read at the next failure starts a new epoch at once.
    let fresh = m.conn_state(None);
    let (old, e2) = m.old(&fresh, None, None);
    assert!(!old, "opened since the epoch's start");
    assert_eq!(e1, e2);
    clock.advance(Duration::from_secs(1));
    let t = m.ticket();
    let (old, e3) = m.old(&fresh, Some(t), Some(&read(3)));
    assert!(old, "a new epoch, after this connection opened");
    assert_ne!(e3, e2);
    assert_eq!(Counters::get(&m.counters.stale_epochs), 2);
}

// covers: R-1270, R-1246, T-0318
#[test]
fn overlapping_reads_follow_the_read_order() {
    for pooled in [false, true] {
        let (m, _) = machine(pooled, false, 5);
        // Two reads sent before either arrives: the later-sent one, after a
        // migration, arrives first and is adopted; the earlier one arrives
        // late with the old <n> and counts as the new one.
        let early = m.ticket();
        let late = m.ticket();
        assert!(m.arrive(late, Some(&read(6))));
        assert!(!m.arrive(early, Some(&read(5))), "overlapped: refused");
        assert_eq!(m.last_read_n(), Some(6));
        if pooled {
            assert_eq!(m.marker_stat().as_deref(), Some("g6"));
        }
        // An overlapping read with a greater <n> is refused too, and the
        // next read that doesn't overlap adopts it.
        let a = m.ticket();
        let b = m.ticket();
        assert!(!m.arrive(b, Some(&read(6))));
        assert!(!m.arrive(a, Some(&read(7))), "a migration only it saw");
        assert_eq!(m.last_read_n(), Some(6));
        let c = m.ticket();
        assert!(m.arrive(c, Some(&read(7))));
        // A lowered <n> in a pool that reaches one server, from a read that
        // doesn't overlap: adopted; behind PgBouncer with a fresh salt,
        // since 3 isn't above the highest adopted.
        let d = m.ticket();
        assert!(m.arrive(d, Some(&read(3))));
        assert_eq!(m.last_read_n(), Some(3));
        if pooled {
            let marker = m.marker_stat().unwrap();
            assert!(marker.starts_with("g3."), "{marker}");
            // Raised back to a value the pool held: salted again.
            let e = m.ticket();
            assert!(m.arrive(e, Some(&read(7))));
            let again = m.marker_stat().unwrap();
            assert!(again.starts_with("g7.") && again != marker, "{again}");
            // Above every <n> adopted: unsalted.
            let f = m.ticket();
            assert!(m.arrive(f, Some(&read(8))));
            assert_eq!(m.marker_stat().as_deref(), Some("g8"));
            assert_eq!(Counters::get(&m.counters.markers_adopted), 5);
        }
        // A read that fails applies nothing.
        let g = m.ticket();
        assert!(!m.arrive(g, None));
    }
}

// covers: R-1270, R-1289, T-0318, T-0329
#[test]
fn in_a_pool_that_reaches_several_servers_n_only_rises() {
    for pooled in [false, true] {
        let (m, _) = machine(pooled, true, 5);
        let t = m.ticket();
        assert!(
            !m.arrive(t, Some(&read(3))),
            "lower: counts as the last-read <n>"
        );
        assert_eq!(m.last_read_n(), Some(5));
        if pooled {
            assert_eq!(m.marker_stat().as_deref(), Some("g5"));
        }
        // Raised back to the old value: no move.
        let t = m.ticket();
        assert!(!m.arrive(t, Some(&read(5))));
        let t = m.ticket();
        assert!(m.arrive(t, Some(&read(6))), "a greater <n> is adopted");
    }
    // Standbys replaying one migration at different times: one adoption.
    let (m, _) = machine(true, true, 1);
    let mut moves = 0;
    for i in 0..20 {
        // Reads alternate between two standbys, one replaying 0.6 s later.
        let n = if i >= 6 || (i >= 2 && i % 2 == 0) {
            2
        } else {
            1
        };
        let t = m.ticket();
        moves += u32::from(m.arrive(t, Some(&read(n))));
    }
    assert_eq!(moves, 1);
    let (one, _) = machine(true, false, 1);
    let mut moves = 0;
    for i in 0..20 {
        let n = if i >= 6 || (i >= 2 && i % 2 == 0) {
            2
        } else {
            1
        };
        let t = one.ticket();
        moves += u32::from(one.arrive(t, Some(&read(n))));
    }
    assert!(moves > 1, "one server follows every alternation: {moves}");
}

// covers: R-1289, T-0329
#[test]
fn the_servers_bit() {
    use morm_core::config::{Servers, TargetSessionAttrs as T};
    assert!(several(Servers::Auto, true, 1, T::Any));
    assert!(several(Servers::Auto, false, 2, T::Any));
    assert!(several(Servers::Auto, false, 2, T::ReadOnly));
    assert!(!several(Servers::Auto, false, 1, T::Any));
    assert!(!several(Servers::Auto, false, 2, T::ReadWrite));
    assert!(several(Servers::Several, false, 1, T::Any));
    assert!(several(Servers::Several, false, 2, T::ReadWrite));
    assert!(!several(Servers::One, true, 1, T::Any));
    assert!(!several(Servers::One, false, 2, T::Any));
    assert!(!several(Servers::One, true, 2, T::Any));
}

// covers: R-0982, R-1246, T-0318
#[test]
fn salts_adoptions_and_the_window_behind_pgbouncer() {
    let (m, clock) = machine(true, false, 4);
    assert_eq!(m.marker_text().as_deref(), Some("/* morm g4 */ "));
    let mut conn = m.conn_state(None);
    // A salt: the marker first, then the statement generation.
    assert_eq!(m.request(Action::Salt, false), Req::Taken);
    let salted = m.marker_stat().unwrap();
    assert!(salted.starts_with("g4."), "{salted}");
    assert_eq!(m.checkout(&mut conn), Checkout::Clear);
    assert_eq!(Counters::get(&m.counters.salts_added), 1);
    // Behind PgBouncer a request never reads: due inside the window.
    assert_eq!(m.request(Action::Salt, true), Req::Due);
    // An adoption drops the salt, raises the generation with no gate and
    // starts a window, so a salt after it is due.
    let t = m.ticket();
    assert!(m.arrive(t, Some(&read(5))));
    assert_eq!(m.marker_stat().as_deref(), Some("g5"));
    assert_eq!(
        word::due(m.word()),
        0,
        "the adoption takes the due action's place"
    );
    assert_eq!(m.checkout(&mut conn), Checkout::Clear);
    assert_eq!(m.request(Action::Salt, false), Req::Due);
    clock.advance(W);
    assert_eq!(m.checkout(&mut conn), Checkout::Clear);
    assert!(m.marker_stat().unwrap().starts_with("g5."));
    // A machine with the caches off has no marker.
    let off = Machine::with_clock(
        Cfg {
            marker: false,
            ..cfg(true, false)
        },
        Box::new(TestClock::default()),
    );
    assert_eq!(off.marker_text(), None);
}

// covers: R-1270, R-0982, T-0318
#[test]
fn a_checkouts_swap_sets_only_the_starting_bit_and_finish_take_does_the_rest() {
    let (m, clock) = machine(true, false, 1);
    assert_eq!(m.request(Action::Salt, false), Req::Taken);
    assert_eq!(m.request(Action::Salt, false), Req::Due);
    clock.advance(W);
    let before = m.word();
    let marker = m.marker_stat();
    // The swap alone, as a checkout makes it: nothing raised, marker as it was.
    assert!(m.word.swap(before, before | word::STARTING).is_ok());
    let w = m.word();
    assert!(word::starting(w));
    assert_eq!(word::stmt(w), word::stmt(before));
    assert_eq!(word::due(w), word::due(before));
    assert_eq!(m.marker_stat(), marker);
    // A second checkout meanwhile takes nothing.
    let mut conn = m.conn_state(None);
    let stmt = conn.stmt_gen;
    assert_eq!(m.checkout(&mut conn), Checkout::Keep);
    assert_eq!(conn.stmt_gen, stmt);
    // The next step finishes the take: a fresh salt, then the raise and the
    // due and starting bits cleared, then the window.
    let t = m.ticket();
    m.arrive(t, Some(&read(1)));
    let w = m.word();
    assert!(!word::starting(w));
    assert_eq!(word::due(w), 0);
    assert_ne!(word::stmt(w), word::stmt(before));
    assert_ne!(m.marker_stat(), marker);
    assert_eq!(m.request(Action::Salt, false), Req::Due, "a new window");
}

// covers: R-1270, T-0318
#[test]
fn an_adoption_whose_step_a_checkouts_swap_lands_in_takes_no_salt() {
    let (m, clock) = machine(true, false, 1);
    assert_eq!(m.request(Action::Salt, false), Req::Taken);
    assert_eq!(m.request(Action::Salt, false), Req::Due);
    clock.advance(W);
    let w = m.word();
    assert!(m.word.swap(w, w | word::STARTING).is_ok());
    // on_moved itself: its swap clears the starting bit with the due bits.
    {
        let mut inner = m.lock();
        m.on_moved(&mut inner, 2);
    }
    let w = m.word();
    assert!(!word::starting(w));
    assert_eq!(word::due(w), 0);
    assert_eq!(m.marker_stat().as_deref(), Some("g2"), "no salt beside it");
    assert_eq!(Counters::get(&m.counters.salts_added), 1);
}

// ---- The epoch and replacements (R-0981) ------------------------------------

// covers: R-0981, T-0318
#[test]
fn the_epoch_decides_which_connections_are_old() {
    let (m, clock) = machine(false, false, 1);
    let before = m.conn_state(None);
    clock.advance(Duration::from_secs(1));
    let (old, epoch) = m.old(&before, None, None);
    assert!(old, "opened before the epoch's start");
    clock.advance(Duration::from_secs(1));
    let after = m.conn_state(None);
    assert!(!m.old(&after, None, None).0);
    // Replacements: the extra first, then in the slot once it's taken.
    assert_eq!(m.replacement(epoch, || true), Replacement::Extra);
    assert_eq!(
        m.replacement(epoch, || true),
        Replacement::InSlot,
        "one extra per pool"
    );
    m.replaced(epoch, Replacement::Extra, Opened::Ok);
    m.replaced(epoch, Replacement::InSlot, Opened::Ok);
    assert_eq!(
        m.replacement(epoch, || true),
        Replacement::InSlot,
        "the extra is the old connection's until its server process has ended"
    );
    m.replaced(epoch, Replacement::InSlot, Opened::Ok);
    m.extra_ended(|| ());
    assert_eq!(
        m.replacement(epoch, || false),
        Replacement::InSlot,
        "budget full"
    );
    m.replaced(epoch, Replacement::InSlot, Opened::Ok);
    // 53300 beside the old connection ends the epoch's extras: four
    // replacements decided one after another make five opens.
    assert_eq!(m.replacement(epoch, || true), Replacement::Extra);
    m.replaced(epoch, Replacement::Extra, Opened::TooMany);
    m.extra_ended(|| ());
    for _ in 0..4 {
        assert_eq!(m.replacement(epoch, || true), Replacement::InSlot);
        m.replaced(epoch, Replacement::InSlot, Opened::Ok);
    }
    assert!(!m.suspended(), "53300 on the extra suspends nothing");
    // The next epoch tries the extra again.
    clock.advance(W);
    let (_, next) = m.old(&before, None, None);
    assert_ne!(next, epoch);
    assert_eq!(m.replacement(next, || true), Replacement::Extra);
    // A failed open suspends its epoch: no connection is old then.
    m.replaced(next, Replacement::Extra, Opened::Failed);
    m.extra_ended(|| ());
    assert!(m.suspended());
    assert!(!m.old(&before, None, None).0);
    // ... but a failure after a newer epoch started leaves the newer one.
    clock.advance(W);
    let (_, newest) = m.old(&before, None, None);
    m.replaced(next, Replacement::InSlot, Opened::Failed);
    assert!(!m.suspended());
    assert!(m.old(&before, None, None).0);
    let _ = newest;
    // The epoch ends stale_cooldown after its start.
    clock.advance(W);
    let fresh = m.conn_state(None);
    clock.advance(Duration::from_secs(1));
    assert!(m.old(&fresh, None, None).0, "a new epoch after the end");
}

// covers: R-0981, R-0650
#[test]
fn the_extras_end_gives_back_the_bit_and_the_budget_in_one_step_of_its_own() {
    // Review 2's S14-16: a call dropped during the extra's open gives both
    // back together, and neither suspends the epoch nor ends its extras.
    let (m, clock) = machine(false, false, 1);
    let before = m.conn_state(None);
    clock.advance(Duration::from_secs(1));
    let (_, epoch) = m.old(&before, None, None);
    let budget = std::cell::Cell::new(0);
    let take = || {
        budget.set(budget.get() + 1);
        true
    };
    assert_eq!(m.replacement(epoch, take), Replacement::Extra);
    assert_eq!(budget.get(), 1);
    m.extra_ended(|| budget.set(budget.get() - 1));
    assert_eq!(budget.get(), 0, "the budget given back in the step");
    assert!(!m.suspended());
    assert_eq!(
        m.replacement(epoch, take),
        Replacement::Extra,
        "the pool's bit given back, and the epoch's extras not ended"
    );
    // The step after an open that succeeded gives back neither: both stay
    // taken until the old connection's server process has ended.
    m.replaced(epoch, Replacement::Extra, Opened::Ok);
    assert_eq!(budget.get(), 1);
    assert_eq!(m.replacement(epoch, take), Replacement::InSlot);
    assert_eq!(budget.get(), 1, "no budget taken without the bit");
    m.extra_ended(|| budget.set(budget.get() - 1));
    assert_eq!(budget.get(), 0);
    assert_eq!(m.replacement(epoch, take), Replacement::Extra);
}

// covers: R-0981, T-0318
#[test]
fn several_servers_judge_a_connection_by_its_own_server() {
    let (m, clock) = machine(false, true, 1);
    clock.advance(Duration::from_secs(1));
    let at_open = Read {
        n: 1,
        xmin: Some(755),
        lowest: 4_294_968_050,
        next: 4_294_968_050,
    };
    let under = OpenedUnder::from_read(&at_open);
    // C: the first full xid at or after the lowest whose low bits are 755.
    assert_eq!(under.c as u32, 755);
    assert!(under.c >= at_open.lowest);
    let conn = m.conn_state(Some(under));
    // Unchanged: not old by its server; opened since the epoch: not old.
    let t = m.ticket();
    assert!(!m.old(&conn, Some(t), Some(&at_open)).0);
    // Its server's comment written again with the same <n>: a new xmin.
    let t = m.ticket();
    let again = Read {
        xmin: Some(800),
        ..at_open
    };
    assert!(m.old(&conn, Some(t), Some(&again)).0);
    // After xid wraparound the same 32 bits, with the next xid past C.
    let wrapped = Read {
        next: under.c + 1,
        ..at_open
    };
    assert!(under.changed(&wrapped));
    // No row at open and none now, the next xid past C.
    let none = Read {
        n: 0,
        xmin: None,
        lowest: 2000,
        next: 2000,
    };
    let u = OpenedUnder::from_read(&none);
    assert_eq!(u.c, 2000);
    assert!(!u.changed(&none));
    assert!(u.changed(&Read { next: 2001, ..none }));
    // A suspended epoch makes no connection old.
    let (_, e) = m.old(&conn, None, None);
    m.replaced(e, Replacement::InSlot, Opened::Failed);
    let t = m.ticket();
    assert!(!m.old(&conn, Some(t), Some(&again)).0);
}

// ---- Pending entries and the cool-down --------------------------------------

// covers: R-0718, R-1270, T-0318
#[test]
fn pending_entries_keep_a_statement_unnamed_until_they_end() {
    let (m, clock) = machine(false, false, 1);
    let mut conn = m.conn_state(None);
    assert_eq!(
        m.before_run(&mut conn, 42).entry,
        None,
        "count 0: no lookup"
    );
    m.entry(42, 7, false, false);
    assert_eq!(word::count(m.word()), 1, "the count is in the word");
    let e = m.before_run(&mut conn, 42).entry.unwrap();
    assert_eq!(
        (e.bytes, e.marked, e.xx, e.replace),
        (Some(7), false, false, false)
    );
    assert_eq!(e.first_code(), "22P02");
    assert_eq!(m.before_run(&mut conn, 43).entry, None);
    // A later signal moves the bytes and sets the bits by its own signal,
    // never its expiry.
    clock.advance(Duration::from_secs(30));
    m.entry(42, 8, true, false);
    let e = m.lookup(42, m.now()).unwrap();
    assert_eq!((e.bytes, e.marked), (Some(8), true));
    assert_eq!(e.first_code(), "0A000");
    m.entry(42, 9, false, true);
    let e = m.lookup(42, m.now()).unwrap();
    assert_eq!((e.marked, e.xx, e.first_code()), (false, true, "XX000"));
    assert!(m.mark_replace(42, 9));
    assert!(m.lookup(42, m.now()).unwrap().replace);
    assert!(!m.mark_replace(42, 1), "other bytes");
    // Ending its confirming role clears the bytes only if they're still the
    // entry's; the entry stays.
    m.end_confirm(42, 1);
    assert_eq!(m.lookup(42, m.now()).unwrap().bytes, Some(9));
    m.end_confirm(42, 9);
    assert_eq!(m.lookup(42, m.now()).unwrap().bytes, None);
    // It expires stale_pending_expiry after its creation: the pending check
    // before a cached run sees no entry from then on, with no step run in
    // between to remove it (review 1's S14-4), one nanosecond before it does.
    clock.advance(Duration::from_secs(30) - Duration::from_nanos(1));
    assert!(m.before_run(&mut conn, 42).entry.is_some(), "not yet");
    clock.advance(Duration::from_nanos(1));
    assert_eq!(m.before_run(&mut conn, 42).entry, None);
    assert_eq!(m.lookup(42, m.now()), None);
    assert_eq!(word::count(m.word()), 1, "until a step expires it");
    m.tick();
    assert_eq!(word::count(m.word()), 0);
    // The oldest is dropped at the cap.
    let small = Machine::with_clock(
        Cfg {
            pending_max: 2,
            cooldown_max: 2,
            ..cfg(true, false)
        },
        Box::new(TestClock::default()),
    );
    small.entry(1, 1, false, false);
    small.entry(2, 1, false, false);
    small.entry(3, 1, false, false);
    assert_eq!(small.lookup(1, small.now()), None);
    assert!(small.lookup(3, small.now()).is_some());
    small.cooldown(1);
    small.cooldown(2);
    small.cooldown(3);
    assert!(!small.in_cooldown(1) && small.in_cooldown(2) && small.in_cooldown(3));
    // Taking an action removes every pending and cool-down entry.
    assert_eq!(small.request(Action::Salt, false), Req::Taken);
    assert_eq!(small.table_sizes(), (0, 0));
    // Pending entries off: none kept.
    for off in [
        Cfg {
            pending_expiry: None,
            ..cfg(false, false)
        },
        Cfg {
            pending_expiry: Some(Duration::ZERO),
            ..cfg(false, false)
        },
        Cfg {
            pending_max: 0,
            ..cfg(false, false)
        },
    ] {
        let m = Machine::with_clock(off, Box::new(TestClock::default()));
        m.entry(1, 1, false, false);
        assert_eq!(m.lookup(1, m.now()), None);
    }
}

// covers: R-1246, T-0318
#[test]
fn the_cool_down_ends_after_stale_cooldown() {
    let (m, clock) = machine(true, false, 1);
    m.cooldown(9);
    assert!(m.in_cooldown(9));
    clock.advance(W);
    assert!(!m.in_cooldown(9));
    m.cooldown(9);
    let t = m.ticket();
    assert!(m.arrive(t, Some(&read(2))), "a moved <n> removes it");
    assert!(!m.in_cooldown(9));
}

// covers: R-1270, T-0318
#[test]
fn a_cached_run_clears_a_connection_behind_either_generation() {
    for pooled in [false, true] {
        let (m, _) = machine(pooled, false, 1);
        let mut conn = m.conn_state(None);
        assert!(!m.before_run(&mut conn, 1).cleared);
        m.request(if pooled { Action::Salt } else { Action::Clear }, false);
        assert!(m.before_run(&mut conn, 1).cleared);
        assert!(!m.before_run(&mut conn, 1).cleared, "once");
        if !pooled {
            m.raise_connection_generation();
            assert!(m.before_run(&mut conn, 1).cleared);
            assert_eq!(m.checkout(&mut conn), Checkout::Replace, "still replaced");
        }
    }
}

// ---- Real threads through the stale lock -------------------------------------

// covers: R-1270, R-0982, T-0318
#[test]
fn eight_threads_at_once_take_one_action() {
    for _ in 0..1000 {
        let (m, _) = machine(false, false, 1);
        let m = Arc::new(m);
        let taken: Vec<Req> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..8)
                .map(|i| {
                    let m = Arc::clone(&m);
                    s.spawn(move || {
                        m.request(
                            if i % 2 == 0 {
                                Action::Clear
                            } else {
                                Action::Replace
                            },
                            false,
                        )
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(taken.iter().filter(|r| **r == Req::Taken).count(), 1);
        assert_eq!(taken.iter().filter(|r| **r == Req::Due).count(), 7);
    }
}

// covers: R-1270, R-0982, T-0318
#[test]
fn eight_checkouts_after_a_window_take_the_due_action_once() {
    for _ in 0..1000 {
        let (m, clock) = machine(false, false, 1);
        m.request(Action::Clear, false);
        m.request(Action::Clear, false);
        clock.advance(W);
        let m = Arc::new(m);
        let before = word::stmt(m.word());
        std::thread::scope(|s| {
            for _ in 0..8 {
                let m = Arc::clone(&m);
                s.spawn(move || {
                    let mut c = m.conn_state(None);
                    m.checkout(&mut c);
                });
            }
        });
        assert_eq!(
            word::stmt(m.word()),
            (before + 1) & ((1 << word::STMT_BITS) - 1)
        );
        assert_eq!(Counters::get(&m.counters.actions_taken), 2);
        assert_eq!(m.request(Action::Clear, false), Req::Due);
    }
}

// covers: R-1270, R-0982, T-0318
#[test]
fn with_the_window_closed_after_a_moved_n_eight_requests_take_one_action() {
    for i in 0..1000 {
        let (m, _) = machine(false, false, 1);
        assert_eq!(m.request(Action::Clear, false), Req::Taken);
        let m = Arc::new(m);
        // A migration moved <n> to 2: eight calls' reads find it, some sent
        // before the first applies, so they overlap it, the rest after, so
        // they count; each requests with its read in one step.
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let taken: Vec<Req> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..8)
                .map(|j| {
                    let (m, barrier) = (Arc::clone(&m), Arc::clone(&barrier));
                    s.spawn(move || {
                        let early = (i + j) % 2 == 0;
                        let t = early.then(|| m.ticket());
                        barrier.wait();
                        let t = t.unwrap_or_else(|| m.ticket());
                        let action = if j % 3 == 0 {
                            Action::Replace
                        } else {
                            Action::Clear
                        };
                        m.request_read(action, t, Some(&read(2))).1
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(
            taken.iter().filter(|r| **r == Req::Taken).count(),
            1,
            "{taken:?}"
        );
        assert_eq!(taken.iter().filter(|r| **r == Req::Due).count(), 7);
        assert_eq!(m.last_read_n(), Some(2));
        assert_eq!(Counters::get(&m.counters.actions_taken), 2);
    }
}

// covers: R-1270, R-0981, T-0318
#[test]
fn a_read_held_before_its_step_while_a_newer_read_starts_an_epoch_gives_one_epoch() {
    for _ in 0..1000 {
        let (m, clock) = machine(false, false, 1);
        clock.advance(Duration::from_secs(1));
        let conn = m.conn_state(None);
        clock.advance(Duration::from_secs(1));
        let (sent_tx, sent_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let (held, newer) = std::thread::scope(|s| {
            // The hook: a session-class failure's read is sent, finds the
            // old <n>, and its result is held before its step.
            let (mr, cr) = (&m, &conn);
            let held = s.spawn(move || {
                let t = mr.ticket();
                sent_tx.send(()).unwrap();
                got(&go_rx);
                mr.old(cr, Some(t), Some(&read(1)))
            });
            got(&sent_rx);
            // Another call's read, sent after it, arrives with a new <n> and
            // starts an epoch under it.
            let newer = s
                .spawn(|| {
                    let t = m.ticket();
                    m.old(&conn, Some(t), Some(&read(2)))
                })
                .join()
                .unwrap();
            go_tx.send(()).unwrap();
            (held.join().unwrap(), newer)
        });
        assert_eq!(held.1, newer.1, "the held read's step started none");
        assert_eq!(Counters::get(&m.counters.stale_epochs), 1);
        assert_eq!(m.last_read_n(), Some(2), "it counted as the last-read <n>");
        assert!(held.0 && newer.0, "opened before the epoch's start");
    }
}

// covers: R-1270, T-0318
#[test]
fn a_step_paused_holding_the_stale_lock_never_makes_a_reads_io_wait() {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{Sender, channel};
    for _ in 0..1000 {
        let (m, _) = machine(false, false, 1);
        let (in_step_tx, in_step_rx) = channel::<()>();
        let (go_tx, go_rx) = channel::<()>();
        let ending = Arc::new(AtomicBool::new(false));
        let hook_state = (
            std::sync::Mutex::new(in_step_tx),
            std::sync::Mutex::new(go_rx),
            Arc::clone(&ending),
        );
        assert!(
            m.hook
                .set(Box::new(move |p| {
                    if p == Point::Step && std::thread::current().name() == Some("paused") {
                        let tx: Sender<()> = hook_state.0.lock().unwrap().clone();
                        tx.send(()).unwrap();
                        got(&hook_state.1.lock().unwrap());
                        hook_state.2.store(true, Ordering::SeqCst);
                    }
                }))
                .is_ok()
        );
        let (sent_tx, sent_rx) = channel::<u64>();
        std::thread::scope(|s| {
            let paused = std::thread::Builder::new()
                .name("paused".into())
                .spawn_scoped(s, || m.request(Action::Clear, false))
                .unwrap();
            got(&in_step_rx);
            // Another call's read is sent and arrives while the step holds
            // the lock: its ticket and its I/O need no lock.
            let reader = s.spawn(|| {
                let t = m.ticket();
                sent_tx.send(t).unwrap();
                let moved = m.arrive(t, Some(&read(2)));
                // Its step ran once the paused one ended.
                assert!(ending.load(Ordering::SeqCst), "after the paused step");
                moved
            });
            let t = got(&sent_rx);
            assert_eq!(t, 1, "sent while the other step holds the lock");
            assert!(m.inner.try_lock().is_err(), "still held");
            go_tx.send(()).unwrap();
            assert_eq!(paused.join().unwrap(), Req::Taken);
            assert!(reader.join().unwrap(), "its step applied the new <n>");
        });
        assert_eq!(m.last_read_n(), Some(2));
    }
}

/// A hook that, at a step's `BeforeSwap`, the first time only, lets a
/// checkout's compare-and-swap land and waits for it.
fn landing_hook(m: &Machine, go: std::sync::mpsc::Sender<()>) {
    landing_hook_at(m, Point::BeforeSwap, go);
}

/// The same at `at`.
fn landing_hook_at(m: &Machine, at: Point, go: std::sync::mpsc::Sender<()>) {
    let (won_tx, won_rx) = std::sync::mpsc::channel::<()>();
    let once = std::sync::atomic::AtomicBool::new(false);
    let state = (
        std::sync::Mutex::new(go),
        std::sync::Mutex::new(won_rx),
        std::sync::Mutex::new(won_tx),
    );
    assert!(
        m.hook
            .set(Box::new(move |p| match p {
                p if p == at && !once.swap(true, Ordering::SeqCst) => {
                    state.0.lock().unwrap().send(()).unwrap();
                    got(&state.1.lock().unwrap());
                }
                Point::CheckoutWon => {
                    let _ = state.2.lock().unwrap().send(());
                }
                _ => {}
            }))
            .is_ok()
    );
}

// covers: R-1270, R-0982, T-0318
#[test]
fn a_checkouts_swap_landing_between_a_steps_gate_and_its_swap_leaves_one_action() {
    for _ in 0..1000 {
        let (m, clock) = machine(false, false, 1);
        assert_eq!(m.request(Action::Clear, false), Req::Taken);
        assert_eq!(m.request(Action::Replace, false), Req::Due);
        clock.advance(W);
        let before = m.word();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        landing_hook(&m, go_tx);
        let mut conn = m.conn_state(None);
        let req = std::thread::scope(|s| {
            // The step judges the gate open (the window ended) and, before
            // its own swap, a checkout's swap wins the due *replace*.
            let step = std::thread::Builder::new()
                .name("step".into())
                .spawn_scoped(s, || m.request(Action::Clear, false))
                .unwrap();
            got(&go_rx);
            let checkout = s.spawn(|| m.checkout(&mut conn));
            let req = step.join().unwrap();
            assert_eq!(checkout.join().unwrap(), Checkout::Replace);
            req
        });
        assert_eq!(req, Req::Due, "that step's request is due");
        assert_eq!(
            Counters::get(&m.counters.actions_taken),
            2,
            "one action: the due one"
        );
        let w = m.word();
        assert_eq!(word::conn(w), word::conn(word::raise_conn(before)));
        assert_eq!(word::stmt(w), word::stmt(before), "no second action");
        assert_eq!(word::due(w), Action::Clear as u8);
        assert!(!word::starting(w));
    }
}

// covers: R-1270, R-0982, T-0318
#[test]
fn a_checkouts_take_begun_inside_a_step_that_moves_n_is_finished_under_the_n_it_began_under() {
    // T-0318's case (review 1's S14-3): straight to Postgres, a *clear* due,
    // its window ended and a pending entry; a checkout's compare-and-swap
    // lands inside the read's step after its `arrive`, at `on_moved`'s entry
    // removal or at its request's `take`. The begun take is finished under
    // the `<n>` the step started with, 1, so its window doesn't close the
    // gate to the read's own *replace*, which is taken at once.
    for at in [Point::Moved, Point::BeforeSwap] {
        for _ in 0..200 {
            let (m, clock) = machine(false, false, 1);
            assert_eq!(m.request(Action::Clear, false), Req::Taken);
            assert_eq!(m.request(Action::Clear, false), Req::Due);
            m.entry(hash(b"stmt"), hash(b"bytes"), false, false);
            clock.advance(W);
            let before = m.word();
            let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
            landing_hook_at(&m, at, go_tx);
            let mut conn = m.conn_state(None);
            let t = m.ticket();
            let (moved, req) = std::thread::scope(|s| {
                let step = s.spawn(|| m.request_read(Action::Replace, t, Some(&read(2))));
                got(&go_rx);
                let checkout = s.spawn(|| m.checkout(&mut conn));
                let out = step.join().unwrap();
                assert_eq!(checkout.join().unwrap(), Checkout::Replace, "{at:?}");
                out
            });
            assert!(moved, "{at:?}");
            assert_eq!(req, Req::Taken, "{at:?}: the read's own replace");
            assert_eq!(
                Counters::get(&m.counters.actions_taken),
                3,
                "{at:?}: the first clear, the due one and the replace"
            );
            assert_eq!(Counters::get(&m.counters.actions_deferred), 1, "{at:?}");
            let w = m.word();
            assert_eq!(
                word::stmt(w),
                word::stmt(word::raise_stmt(before)),
                "{at:?}"
            );
            assert_eq!(
                word::conn(w),
                word::conn(word::raise_conn(before)),
                "{at:?}"
            );
            assert_eq!(word::due(w), 0, "{at:?}");
            assert!(!word::starting(w), "{at:?}");
            assert_eq!(m.table_sizes(), (0, 0), "{at:?}");
            let window = m.inner.lock().unwrap().window.unwrap();
            assert_eq!(window.n, 2, "{at:?}: the replace's window");
        }
    }
}

// covers: R-1270, R-1246, T-0318
#[test]
fn behind_pgbouncer_a_held_finish_take_lets_no_run_clear_or_prepare_under_the_new_generation() {
    for _ in 0..1000 {
        let (m, clock) = machine(true, false, 1);
        assert_eq!(m.request(Action::Salt, false), Req::Taken);
        assert_eq!(m.request(Action::Salt, false), Req::Due);
        let conns: Vec<ConnState> = (0..4).map(|_| m.conn_state(None)).collect();
        let old_marker = m.marker_text().unwrap();
        clock.advance(W);
        let (won_tx, won_rx) = std::sync::mpsc::channel::<()>();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let state = (std::sync::Mutex::new(won_tx), std::sync::Mutex::new(go_rx));
        assert!(
            m.hook
                .set(Box::new(move |p| {
                    if p == Point::CheckoutWon && std::thread::current().name() == Some("taker") {
                        state.0.lock().unwrap().send(()).unwrap();
                        got(&state.1.lock().unwrap());
                    }
                }))
                .is_ok()
        );
        let mut taker_conn = m.conn_state(None);
        let after: Vec<(bool, String)> = std::thread::scope(|s| {
            let taker = std::thread::Builder::new()
                .name("taker".into())
                .spawn_scoped(s, || m.checkout(&mut taker_conn))
                .unwrap();
            got(&won_rx);
            // While finish_take is held: other threads check out and run a
            // cached statement on every connection.
            let during: Vec<_> = conns
                .iter()
                .cloned()
                .map(|mut c| {
                    let m = &m;
                    s.spawn(move || {
                        let co = m.checkout(&mut c);
                        let b = m.before_run(&mut c, 7);
                        (co, b.cleared, m.marker_text().unwrap(), c)
                    })
                })
                .collect();
            let during: Vec<_> = during.into_iter().map(|h| h.join().unwrap()).collect();
            for (co, cleared, marker, _) in &during {
                assert_eq!(*co, Checkout::Keep);
                assert!(!cleared, "no cache cleared before finish_take");
                assert_eq!(
                    *marker, old_marker,
                    "the old text, under the old generation"
                );
            }
            go_tx.send(()).unwrap();
            assert_eq!(taker.join().unwrap(), Checkout::Clear);
            during
                .into_iter()
                .map(|(_, _, _, mut c)| {
                    let b = m.before_run(&mut c, 7);
                    (b.cleared, m.marker_text().unwrap())
                })
                .collect()
        });
        for (cleared, marker) in after {
            assert!(cleared, "the next cached run clears its caches");
            assert_ne!(marker, old_marker, "and prepares under the new salt");
            assert!(marker.starts_with("/* morm g1."), "{marker}");
        }
        assert_eq!(Counters::get(&m.counters.salts_added), 2);
    }
}

// covers: R-0981, T-0318
#[test]
fn two_replacements_decided_at_once_open_one_extra() {
    for _ in 0..1000 {
        let (m, clock) = machine(false, false, 1);
        let conn = m.conn_state(None);
        clock.advance(Duration::from_secs(1));
        let (old, epoch) = m.old(&conn, None, None);
        assert!(old);
        let barrier = std::sync::Barrier::new(2);
        let hows: Vec<Replacement> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..2)
                .map(|_| {
                    s.spawn(|| {
                        barrier.wait();
                        // The process's budget has room above max + 1.
                        m.replacement(epoch, || true)
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(
            hows.iter().filter(|h| **h == Replacement::Extra).count(),
            1,
            "one momentary extra, the other in its slot: within max + 1"
        );
        assert_eq!(
            hows.iter().filter(|h| **h == Replacement::InSlot).count(),
            1
        );
    }
}

// covers: R-0981, T-0318
#[test]
fn a_replacement_failing_after_a_newer_epoch_started_leaves_it_unsuspended() {
    for _ in 0..1000 {
        let (m, clock) = machine(false, false, 1);
        let conn = m.conn_state(None);
        clock.advance(Duration::from_secs(1));
        let (_, first) = m.old(&conn, None, None);
        let (decided_tx, decided_rx) = std::sync::mpsc::channel::<()>();
        let (newer_tx, newer_rx) = std::sync::mpsc::channel::<u64>();
        let (mr, cr, clk) = (&m, &conn, &clock);
        std::thread::scope(|s| {
            s.spawn(move || {
                let how = mr.replacement(first, || true);
                decided_tx.send(()).unwrap();
                let newer = got(&newer_rx);
                assert_ne!(newer, first);
                mr.replaced(first, how, Opened::Failed);
            });
            s.spawn(move || {
                got(&decided_rx);
                clk.advance(W);
                let (_, newer) = mr.old(cr, None, None);
                newer_tx.send(newer).unwrap();
            });
        });
        assert!(!m.suspended(), "the newer epoch isn't suspended");
        assert!(m.old(&conn, None, None).0);
    }
}

/// A clock that counts its reads: its one dynamic call.
struct CountingClock(Arc<AtomicU64>);

impl Clock for CountingClock {
    fn now(&self) -> Duration {
        self.0.fetch_add(1, Ordering::SeqCst);
        Duration::from_secs(1)
    }
}

// covers: R-0726, R-0723
#[test]
fn a_checkout_and_a_cached_run_with_nothing_stale_make_no_dynamic_call_and_take_no_lock() {
    let calls = Arc::new(AtomicU64::new(0));
    let m = Machine::with_clock(
        cfg(false, false),
        Box::new(CountingClock(Arc::clone(&calls))),
    );
    let t = m.ticket();
    m.arrive(t, Some(&read(1)));
    let mut conn = m.conn_state(None);
    let before = calls.load(Ordering::SeqCst);
    // The stale lock is held by this thread: a hot path that took it would
    // block forever, so these calls prove they don't.
    let guard = m.lock();
    for i in 0..10_000 {
        assert_eq!(m.checkout(&mut conn), Checkout::Keep);
        assert_eq!(
            m.before_run(&mut conn, i),
            Before {
                cleared: false,
                entry: None
            }
        );
    }
    drop(guard);
    assert_eq!(calls.load(Ordering::SeqCst), before, "no dyn Clock call");
}
