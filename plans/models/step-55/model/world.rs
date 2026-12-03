// The load: calls and world events, and the end-of-sequence checks.
use crate::calls::*;
use crate::core::*;

pub fn respec(s: &mut Sim, sp: Spec) -> Spec {
    let mut x = draw(s);
    x.stmt = sp.stmt;
    x.path = sp.path;
    x.shape = sp.shape;
    x
}
pub fn draw(s: &mut Sim) -> Spec {
    let k = match s.c.only {
        Some(x) => x,
        None => {
            let mut v = vec![CAST, COL, PATH, F, ST, H];
            for (on, x) in [(s.c.both_stmt, BOTH), (s.c.trig, TRIG), (s.c.stc, STC), (s.c.nocast, NOC), (s.c.twot, TWO)] {
                if on {
                    v.push(x);
                }
            }
            v[s.rng.n(v.len() as u64) as usize]
        }
    };
    let val = s.rng.n(8) as u8;
    let u = s.rng.f();
    let label = if !s.c.client {
        if u < 0.78 { Label::Shared } else { Label::Newest }
    } else if u < 0.70 {
        Label::Shared
    } else if u < 0.90 {
        Label::Newest
    } else if u < 0.95 {
        Label::Bad
    } else if (s.c.retired_real || s.c.fault == 40) && s.rng.p(0.5) {
        Label::RetReal
    } else {
        Label::RetX
    };
    if s.c.one_value {
        return Spec { stmt: k, val: 0, label, path: s.rng.n(2) as u8, shape: s.rng.n(2) as u8 };
    }
    let shape = if s.c.client { s.rng.n(2) as u8 } else { 0 };
    Spec { stmt: k, val, label, path: s.rng.n(2) as u8, shape }
}
fn call(s: &mut Sim, sp: Spec) {
    let now = s.now;
    let p = s.rng.n(s.c.procs as u64) as usize;
    let u = s.rng.f();
    let (tx, held, two) = (s.c.tx, s.c.held, s.c.two);
    if u < tx {
        let retry = if s.c.retry0 { 0 } else if s.c.retry2 { 2 } else { s.rng.n(3) as u32 };
        let rr0 = s.c.rr;
        let rr = s.rng.p(rr0);
        let n = if s.rng.p(two) { 2 } else { 1 };
        let mut v = vec![];
        for i in 0..n {
            let x = if i == 0 { sp } else { draw(s) };
            let q = s.c.sp;
            v.push((x, s.rng.p(q)));
        }
        s.spawn(Box::pin(call_tx(p, v, retry, rr)), now);
    } else if u < tx + held {
        let (two, ap, lg) = (s.c.held_two, s.c.held_app, s.c.long);
        let app = s.rng.p(ap);
        let mut v = vec![sp];
        if s.rng.p(lg) {
            let k = s.rng.r(2, 8);
            for _ in 1..k {
                let x = draw(s);
                v.push(x);
            }
            s.spawn(Box::pin(call_held_long(p, v, app)), now);
            return;
        }
        if s.rng.p(two) {
            let x = draw(s);
            v.push(x);
        }
        s.spawn(Box::pin(call_held(p, v, app)), now);
    } else {
        // outside a transaction a search_path can't be set for one
        let mut sp = sp;
        if !s.c.path_out {
            sp.path = 0;
        }
        s.spawn(Box::pin(call_out(p, sp)), now);
    }
}
async fn call_held_long(p: usize, v: Vec<Spec>, app: bool) {
    // kept for up to 3 s: the gaps are up to 3 s / 8 each
    call_held_gap(p, v, app, 3 * S / 8).await
}

// the thirty-second review's FJ2: each server replays a change at its own delay, up to 0.8 s, in order; a migration's
// type change and its <n> replay there together, at one time per server
fn lag_times(s: &mut Sim) -> Vec<u64> {
    let now = s.now;
    if let Some((t, v)) = &s.db.mig_t {
        if *t == now {
            return v.clone();
        }
    }
    let lag = s.lagmode();
    let mut v = vec![];
    for k in 0..s.c.servers {
        let d = if let Some(f) = &s.db.force_d { f[k] } else if s.c.servers > 1 { s.rng.r(0, 800 * MS) } else { 0 };
        let mut last = s.db.replay[k].last().unwrap().0;
        if lag {
            last = last.max(*s.db.tlag[k].last().unwrap());
            // option (b) on xid wraparound: WAL replays in order, the xid world's records included
            last = last.max(s.xs.wal_last[k]);
        }
        v.push((now + d).max(last + 1));
    }
    s.db.mig_t = Some((now, v.clone()));
    v
}
pub fn bump(s: &mut Sim, n: i64) {
    let now = s.now;
    s.db.n = n;
    s.db.nhist.push((now, n));
    let ts = lag_times(s);
    for k in 0..s.c.servers {
        s.db.replay[k].push((ts[k], n));
    }
    // option (b) on xid wraparound: a committed write of the comment row, its writer's xid and its version
    s.xwrite(n, &ts);
}
pub fn swap(s: &mut Sim, st: TS) {
    let now = s.now;
    // a migration's change replays with its <n>; one made by hand replays at its own delays, straight to Postgres
    // with several servers, and at once elsewhere, as before
    let ts = if st == TS::Retired || s.lagmode() { lag_times(s) } else { vec![now; s.c.servers] };
    let l = s.db.types.last_mut().unwrap();
    *l = (st, now, now);
    s.db.types.push((TS::Cur, now, u64::MAX));
    let nv = s.db.vmig.len() - 1;
    s.db.vmig[nv] = st == TS::Retired;
    s.db.vmig.push(false);
    for k in 0..s.c.servers {
        s.db.tlag[k].push(ts[k]);
    }
    s.db.last_change = now;
}
// the thirty-third review's FK1: the comment removed by hand, DROP SCHEMA _morm or COMMENT ON SCHEMA _morm IS NULL,
// which lowers <n> to 0 and leaves no row: a committed write (a delete) of the row, replayed as any lowering
pub fn remove_comment(s: &mut Sim) {
    s.xs.norow_next = true;
    bump(s, 0);
    s.inc("(k) removals of the comment by hand");
}
pub fn migrate_now(s: &mut Sim) {
    swap(s, TS::Retired);
    s.db.resets += 1;
    let n = s.db.n + 1;
    bump(s, n);
    let (r, c) = (s.c.mig_refresh, s.c.mig_col);
    if s.rng.p(r) {
        s.db.refresh += 1;
    } else if s.rng.p(c) {
        col(s);
    }
    if s.c.pooled && s.rng.p(0.5) {
        reconnect(s);
    }
}
async fn slow_mig(i: usize, sub: bool, d: u64) {
    sleep(d).await;
    let s = w();
    s.xs.parent = Some((i, sub));
    migrate_now(s);
}
fn col(s: &mut Sim) {
    let now = s.now;
    s.db.col += 1;
    s.db.colhist.push(now);
    s.db.last_change = now;
}
fn reconnect(s: &mut Sim) {
    s.db.last_reconnect = s.now;
    if s.c.fault == 105 || s.c.fault == 106 {
        return; // a break: PgBouncer keeps its sessions
    }
    for j in 0..s.srv.len() {
        if s.srv[j].busy {
            s.srv[j].kill = true;
        } else {
            s.srv[j].sess = s.new_sess();
        }
    }
}
fn world(s: &mut Sim) {
    let mix = s.c.mix;
    let tot: f64 = mix.iter().sum();
    let mut u = s.rng.f() * tot;
    let mut k = 0;
    while k < 8 && u >= mix[k] {
        u -= mix[k];
        k += 1;
    }
    let now = s.now;
    match k {
        0 => {
            // option (b) on xid wraparound: a share of cutovers take their xid before they commit, the write at top
            // level or in a subtransaction of its own
            if s.c.xslow > 0.0 && s.xrng.p(s.c.xslow) {
                let i = s.xtake(1, true, true);
                let sub = s.xrng.p(0.5);
                let d = s.xrng.r(MS, 100 * MS);
                s.inc("(h) cutovers that took their xid before they commit");
                s.spawn(Box::pin(slow_mig(i, sub, d)), now);
                return;
            }
            migrate_now(s);
        }
        1 => {
            let n = (s.db.n - s.rng.r(1, 2) as i64).max(0);
            if n != s.db.n {
                bump(s, n);
            }
        }
        2 => swap(s, TS::Dropped),
        3 => {
            // how the kept type is renamed or moved changes only its message's text, which nothing reads now
            swap(s, TS::Kept)
        }
        4 => col(s),
        5 => {}
        6 => {
            s.db.stored_bad = s.c.client && !s.db.stored_bad;
            // FG1: text that stops holding _morm_retired_x holds a good label half the time, else NULL, no row, or
            // a value its function fails on another way
            // FG1_OFF=1 keeps the earlier world, a good label only, to compare the outputs with the last round's
            if s.c.client && !s.db.stored_bad && std::env::var_os("FG1_OFF").is_none() {
                s.db.stored_alt = match s.rng.r(0, 4) { 0 | 1 => 0, 2 => 1, 3 => 2, _ => 3 };
                // the thirtieth review's FH1: of the values its function fails on another way, a third fail with
                // another 22P02 from enum_in, another bad label, and a third with one from another routine, bad text
                // for a number; FH1_OFF=1 keeps the last round's world, which draws nothing more
                if s.db.stored_alt == 3 && std::env::var_os("FH1_OFF").is_none() {
                    s.db.stored_alt = match s.rng.r(0, 2) { 0 => 3, 1 => 4, _ => 5 };
                }
            }
            s.db.stored_nm = s.rng.p(0.5);
        }
        7 => {
            if !s.c.pooled {
                let d = s.rng.r(0, 500 * MS);
                s.db.refused_until = s.db.refused_until.max(now + d);
                s.db.last_refusal_end = s.db.refused_until;
            }
        }
        _ => {
            // a kept type and its labels renamed by hand, as R-1294 says, the reset with it
            let ks: Vec<usize> = (0..s.db.types.len()).filter(|i| s.db.types[*i].0 == TS::Kept).collect();
            if !ks.is_empty() {
                let i = ks[s.rng.n(ks.len() as u64) as usize];
                let left = s.db.types[i].2;
                s.db.types[i] = (TS::Retired, now, left);
                s.db.last_change = now;
                if !s.c.noreset {
                    s.db.resets += 1;
                } else {
                    s.noreset_at.insert(i as u32, now);
                }
                s.inc("hand relabels");
            }
        }
    }
}
// the thirty-first review's FI1, its trace scripted: max 1, a budget of two, a role limit of one, W = 1 s. A call at
// 0.1 s opens the one connection. At 0.5 s, and after a move of <n> at each 0.1 s step from 0.6 s to 1.1 s, the
// stored text holds _morm_retired_x and a call fails on it: the read starts an epoch, row A2's open beside gets 53300
// and the open in its slot succeeds, the stored text changes to a good label before the run there, which confirms,
// and its *replace* is taken, by the open window or the moved <n>; a call 60 ms later replaces the connection at
// checkout. Each move makes three stale-driven opens: 21 in [0.5 s, 1.5 s) with six moves, past the thirtieth round's
// 4 × max + 4 + 2 × max per move (20) and within 2 × max + 2 per move (32)
pub async fn fi1_driver() {
    let sp = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    sleep(at(&mut t, 100 * MS)).await;
    let s = w();
    let now = s.now;
    s.spawn(Box::pin(call_out(0, sp)), now);
    for k in 0..7u64 {
        let tk = 500 * MS + k * 100 * MS;
        sleep(at(&mut t, tk - 5 * MS)).await;
        let s = w();
        if k > 0 {
            let n = s.db.n + 1;
            bump(s, n);
            s.inc("FI1 script: moves");
        }
        s.db.stored_bad = true;
        s.fi1_arm = true;
        sleep(at(&mut t, tk)).await;
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
        sleep(at(&mut t, tk + 60 * MS)).await;
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    }
}
// the thirty-second review's FJ2, its trace scripted, at W = 1 s: a pool that reaches two servers, B (0) and C (1),
// max 1. A call at 0.05 s opens the one connection, on C, compiling the function. At 0.1 s a migration commits, <n>
// 1 to 2; C replays it at 0.101 s and B at 0.6 s. At 0.433 s a call fails on the connection to C; its read finds 2, so
// the pool learns it, an epoch starts under 2, row A2 replaces the connection on C, whose run answers, confirming, and
// *replace* is taken. At 0.517 s a call replaces that connection at checkout, on B, which hasn't replayed: it compiles
// the function against the old type and answers, and its read at open finds 1. From 0.617 s, after B's replay, calls
// on it fail: the procedure before FJ2(b) finds it not old until the epoch ends at 1.433 s, so the calls at 1.15 s to
// 1.4 s return the stale error as it is past the commit plus W, 1.1 s, failing I8; FJ2(b) finds it old, opened under
// 1, below the epoch's 2, and replaces it at 0.617 s, and option (c) by its own read there, which finds 2. The call
// at 1.25 s runs inside a savepoint, and until option (c) the one at 0.9 s did too
pub async fn fj2_driver() {
    let sp = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    w().land_q.push_back(1);
    sleep(at(&mut t, 50 * MS)).await;
    {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    }
    sleep(at(&mut t, 100 * MS)).await;
    {
        let s = w();
        s.db.force_d = Some(vec![500 * MS, MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        s.inc("FJ2 script: the migration");
    }
    for (k, srv) in [(433u64, 1usize), (517, 0)] {
        sleep(at(&mut t, k * MS)).await;
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    }
    for k in [617u64, 800, 900, 1150, 1200, 1250, 1300, 1400] {
        sleep(at(&mut t, k * MS)).await;
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(0);
        let now = s.now;
        // option (c): the savepoint call at 1.25 s alone; at 0.9 s, before the commit plus W, a call outside a
        // transaction, as a savepoint call there would end its transaction with option (c)'s read, closing the connection
        // with the read at open's switch too, and the trace would no longer show that switch
        if k == 1250 {
            s.spawn(Box::pin(call_tx(0, vec![(sp, true)], 0, false)), now);
        } else {
            s.spawn(Box::pin(call_out(0, sp)), now);
        }
    }
}
// the owner's option (c), two scripts at W = 1 s, max 1, a pool that reaches two servers, A (0) and B (1).
// 1, "(c) savepoints first": the review's trace up to B's replay at 0.6 s, the connection on B opened at 0.517 s under
// 1; at 0.617 s a transaction runs the function twice inside savepoints: no read there, so each error returns as it is,
// and the transaction's end reads <n> on the connection, finds 2, and closes it; the transactions at 0.7 s and 1.15 s
// open a new connection on B, under 2, and answer. Switch 49, no read at the end, keeps it, so the transaction at
// 0.7 s gets the error as it is again, failing I8's clause on errors with no read.
// 2, "(c) lowering and back": a migration at 0.01 s (<n> 1 to 2); at 0.05 s a lowering by hand (to 1) and at 0.06 s a
// migration (back to 2), each replayed on A at once and on B at 0.85 s and 0.86 s. At 0.1 s stored text holding
// _morm_retired_x fails a call on a connection on B; its read finds 2, so the pool learns it and an epoch starts under
// 2, row A2 replaces the connection, on B, under 2. At 0.15 s the function compiles there against B's type, before the
// migration's replay. From 0.9 s it fails; its read finds 2, the <n> it opened under, so it isn't old by its <n>, and
// opened after the epoch's start, it isn't old by its open time: its error returns as it is until the epoch ends,
// near 1.1 s, past the migration's commit plus W, 1.06 s, within W of B's replay, as a change made by hand; at 1.2 s a
// new epoch finds it old
pub async fn fj2c_driver() {
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    let f = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let st = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let land = |srv: usize| {
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        s.land_q.push_back(srv);
    };
    let out = |sp: Spec| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    };
    let tx = |v: Vec<(Spec, bool)>| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_tx(0, v, 0, false)), now);
    };
    if w().c.fj2c == 1 {
        land(1);
        sleep(at(&mut t, 50 * MS)).await;
        out(f);
        sleep(at(&mut t, 100 * MS)).await;
        {
            let s = w();
            s.db.force_d = Some(vec![500 * MS, MS]);
            swap(s, TS::Retired);
            s.db.resets += 1;
            let n = s.db.n + 1;
            bump(s, n);
            s.db.force_d = None;
            s.inc("(c) script: the migration");
        }
        for (k, srv) in [(433u64, 1usize), (517, 0)] {
            sleep(at(&mut t, k * MS)).await;
            land(srv);
            out(f);
        }
        for k in [617u64, 700, 900, 1150, 1250] {
            sleep(at(&mut t, k * MS)).await;
            land(0);
            match k {
                617 => tx(vec![(f, true), (f, true)]),
                700 | 1150 => tx(vec![(f, true)]),
                _ => out(f),
            }
        }
        return;
    }
    if w().c.fj2c == 3 {
        return fj2h_wrap().await;
    }
    if w().c.fj2c == 4 {
        return fj2h_long().await;
    }
    if w().c.fj2c == 5 || w().c.fj2c == 6 {
        return fk1_removal(w().c.fj2c == 6).await;
    }
    if (7..=9).contains(&w().c.fj2c) {
        return fo_alias(w().c.fj2c).await;
    }
    // 2: a lowering and a migration that bring B's <n> back to the value a connection opened under
    let quick = |s: &mut Sim, d: Vec<u64>| s.db.force_d = Some(d);
    sleep(at(&mut t, 10 * MS)).await;
    {
        let s = w();
        quick(s, vec![MS, MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
    }
    sleep(at(&mut t, 50 * MS)).await;
    {
        let s = w();
        quick(s, vec![MS, 800 * MS]);
        let n = s.db.n - 1;
        bump(s, n);
        s.db.force_d = None;
        s.inc("(c) script: the lowering");
    }
    sleep(at(&mut t, 60 * MS)).await;
    {
        let s = w();
        quick(s, vec![MS, 800 * MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        s.inc("(c) script: the migration back");
    }
    sleep(at(&mut t, 100 * MS)).await;
    w().db.stored_bad = true;
    land(1);
    out(st);
    sleep(at(&mut t, 150 * MS)).await;
    w().db.stored_bad = false;
    land(1);
    out(f);
    for k in [900u64, 1000, 1080, 1200, 1300] {
        sleep(at(&mut t, k * MS)).await;
        land(1);
        out(f);
    }
}
// the owner's option (b) on xid wraparound, two scripts at W = 1 s, max 1, a pool that reaches two servers, A (0)
// and B (1).
// 3, "(h) wraparound", with a 32-bit xmin modelled modulo 16: "(c) lowering and back" with the counter moved round
// between the migration at 0.01 s (xid X) and the lowering (X + 15) and the migration back (X + 16, the same xmin), as
// probe 6's part D does with pg_resetwal. The connection on B opens at 0.1 s under 2 and xmin X, its H0 and next xid
// X + 15, so C is X + 16; from 0.9 s, after B's replay, its read finds 2 and xmin X again, and a next xid above C, so
// it's old and replaced. Switch 51, xmin without the horizon, finds it unchanged: its error returns as it is past the
// migration's commit plus W, 1.06 s, failing I8, and so does switch 50, <n> alone.
// 4, "(h) long transaction": a transaction takes its xid at 0.01 s (L) and ends at 0.6 s, replayed at once; a
// migration at 0.02 s (X > L). Stored text holding _morm_retired_x fails a call on B at 0.1 s, 0.2 s, ..., 1.0 s. At
// 0.1 s the read finds 2, the connection opened under 1, so it's replaced; the new one opens while L runs, its H0 L
// and C X, below its next xid: spare (ii), replaced at its first failure, at 0.2 s, and so is each replacement opened
// while L runs, the one opened at 0.5 s at 0.6 s or 0.7 s; one opened after L ended isn't: from then on the failures
// cost nothing, as on one server. Switch 50 replaces nothing after 0.1 s.
async fn fj2h_wrap() {
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    let f = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let st = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let land = |srv: usize| {
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        s.land_q.push_back(srv);
    };
    let out = |sp: Spec| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    };
    sleep(at(&mut t, 10 * MS)).await;
    {
        let s = w();
        s.db.force_d = Some(vec![MS, MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        // the counter goes round: the lowering will take X + q - 1 and the migration back X + q
        let q = s.c.xq;
        let x = s.xs.cv[0].last().unwrap().2;
        let burn = x + q - 1 - s.xs.next;
        s.xs.force = Some(vec![MS, MS]);
        s.xtake(burn, false, false);
        s.xs.force = None;
        s.inc("(h) script: the migration, then the counter round");
    }
    sleep(at(&mut t, 50 * MS)).await;
    {
        let s = w();
        s.db.force_d = Some(vec![MS, 800 * MS]);
        let n = s.db.n - 1;
        bump(s, n);
        s.db.force_d = None;
    }
    sleep(at(&mut t, 60 * MS)).await;
    {
        let s = w();
        s.db.force_d = Some(vec![MS, 800 * MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        let q = s.c.xq;
        let (a, b) = (s.xs.cv[0][1].2, s.xs.cv[0].last().unwrap().2);
        if a % q == b % q && b == a + q {
            s.inc("(h) script: the migration back has the first migration's xmin");
        }
    }
    sleep(at(&mut t, 100 * MS)).await;
    w().db.stored_bad = true;
    land(1);
    out(st);
    sleep(at(&mut t, 150 * MS)).await;
    w().db.stored_bad = false;
    land(1);
    out(f);
    for k in [900u64, 1000, 1080, 1200, 1300] {
        sleep(at(&mut t, k * MS)).await;
        land(1);
        out(f);
    }
}
// the thirty-third review's FK1, the owner's option (a), two scripts at W = 1 s, max 1, a pool that reaches two
// servers, A (0) and B (1), in a database that starts with no `_morm` comment.
// 5, "(k) removal", the review's probe 1: at 0.01 s a migration (<n> 0 to 1), replayed on A at once and on B at 0.85 s;
// at 0.05 s the comment removed by hand (no row, <n> 0), on B at 0.86 s. At 0.1 s stored text holding _morm_retired_x
// fails a call on a connection on B: its read finds no row, as at its open, but it opened before the epoch the
// failure starts, so it's replaced; the new connection opens on B at about 0.1 s with no row, C its open's H0, and
// at 0.15 s compiles the function against B's type. From 0.9 s, after B's replay of both, it fails; its read finds no
// row again, but a next xid above C, so it's old and replaced. Switch 52, C as for an xmin of 0, finds it unchanged:
// its error returns as it is past the migration's commit plus W, 1.01 s, failing I8 and its clause on a written
// comment judged unchanged.
// 6, "(k) removal, writers before the open", the review's probe 5: the same, but the migration and the removal take
// their xids at 0.05 s and 0.06 s and commit at 0.12 s and 0.13 s, after the new connection's open at about 0.1 s, and
// an xid is burnt at 0.07 s, its end replayed on both servers at once (xs.force 1 ms each), so the open's next xid is above both writers'. Its later read's next xid is the open's:
// C from the open's next xid (FK1_OPT=n0) misses it, while C from the open's H0 catches it.
async fn fk1_removal(early: bool) {
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    let f = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let st = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let land = |srv: usize| {
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        s.land_q.push_back(srv);
    };
    let out = |sp: Spec| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    };
    let mut writers = (0usize, 0usize);
    if !early {
        sleep(at(&mut t, 10 * MS)).await;
        {
            let s = w();
            s.db.force_d = Some(vec![MS, 840 * MS]);
            swap(s, TS::Retired);
            s.db.resets += 1;
            let n = s.db.n + 1;
            bump(s, n);
            s.db.force_d = None;
            s.inc("(k) script: the migration");
        }
        sleep(at(&mut t, 50 * MS)).await;
        {
            let s = w();
            s.db.force_d = Some(vec![MS, 810 * MS]);
            remove_comment(s);
            s.db.force_d = None;
            s.inc("(k) script: the removal");
        }
    } else {
        sleep(at(&mut t, 50 * MS)).await;
        {
            let s = w();
            s.xs.force = Some(vec![MS, MS]);
            writers.0 = s.xtake(1, true, true);
            s.xs.force = None;
        }
        sleep(at(&mut t, 60 * MS)).await;
        {
            let s = w();
            s.xs.force = Some(vec![MS, MS]);
            writers.1 = s.xtake(1, true, true);
            s.xs.force = None;
        }
        sleep(at(&mut t, 70 * MS)).await;
        {
            let s = w();
            s.xs.force = Some(vec![MS, MS]);
            s.xtake(1, false, false);
            s.xs.force = None;
        }
    }
    sleep(at(&mut t, 100 * MS)).await;
    w().db.stored_bad = true;
    land(1);
    out(st);
    if early {
        sleep(at(&mut t, 120 * MS)).await;
        {
            let s = w();
            s.db.force_d = Some(vec![MS, 730 * MS]);
            s.xs.parent = Some((writers.0, false));
            swap(s, TS::Retired);
            s.db.resets += 1;
            let n = s.db.n + 1;
            bump(s, n);
            s.db.force_d = None;
            s.inc("(k) script: the migration, its xid taken before the open");
        }
        sleep(at(&mut t, 130 * MS)).await;
        {
            let s = w();
            s.db.force_d = Some(vec![MS, 730 * MS]);
            s.xs.parent = Some((writers.1, false));
            remove_comment(s);
            s.db.force_d = None;
            s.inc("(k) script: the removal, its xid taken before the open");
        }
    }
    sleep(at(&mut t, 150 * MS)).await;
    w().db.stored_bad = false;
    land(1);
    out(f);
    for k in [900u64, 1000, 1080, 1200, 1300] {
        sleep(at(&mut t, k * MS)).await;
        land(1);
        out(f);
    }
}
async fn fj2h_long() {
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    let f = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let st = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let land = |srv: usize| {
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        s.land_q.push_back(srv);
    };
    let out = |sp: Spec| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    };
    land(1);
    out(f);
    sleep(at(&mut t, 10 * MS)).await;
    let li = {
        let s = w();
        s.xs.force = Some(vec![MS, MS]);
        let i = s.xtake(1, true, true);
        s.xs.force = None;
        i
    };
    sleep(at(&mut t, 20 * MS)).await;
    {
        let s = w();
        s.db.force_d = Some(vec![MS, MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        s.db.stored_bad = true;
    }
    for k in 1..=10u64 {
        sleep(at(&mut t, k * 100 * MS)).await;
        if k == 6 {
            let s = w();
            s.xs.force = Some(vec![MS, MS]);
            s.xend(li, 0);
            s.xs.force = None;
            s.inc("(h) script: the long transaction ends");
        }
        land(1);
        out(st);
    }
}
// the thirty-seventh review's FO1 and FO2, its probes R1 and R2, two scripts at W = 1 s, max 1, a pool that reaches
// two servers, A (0) and B (1), with a 32-bit xmin modelled modulo 16, every xid, end and write replayed on both at
// once (1 ms).
// 7, "(o) the alias held" (R1): at 0.01 s a migration writes the comment at xid X, xids are burnt up to X + 15, and a
// transaction L takes X + 16, the alias, the last xid since with the write's 32 bits, and runs until 0.55 s. Stored
// text holding _morm_retired_x fails a call on B every 0.1 s from 0.1 s to 1.0 s. At 0.1 s the connection opened
// before the migration is replaced; its replacement opens while L runs, with H0 and next xid X + 16, so C is X + 16:
// its reads at 0.2 s and 0.3 s find it unchanged (FO2); at 0.35 s an xid is burnt and ends, so from 0.4 s its read
// counts it changed, the crossing held only by L, which holds the alias itself (FO1), and so is each replacement
// opened while L runs; one opened after L ended isn't.
// 8, "(o) the crossing, first read unchanged" (R2): the same, but xids are burnt up to X + 14 and two transactions
// take X + 15 (L1) and the alias X + 16 (L2), L2 ending at 0.45 s and L1 at 0.55 s; the replacement opened at 0.1 s
// has H0 and next xid X + 15 and C X + 16, unchanged at 0.2 s and 0.3 s, changed from 0.4 s, with L1 before the alias.
// With FO_OFF=1 the model classes the first replacement's spare as spare (i), C at or above its open's next xid.
// 9, "(p) the alias held, quiet" (the thirty-eighth review's FP1, its probe P1): as 7, but no xid is burnt at 0.35 s,
// so nothing at or after the alias ends before L does: the connection opened at 0.1 s reads unchanged at 0.2 s to
// 0.5 s, and counts as changed at 0.6 s, after L ended, the crossing's whole cost coming after the transaction ends.
async fn fo_alias(mode: u8) {
    let two = mode == 8;
    let quiet = mode == 9;
    let mut t = 0u64;
    let at = |t: &mut u64, to: u64| { let d = to - *t; *t = to; d };
    let f = Spec { stmt: F, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let st = Spec { stmt: ST, val: 0, label: Label::Shared, path: 0, shape: 0 };
    let land = |srv: usize| {
        let s = w();
        s.land_q.clear();
        s.land_q.push_back(srv);
        s.land_q.push_back(srv);
    };
    let out = |sp: Spec| {
        let s = w();
        let now = s.now;
        s.spawn(Box::pin(call_out(0, sp)), now);
    };
    land(1);
    out(f);
    sleep(at(&mut t, 10 * MS)).await;
    let (l1, l2) = {
        let s = w();
        s.db.force_d = Some(vec![MS, MS]);
        swap(s, TS::Retired);
        s.db.resets += 1;
        let n = s.db.n + 1;
        bump(s, n);
        s.db.force_d = None;
        let q = s.c.xq;
        let x = s.xs.cv[0].last().unwrap().2;
        let upto = if two { x + q - 1 } else { x + q };
        let burn = upto - s.xs.next;
        s.xs.force = Some(vec![MS, MS]);
        s.xtake(burn, false, false);
        let l1 = s.xtake(1, true, true);
        let l2 = if two { Some(s.xtake(1, true, true)) } else { None };
        s.xs.force = None;
        s.db.stored_bad = true;
        let la = s.xs.recs[l2.unwrap_or(l1)].x0;
        if la == x + q {
            s.inc("(o) script: the alias taken by a running transaction");
        }
        (l1, l2)
    };
    for k in [100u64, 200, 300, 350, 400, 450, 500, 550, 600, 700, 800, 900, 1000] {
        sleep(at(&mut t, k * MS)).await;
        if ![350, 450, 550].contains(&k) {
            land(1);
            out(st);
            continue;
        }
        let s = w();
        match k {
            350 if quiet => {}
            350 => {
                s.xs.force = Some(vec![MS, MS]);
                s.xtake(1, false, false);
                s.xs.force = None;
                s.inc("(o) script: an xid after the alias burnt and ended");
            }
            450 => {
                if let Some(i) = l2 {
                    s.xs.force = Some(vec![MS, MS]);
                    s.xend(i, 0);
                    s.xs.force = None;
                }
            }
            550 => {
                s.xs.force = Some(vec![MS, MS]);
                s.xend(l1, 0);
                s.xs.force = None;
                s.inc("(o) script: the transaction before the alias ends");
            }
            _ => {}
        }
    }
}
pub async fn driver() {
    if w().c.fj2c > 0 {
        return fj2c_driver().await;
    }
    if w().c.fi1 {
        return fi1_driver().await;
    }
    if w().c.fj2 {
        return fj2_driver().await;
    }
    let n = w().c.events;
    {
        let s = w();
        let c = &s.c;
        if c.xburn > 0 || c.xwrap > 0.0 || c.xltx > 0.0 || c.xsame > 0.0 || c.xback > 0.0 || c.xrm > 0.0 {
            let now = s.now;
            s.spawn(Box::pin(crate::xid::xid_driver()), now);
        }
    }
    for _ in 0..n {
        let g = {
            let s = w();
            let g = s.c.gap;
            s.rng.exp(g)
        };
        sleep(g).await;
        let s = w();
        let wp = s.c.world;
        if s.rng.p(wp) {
            world(s);
            continue;
        }
        let sp = draw(s);
        let b = s.c.burst;
        let k = if s.rng.p(b) { s.rng.r(s.c.burst_lo, s.c.burst_hi) } else { 1 };
        for _ in 0..k {
            call(s, sp);
        }
    }
    w().xdone = true;
}
// I1, I3, I4 from the records
pub fn end_checks(s: &mut Sim) {
    let ms = s.now / MS;
    s.inc_by("ms simulated", ms);
    // the twenty-fifth review's FC1: each search_path SchemaChanged with entries on and no .retry(n), classed by when
    // its call began: after another one's error and before the entry that came after that error was made, which R-1271
    // now leaves out beside the calls already running at the first, or otherwise
    let (mut after, mut other) = (0u64, 0u64);
    for p in 0..s.pools.len() {
        for (stmt, v) in s.pools[p].path_fx.iter() {
            let cr = s.pools[p].created.get(stmt).cloned().unwrap_or_default();
            for (i, &(_, st, _)) in v.iter().enumerate() {
                let hit = v.iter().enumerate().any(|(j, &(et, _, _))| {
                    j != i && et < st && cr.iter().find(|c| **c >= et).is_none_or(|c| st < *c)
                });
                if hit { after += 1 } else { other += 1 }
            }
        }
    }
    if after + other > 0 {
        s.inc_by("search_path, entries on: SchemaChanged begun after another's error, before its entry", after);
        s.inc_by("search_path, entries on: SchemaChanged otherwise", other);
    }
    // the twenty-sixth review's FD1: each such SchemaChanged classed against the earliest other one whose error came
    // before its own and whose entry wasn't made yet when its run began: its run already in flight at that error, its
    // transaction started before that error, or started after it, in the gap; with no such failure, the first. The
    // README's older gap clause, "the transactions that start while morm rolls back the first ... before it marks the
    // statement pending", counted only the last kind ("lit FD1"); R-1253's and R-1272's words now count runs, as I8 does
    let (mut first, mut fl, mut before, mut gap, mut lit) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut eg = String::new();
    for p in 0..s.pools.len() {
        for (stmt, v) in s.pools[p].path_fx.iter() {
            let cr = s.pools[p].created.get(stmt).cloned().unwrap_or_default();
            for (i, &(ei, st, tt)) in v.iter().enumerate() {
                let j = v
                    .iter()
                    .enumerate()
                    .filter(|&(j, &(et, _, _))| j != i && et < ei && cr.iter().find(|c| **c >= et).is_none_or(|c| st < *c))
                    .map(|(_, &(et, _, _))| et)
                    .min();
                match j {
                    None => first += 1,
                    Some(et) if st < et => {
                        fl += 1;
                        lit += 1;
                        if eg.is_empty() {
                            eg = format!("stmt={} run {} began before the earlier error {}, its transaction at {}", stmt, st, et, tt);
                        }
                    }
                    Some(et) if tt < et => {
                        before += 1;
                        lit += 1;
                        if eg.is_empty() {
                            eg = format!("stmt={} transaction began {} before the earlier error {}, its run at {}", stmt, tt, et, st);
                        }
                    }
                    Some(_) => gap += 1,
                }
            }
        }
    }
    if first + fl + before + gap > 0 {
        s.inc_by("search_path, entries on, FD1: SchemaChanged the first", first);
        s.inc_by("search_path, entries on, FD1: SchemaChanged in flight at an earlier one's error", fl);
        s.inc_by("search_path, entries on, FD1: SchemaChanged in a transaction started before it", before);
        s.inc_by("search_path, entries on, FD1: SchemaChanged in a transaction started in the gap", gap);
    }
    if lit > 0 {
        s.fail("lit FD1 R-1253 and R-1272 gap clause, transactions that start while morm rolls back", eg.clone());
    }
    let wd = s.c.w;
    let ch: Vec<u64> = s.db.nhist.iter().skip(1).map(|x| x.0).collect();
    let several = s.c.several;
    if std::env::var("DBG").is_ok() {
        let t = |x: &u64| *x > 14_000_000 && *x < 16_000_000;
        println!("n {:?}", s.db.nhist.iter().filter(|x| t(&x.0)).collect::<Vec<_>>());
        println!("epochs (id,t,snap,rises,open) {:?}", s.pools[0].epochs.iter().filter(|x| t(&x.1)).collect::<Vec<_>>());
        println!("acts (t,n,snap) {:?}", s.pools[0].acts.iter().filter(|x| t(&x.t)).map(|x| (x.t, x.n, x.snap)).collect::<Vec<_>>());
        println!("moves {:?}", s.pools[0].moved.iter().filter(|x| t(&x.0)).collect::<Vec<_>>());
    }
    for p in 0..s.pools.len() {
        // I1
        let mut lit_used = vec![false; ch.len()];
        let mut new_used = vec![false; ch.len()];
        let mut bad = vec![];
        for i in 1..s.pools[p].acts.len() {
            let (a, b) = (&s.pools[p].acts[i - 1], &s.pools[p].acts[i]);
            if b.t - a.t >= wd {
                continue;
            }
            if several {
                if b.rise_lit <= a.rise_lit {
                    bad.push(("lit I1 several (rose between them)", a.t, b.t));
                }
                if b.rise <= a.rise {
                    bad.push(("new I1 several", a.t, b.t));
                }
                continue;
            }
            let f = |sn: u64, used: &mut Vec<bool>| {
                for (j, c) in ch.iter().enumerate() {
                    if !used[j] && *c >= sn && *c <= b.t {
                        used[j] = true;
                        return true;
                    }
                }
                false
            };
            if !f(a.snap_lit, &mut lit_used) {
                bad.push(("lit I1", a.t, b.t));
            }
            if !f(a.snap, &mut new_used) {
                bad.push(("new I1", a.t, b.t));
            }
        }
        // I3
        let mut used = vec![false; ch.len()];
        for i in 1..s.pools[p].epochs.len() {
            let (a, b) = (s.pools[p].epochs[i - 1], s.pools[p].epochs[i]);
            if b.1 - a.1 >= wd {
                continue;
            }
            if several {
                if b.3 <= a.3 {
                    bad.push(("I3 several", a.1, b.1));
                }
                continue;
            }
            let mut ok = false;
            for (j, c) in ch.iter().enumerate() {
                if !used[j] && *c >= a.2 && *c <= b.1 {
                    used[j] = true;
                    ok = true;
                    break;
                }
            }
            if !ok {
                bad.push(("I3", a.1, b.1));
            }
        }
        for (k, a, b) in bad {
            s.fail(k, format!("{} {}", a, b));
        }
        // I12
        if p == 0 {
            let left = s.tasks.iter().filter(|t| t.is_some()).count();
            if left > 0 {
                s.fail("I12 a call that never ends", format!("{}", left));
            }
        }
        // I4
        let max = s.c.max as u32;
        let er: Vec<(u64, u32)> = s.pools[p].ep_repl.iter().map(|x| (*x.0, *x.1)).collect();
        for (id, n) in er {
            if n > max {
                s.fail("I4 per epoch replacements", format!("epoch {} {}", id, n));
            }
            let at = s.pools[p].epochs.iter().find(|e| e.0 == id).map_or(0, |e| e.4);
            if n as u64 > at {
                s.fail("I3 more than open at its start", format!("epoch {} {} of {}", id, n, at));
            }
        }
        // the thirty-second review's FJ2(b): replacements of connections old only by the <n> they opened under, opened
        // since the epoch's start under a lower <n>, counted apart from its max, as R-0981 and I4 now state them; the
        // most in one epoch, and the epochs whose replacements together pass max
        let bn: Vec<(u64, u32)> = s.pools[p].byn_repl.iter().map(|x| (*x.0, *x.1)).collect();
        for (id, n) in bn {
            let e0 = s.pools[p].ep_repl.get(&id).copied().unwrap_or(0);
            if e0 + n > max {
                s.inc("FJ2 epochs past max, counting replacements by <n>");
            }
            let e = s.cnt.entry("FJ2 most replacements by <n> in an epoch (max)").or_insert(0);
            *e = (*e).max(n as u64);
        }
        // the owner's option (c): a connection is old by its <n> alone only when its server's <n> changed since it
        // opened, and closed at a transaction's end only then or when that read fails, so each such replacement or close
        // is of a connection open on a server when that server's <n> changed, each once: in any span of W at most
        // max + 1, the connections open at its start, plus max + 1 per change of a server's <n> within the span (a
        // migration's or a lowering's replay on each server), besides the closes whose end read failed, counted apart
        let mut bt: Vec<u64> = s.pools[p].byn_t.iter().copied().chain(s.pools[p].endc_t.iter().copied()).collect();
        bt.sort();
        let mut sc: Vec<u64> = vec![];
        if !s.lagmode() {
            // one server: its <n>'s changes are the database's
            sc = s.db.nhist.windows(2).filter(|x| x[0].1 != x[1].1).map(|x| x[1].0).collect();
        } else {
            for k in 0..s.c.servers {
                let r = &s.db.replay[k];
                for i in 1..r.len() {
                    if r[i].1 != r[i - 1].1 {
                        sc.push(r[i].0);
                    }
                }
            }
        }
        // option (b) on xid wraparound: each committed write of a server's comment row, at its visibility there (a
        // migration's, a lowering's, the same text set again), the unit of the bound now
        let mut sw: Vec<u64> = vec![];
        for k in 0..s.xs.cv.len() {
            for e in s.xs.cv[k].iter().skip(1) {
                // a removal of the comment (FK1) is a committed write of its row too, a delete
                sw.push(e.0);
            }
        }
        let span = |bt: &Vec<u64>, sc: &Vec<u64>| {
            let (mut lo, mut most, mut over) = (0usize, 0u64, String::new());
            for hi in 0..bt.len() {
                while bt[hi] - bt[lo] >= wd {
                    lo += 1;
                }
                let n = (hi - lo + 1) as u64;
                let c = sc.iter().filter(|t| **t >= bt[lo] && **t <= bt[hi]).count() as u64;
                let mx1 = max as u64 + 1;
                if n > mx1 + mx1 * c && over.is_empty() {
                    over = format!("{} in {}..{}, {} changes or writes", n, bt[lo], bt[hi], c);
                }
                most = most.max(n);
            }
            (most, over)
        };
        let mode = s.fj2_mode();
        let (most, over) = span(&bt, &sc);
        // FJ2_OPT=c alone keeps option (c)'s check as it was, to compare with d4e23d9's outputs; switches 48 and
        // 50 and FJ2_OPT=a or b are judged by the bound as now written
        if mode == b'c' && s.c.fault != 50 {
            if !over.is_empty() {
                s.fail("I4 (c) by <n> alone, max + 1 per change of a server's <n>", over);
            }
        } else {
            // the procedure as now written: the bound per committed write; option (c)'s per change of <n> is an older
            // wording's check
            if !over.is_empty() {
                s.fail("lit (c) I4 by <n> alone, max + 1 per change of a server's <n>", over);
            }
            let (most_w, over_w) = span(&bt, &sw);
            if !over_w.is_empty() {
                s.fail("I4 (h) by <n> or xmin, max + 1 per committed write of a server's comment row", over_w);
            }
            let e = s.cnt.entry("(h) most replacements and closes by a write in a span (max)").or_insert(0);
            *e = (*e).max(most_w);
        }
        // the horizon's spares, counted apart: spare (i) once per connection per crossing of its C, so at most max + 1
        // per server and C; spare (ii) at each read on a connection opened while a transaction older than the last
        // xid with the comment row's 32 bits ran on its server, while it runs there or after
        if p == 0 {
            let mut by: std::collections::HashMap<(usize, u64), u64> = std::collections::HashMap::new();
            for (_, k, c) in s.xs.sp1.iter() {
                *by.entry((*k, *c)).or_insert(0) += 1;
            }
            let worst = by.values().copied().max().unwrap_or(0);
            if worst > max as u64 + 1 {
                s.fail("I4 (h) spare (i) past max + 1 per server and crossing of C", format!("{}", worst));
            }
            let n1 = s.xs.sp1.len() as u64;
            let nc = by.len() as u64;
            s.inc_by("(h) spare (i) replacements and closes, total", n1);
            s.inc_by("(h) spare (i) crossings of C, per server", nc);
            let e = s.cnt.entry("(h) spare (i) most per server and crossing (max)").or_insert(0);
            *e = (*e).max(worst);
            let a = s.xs.sp2.iter().filter(|x| x.1).count();
            let b = s.xs.sp2.len() - a;
            let (a, b) = (a as u64, b as u64);
            s.inc_by("(h) spare (ii) replacements and closes while an older transaction ran", a);
            s.inc_by("(h) spare (ii) replacements and closes after it ended", b);
            // the thirty-eighth review's FP1: after the transaction ends, each connection opened while it ran and still
            // open there counts once more, at most max + 1 per server and end, the connections open on that server
            // then; R-0981's, R-1271's and R-1288's wording before the fix ended the cost with the transaction
            let mut ends: std::collections::HashMap<(usize, usize, u64), u64> = std::collections::HashMap::new();
            let mut late = String::new();
            let mut nlate = 0u64;
            let sp2a = s.xs.sp2a.clone();
            for (t, pp, k, opened, e) in sp2a.iter() {
                match e {
                    Some(e) if *opened < *e => *ends.entry((*pp, *k, *e)).or_insert(0) += 1,
                    _ => {
                        nlate += 1;
                        if late.is_empty() {
                            late = format!("t={} server={} opened={} end={:?}", t, k, opened, e);
                        }
                    }
                }
            }
            if nlate > 0 {
                s.fail("(p) spare (ii) after it ended of a connection opened after that end", format!("{} ({} of them)", late, nlate));
            }
            let worst = ends.values().copied().max().unwrap_or(0);
            if worst > max as u64 + 1 {
                s.fail("I4 (p) spare (ii) after it ended past max + 1 per server and end", format!("{}", worst));
            }
            s.inc_by("(p) spare (ii) after it ended: ends with any, per server", ends.len() as u64);
            let e = s.cnt.entry("(p) spare (ii) after it ended, most per server and end (max)").or_insert(0);
            *e = (*e).max(worst);
            if b > 0 {
                s.fail("lit FP1 spare (ii) counted after its transaction ended", format!("{}", b));
            }
            if s.c.nocom || s.c.xrm > 0.0 {
                let c3 = s.xs.sp3.len() as u64;
                s.inc_by("(k) spare (iii) replacements and closes, no row at the open", c3);
            }
        }
        let e = s.cnt.entry("(c) most replacements and closes by <n> alone in a span (max)").or_insert(0);
        *e = (*e).max(most);
        let ef = s.pools[p].endc_fail;
        s.inc_by("(c) closes at a transaction's end whose read failed, total", ef);
        let eo: Vec<u32> = s.pools[p].ep_open.values().copied().collect();
        for n in eo {
            if n > max + 2 {
                s.fail("I4 per epoch opens", format!("{}", n));
            }
        }
        let cr: Vec<u32> = s.pools[p].cg_repl.values().copied().collect();
        for n in cr {
            if n > max {
                s.fail("I4 per action", format!("{}", n));
            }
        }
        let so = s.pools[p].sopens.clone();
        if s.c.pooled && !so.is_empty() {
            s.fail("I4 pooled", String::new());
        }
        let mut lo = 0;
        let mv_t: Vec<u64> = s.pools[p].moved.iter().map(|x| x.0).collect();
        for hi in 0..so.len() {
            while so[hi] - so[lo] >= wd {
                lo += 1;
            }
            // the thirtieth review's FH2: I4 counts, per span, the moves of the pool's last-read <n> from
            // stale_cooldown before the span's start to its end, whenever the change was committed; the span checked
            // starts at its first open, which counts the fewest moves of any span holding these opens
            let mc = ch.iter().filter(|c| **c >= so[lo] && **c <= so[hi]).count() as u64;
            let m = mv_t.iter().filter(|t| **t + wd >= so[lo] && **t <= so[hi]).count() as u64;
            let n = (hi - lo + 1) as u64;
            // the thirty-first review's FI1: each move lets one more epoch start, of up to max + 2 opens, and one more
            // *replace* through a closed window, of up to max, so 2 × max + 2 per move; the thirtieth round's 2 × max
            // per move is an older wording's check ("lit FI1")
            if n > 4 * max as u64 + 4 + (2 * max as u64 + 2) * m {
                s.fail("I4 span", format!("{} opens, {} moves", n, m));
            }
            if n > 4 * max as u64 + 4 + 2 * max as u64 * m {
                s.fail("lit FI1 I4 span opens, 2 × max per move", format!("{} opens, {} moves", n, m));
            }
            if m > 0 && n > 4 * max as u64 + 4 {
                let x = (n - 4 * max as u64 - 4) * 1000 / m;
                let e = s.cnt.entry("FI1 most opens past 4 × max + 4 per move in a span, thousandths (max)").or_insert(0);
                *e = (*e).max(x);
            }
            // the reading FH2 rules out, per migration committed within the span, as an older wording's check
            if n > 4 * max as u64 + 4 + 2 * max as u64 * mc {
                s.fail("lit FH2 I4 span opens, per change committed in the span", format!("{} opens, {} changes", n, mc));
            }
            let e = s.cnt.entry("most stale-driven opens in a span (max)").or_insert(0);
            *e = (*e).max(n);
        }
        // the twenty-eighth review's FF1: stale-driven replacements in any span of stale_cooldown, an epoch's and a
        // *replace* action's together. R-1268's "Shorter:" now says up to four times max in any span, plus a round of
        // each per migration, as R-1271's "Churn" and I4 do ("I4 span replacements, FF1"); its older wording, max per
        // period and twice that in any span, plus a round per migration, counted an epoch's alone ("lit FF1")
        let rt = s.pools[p].repl_t.clone();
        let mx = max as u64;
        let (mut lo, mut most, mut most_ep) = (0usize, 0u64, 0u64);
        let (mut lit, mut eg, mut over, mut ep_over) = (false, String::new(), String::new(), String::new());
        let (mut lit_c, mut lit_ce) = (String::new(), String::new());
        for hi in 0..rt.len() {
            while rt[hi].0 - rt[lo].0 >= wd {
                lo += 1;
            }
            // a change counts for the span when the pool can have learned it there: from W before the span's first
            // replacement, as a standby's replay or a read after the change can trail its commit
            let mc = ch.iter().filter(|c| **c + wd >= rt[lo].0 && **c <= rt[hi].0).count() as u64;
            // the twenty-ninth round: or when the pool did learn it there, by a read that moved its <n>, which can come
            // any time after the commit, since <n> is read only on a failure; it took the larger of the two counts.
            // The thirtieth review's FH2: the text now names the count, the moves of the pool's last-read <n> from
            // stale_cooldown before the span's start to its end, whenever the change was committed, and the checks
            // count those alone; the commit-time count is kept as an older reading's check ("lit FH2")
            let m = s.pools[p].moved.iter().filter(|x| x.0 + wd >= rt[lo].0 && x.0 <= rt[hi].0).count() as u64;
            let n = (hi - lo + 1) as u64;
            let ne =rt[lo..=hi].iter().filter(|x| x.1 == 0).count() as u64;
            if n > 4 * mx + 2 * mx * mc && lit_c.is_empty() {
                lit_c = format!("{} replacements in {}..{}, {} changes committed", n, rt[lo].0, rt[hi].0, mc);
            }
            if ne > 2 * mx + mx * mc && lit_ce.is_empty() {
                lit_ce = format!("{} of an epoch's in {}..{}, {} changes committed", ne, rt[lo].0, rt[hi].0, mc);
            }
            if n > 2 * mx + mx * m && !lit {
                lit = true;
                eg = format!("{} replacements in {}..{}, {} an epoch's, {} changes", n, rt[lo].0, rt[hi].0, ne, m);
            }
            // R-0981's bound on an epoch's replacements alone: 2 × max in any span, plus max per migration
            if ne > 2 * mx + mx * m && ep_over.is_empty() {
                ep_over = format!("{} of an epoch's in {}..{}, {} changes", ne, rt[lo].0, rt[hi].0, m);
                if std::env::var("DBGR").is_ok() {
                    let (a, b) = (rt[lo].0, rt[hi].0);
                    println!("span {}..{}", a, b);
                    println!("repl (t, epoch, site) {:?}", s.pools[p].repl_dbg.iter().filter(|x| x.0 + 2 * wd >= a && x.0 <= b + wd).collect::<Vec<_>>());
                    println!("epochs (id,t,snap,rises,open) {:?}", s.pools[p].epochs.iter().filter(|x| x.1 + 3 * wd >= a && x.1 <= b + wd).collect::<Vec<_>>());
                    println!("changes (t,n) {:?}", s.db.nhist.iter().filter(|x| x.0 + 10 * wd >= a && x.0 <= b + wd).collect::<Vec<_>>());
                    println!("moves (t,n,snap) {:?}", s.pools[p].moved.iter().filter(|x| x.0 + 10 * wd >= a && x.0 <= b + wd).collect::<Vec<_>>());
                }
            }
            if n > 4 * mx + 2 * mx * m && over.is_empty() {
                over = format!("{} replacements in {}..{}, {} changes", n, rt[lo].0, rt[hi].0, m);
            }
            most = most.max(n);
            most_ep = most_ep.max(ne);
        }
        if lit {
            s.fail("lit FF1 R-1268 shorter stale_cooldown, 2 × max replacements per span", eg);
        }
        if !over.is_empty() {
            s.fail("I4 span replacements, FF1", over);
        }
        if !ep_over.is_empty() {
            s.fail("I3 span, an epoch's replacements, R-0981", ep_over);
        }
        if !lit_c.is_empty() {
            s.fail("lit FH2 I4 span replacements, per change committed from W before", lit_c);
        }
        if !lit_ce.is_empty() {
            s.fail("lit FH2 R-0981 span, an epoch's, per change committed from W before", lit_ce);
        }
        if !rt.is_empty() {
            let (ne, na) = (rt.iter().filter(|x| x.1 == 0).count() as u64, rt.iter().filter(|x| x.1 == 1).count() as u64);
            s.inc_by("FF1 replacements: an epoch's", ne);
            s.inc_by("FF1 replacements: a replace action's", na);
            for (k, v) in [("FF1 most replacements in a span (max)", most), ("FF1 most of an epoch's in a span (max)", most_ep)] {
                let e = s.cnt.entry(k).or_insert(0);
                *e = (*e).max(v);
            }
        }
    }
}
