// rustc -O --edition 2024 main.rs -o model; ./model <setting|all> <fault> <seed0> <count> [straight|pooled|both]
mod calls;
mod core;
mod machine;
mod world;
mod xid;
use crate::core::*;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}};

fn settings(pooled: bool) -> Vec<Cfg> {
    let b = || Cfg::base(pooled);
    let mut v = vec![
        b(),
        Cfg { name: "entries off", pend_max: 0, ..b() },
        Cfg { name: "caps of 1", pend_max: 1, cool_max: 1, ..b() },
        Cfg { name: "W five times E", e: 200 * MS, ..b() },
        Cfg { name: "budget 8", budget: 8, ..b() },
        Cfg { name: "caches off", caches: false, ..b() },
        Cfg { name: "no client input", client: false, ..b() },
        Cfg { name: "several, one server", several: true, ..b() },
        Cfg { name: "two servers", servers: 2, several: true, ..b() },
        Cfg { name: "three servers", servers: 3, several: true, ..b() },
        Cfg { name: "heavy", world: 0.2, ..b() },
        Cfg { name: "landing always", land: 1.0, ..b() },
        Cfg { name: "two servers, landing always, heavy", servers: 2, several: true, land: 1.0, world: 0.2, ..b() },
        Cfg { name: "savepoints", sp: 0.9, tx: 0.6, two: 0.9, held: if pooled { 0. } else { 0.1 }, ..b() },
        Cfg { name: "RR and SERIALIZABLE only", rr: 1.0, ..b() },
        Cfg { name: "quiet", world: 0.01, mix: [2., 0., 1., 4., 1., 0., 1., 0., 0.], ..b() },
        Cfg { name: "hand relabels", mix: [2., 1., 1., 4., 1., 1., 2., 1., 4.], ..b() },
        Cfg { name: "long transactions", gap2: 300 * MS, two: 0.9, gap: 80_000.0, ..b() },
        Cfg { name: "slow", gap: 800_000.0, world: 0.2, mix: [1., 0., 0., 0., 4., 0., 0., 0., 0.], mig_refresh: 0.0, ..b() },
        Cfg { name: "transactions without retry", tx: 0.8, retry0: true, held: 0.0, ..b() },
        // the twenty-third review's FA2: the second row's cost with pending entries off, and with a shorter E
        Cfg { name: "transactions without retry, entries off", tx: 0.8, retry0: true, held: 0.0, pend_max: 0, ..b() },
        Cfg { name: "transactions without retry, E a fifth of W", tx: 0.8, retry0: true, held: 0.0, e: 200 * MS, ..b() },
        // the twenty-fourth review's FB1: one statement under a per-transaction search_path, two paths at random, a
        // transaction with no .retry(n) about every 20 ms, no world events; its SchemaChanged with entries on and off
        Cfg { name: "search_path only, no retry", only: Some(PATH), tx: 1.0, retry0: true, held: 0.0, two: 0.0, burst: 0.0, world: 0.0, ..b() },
        Cfg { name: "search_path only, no retry, entries off", only: Some(PATH), tx: 1.0, retry0: true, held: 0.0, two: 0.0, burst: 0.0, world: 0.0, pend_max: 0, ..b() },
        Cfg { name: "search_path only, no retry, E off by 0s", only: Some(PATH), tx: 1.0, retry0: true, held: 0.0, two: 0.0, burst: 0.0, world: 0.0, e: 0, ..b() },
        // the twenty-sixth review's FD1: the same with up to 100 ms between a transaction's checkout and its statement's
        // run, as when it runs other statements first, so transactions begun before a failure reach the statement after it
        Cfg { name: "search_path only, no retry, up to 100 ms to the run", only: Some(PATH), tx: 1.0, retry0: true, held: 0.0, two: 0.0, burst: 0.0, world: 0.0, co_gap: 100 * MS, ..b() },
        // the twenty-eighth review's FF1: stale-driven replacements with no schema change, from a client's stored text
        // holding _morm_retired_ only (the epoch's alone, R-0981's bound) and from a record-shape function fed rows of
        // tables of different shapes only (a client's 42804, which requests *replace* too, R-1271's "Churn")
        Cfg { name: "stored text only, no schema change", only: Some(ST), world: 0.05, mix: [0., 0., 0., 0., 0., 0., 1., 0., 0.], ..b() },
        Cfg { name: "record shapes only, no schema change", only: Some(H), world: 0.0, ..b() },
    ];
    v.push(Cfg { name: "max 1", max: 1, budget: 2, ..b() });
    v.push(Cfg { name: "max 1, budget 1", max: 1, budget: 1, ..b() });
    v.push(Cfg { name: "max 1, quick", max: 1, budget: 2, gap: 60_000.0, ..b() });
    v.push(Cfg { name: "max 2, budget 2, heavy", max: 2, budget: 2, world: 0.15, ..b() });
    v.push(Cfg { name: "hand relabels without the reset", mix: [2., 1., 1., 4., 1., 1., 2., 1., 4.], noreset: true, ..b() });
    v.push(Cfg { name: "hand relabels without the reset, casts", only: Some(CAST), world: 0.03, mix: [0., 0., 0., 4., 0., 0., 0., 0., 4.], noreset: true, ..b() });
    v.push(Cfg { name: "old labels copied", retired_real: true, ..b() });
    v.push(Cfg { name: "record and column statements", both_stmt: true, trig: false, stc: false, ..b() });
    // the conversion case the answer decides: every call the statement whose stale conversion's message names the
    // type of its parameter's cast, by an exchange of names or a kept composite or domain
    v.push(Cfg { name: "every call a cast beside a second type", only: Some(TWO), tx: 0.8, world: 0.1, mix: [1., 0., 0., 4., 0., 0., 0., 0., 0.], ..b() });
    if pooled {
        v.push(Cfg { name: "two processes", procs: 2, ..b() });
        v.push(Cfg { name: "three processes, heavy", procs: 3, world: 0.15, ..b() });
    } else {
        v.push(Cfg { name: "held", held: 0.3, held_app: 0.8, ..b() });
        v.push(Cfg { name: "held, quiet", held: 0.3, held_app: 0.8, world: 0.01, mix: [2., 0., 1., 4., 1., 0., 1., 0., 0.], ..b() });
        v.push(Cfg { name: "long holds", long: 1.0, gap: 120_000.0, ..b() });
        v.push(Cfg { name: "long holds, held", long: 1.0, held: 0.3, gap: 250_000.0, ..b() });
        v.push(Cfg { name: "long holds, quiet", long: 1.0, held: 0.2, gap: 200_000.0, world: 0.01, mix: [4., 0., 2., 2., 2., 0., 0., 0., 0.], ..b() });
        v.push(Cfg { name: "long holds, hand relabels", long: 1.0, held: 0.2, gap: 200_000.0, mix: [2., 1., 1., 4., 1., 1., 2., 1., 4.], ..b() });
        v.push(Cfg { name: "role limit", role_limit: 4, ..b() });
        v.push(Cfg { name: "role limit, heavy", role_limit: 4, world: 0.2, ..b() });
        v.push(Cfg { name: "refusals", world: 0.15, mix: [4., 1., 2., 1., 2., 0., 2., 6., 0.], ..b() });
        v.push(Cfg { name: "held, no rerun", held_rerun: 0.0, ..b() });
        // the thirty-first review's FI1: moves of <n> close together, by migrations and lowerings, with stored text
        // toggled between _morm_retired_x and other values, under a role limit at the pool's size, so each move's epoch
        // makes its failed open beside and one in its slot, and its confirming run takes a *replace* through the
        // closed window; the review's trace is max 1, a budget of two and a role limit of one
        v.push(Cfg { name: "max 1, role limit 1, moves and stored text", max: 1, budget: 2, role_limit: 1, only: Some(ST), world: 0.3, mix: [1., 1., 0., 0., 0., 0., 2., 0., 0.], ..b() });
        v.push(Cfg { name: "role limit, moves and stored text", role_limit: 4, only: Some(ST), world: 0.3, mix: [1., 1., 0., 0., 0., 0., 2., 0., 0.], ..b() });
        // the review's trace itself, scripted (world::fi1_driver), with reads of <n> of up to 2 ms, none failing, so
        // each step's calls end before the next step
        v.push(Cfg { name: "FI1 the review's trace", max: 1, budget: 2, role_limit: 1, only: Some(ST), fi1: true, read_hi: 2 * MS, readfail: 0.0, ..b() });
        // the thirty-second review's FJ2: its trace, scripted (world::fj2_driver), and standbys replaying every change
        // at their own delays with the stale function and stored text, migrations and lowerings
        v.push(Cfg { name: "FJ2 the review's trace", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2: true, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "two servers, the function, migrations", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() });
        v.push(Cfg { name: "three servers, savepoints, migrations", servers: 3, several: true, only: Some(F), sp: 0.9, tx: 0.6, two: 0.9, world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() });
        v.push(Cfg { name: "two servers, stored text, lowerings", servers: 2, several: true, only: Some(ST), world: 0.3, mix: [1., 2., 0., 0., 0., 0., 2., 0., 0.], ..b() });
        // the owner's option (c) on the read at open's leftovers: its two scripts (world::fj2c_driver), the review's
        // trace with the failures after the replay inside savepoints first, and a lowering and a migration that bring a
        // standby's <n> back to the value a connection opened under; and two random settings with several servers,
        // most calls inside savepoints, and held connections inside the app's transaction, where there's no read
        v.push(Cfg { name: "(c) savepoints first", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2c: 1, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(c) lowering and back", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2c: 2, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(c) two servers, savepoints, stored text and migrations", servers: 2, several: true, sp: 0.9, tx: 0.6, two: 0.9, world: 0.2, mix: [2., 1., 0., 0., 0., 0., 2., 0., 0.], ..b() });
        v.push(Cfg { name: "(c) two servers, held, migrations", servers: 2, several: true, only: Some(F), held: 0.4, held_app: 1.0, held_two: 1.0, held_gap: 300 * MS, world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() });
        // the owner's option (b) on xid wraparound: its two scripts (world::fj2h_wrap, world::fj2h_long), and random
        // settings with the xid world (xid.rs): a small xmin modulus so the counter goes round, burnt xids,
        // wraparound events, long transactions, the same text set again, lowerings each followed by a migration
        // back, and cutovers that take their xid before they commit
        v.push(Cfg { name: "(h) wraparound", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2c: 3, xq: 16, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(h) long transaction", max: 1, budget: 2, servers: 2, several: true, only: Some(ST), fj2c: 4, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(h) two servers, the function, wraparound, lowerings and back", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], xq: 32, xburn: 2, xwrap: 0.005, xback: 0.05, xsame: 0.02, xslow: 0.3, ..b() });
        v.push(Cfg { name: "(h) two servers, stored text, long transactions", servers: 2, several: true, only: Some(ST), world: 0.3, mix: [1., 2., 0., 0., 0., 0., 2., 0., 0.], xltx: 0.02, xlag: 300 * MS, xslow: 0.3, xsame: 0.02, ..b() });
        v.push(Cfg { name: "(h) several, one server, wraparound and long transactions", several: true, xq: 64, xburn: 4, xwrap: 0.01, xltx: 0.01, xback: 0.03, xsame: 0.02, xslow: 0.3, ..b() });
        v.push(Cfg { name: "(h) three servers, savepoints, everything", servers: 3, several: true, sp: 0.9, tx: 0.6, two: 0.9, world: 0.2, mix: [2., 1., 0., 0., 0., 0., 2., 0., 0.], xq: 64, xburn: 3, xwrap: 0.005, xltx: 0.01, xback: 0.03, xsame: 0.02, xslow: 0.3, xlag: 300 * MS, ..b() });
        // the thirty-third review's FK1, the owner's option (a): a database that starts with no `_morm` comment, and
        // the comment removed by hand (no row): its two scripts (world::fk1_removal), the review's probe 1 and probe
        // 5, and random settings
        v.push(Cfg { name: "(k) removal", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2c: 5, nocom: true, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(k) removal, writers before the open", max: 1, budget: 2, servers: 2, several: true, only: Some(F), fj2c: 6, nocom: true, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(k) two servers, the function, no comment, removals", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], nocom: true, xrm: 0.03, xburn: 2, xslow: 0.3, ..b() });
        v.push(Cfg { name: "(k) two servers, stored text, no comment, removals", servers: 2, several: true, only: Some(ST), world: 0.3, mix: [1., 2., 0., 0., 0., 0., 2., 0., 0.], nocom: true, xrm: 0.02, xburn: 1, ..b() });
        v.push(Cfg { name: "(k) several, one server, no comment, removals", several: true, nocom: true, xrm: 0.03, xburn: 2, xslow: 0.3, ..b() });
        // the thirty-seventh review's FO1 and FO2: its probes R1 and R2 scripted (world::fo_alias), a transaction
        // holding the alias xid itself, and a crossing whose connections' first reads find them unchanged
        v.push(Cfg { name: "(o) the alias held", max: 1, budget: 2, servers: 2, several: true, only: Some(ST), fj2c: 7, xq: 16, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(o) the crossing, first read unchanged", max: 1, budget: 2, servers: 2, several: true, only: Some(ST), fj2c: 8, xq: 16, read_hi: 2 * MS, readfail: 0.0, ..b() });
        // the thirty-eighth review's FP1, its probe P1: the alias held on a quiet server, no xid after it ending first,
        // so the crossing's whole cost comes after the transaction ends (world::fo_alias)
        v.push(Cfg { name: "(p) the alias held, quiet", max: 1, budget: 2, servers: 2, several: true, only: Some(ST), fj2c: 9, xq: 16, read_hi: 2 * MS, readfail: 0.0, ..b() });
        v.push(Cfg { name: "(k) three servers, savepoints, no comment, everything", servers: 3, several: true, sp: 0.9, tx: 0.6, two: 0.9, world: 0.2, mix: [2., 1., 0., 0., 0., 0., 2., 0., 0.], nocom: true, xrm: 0.03, xq: 64, xburn: 3, xwrap: 0.005, xltx: 0.01, xback: 0.03, xsame: 0.02, xslow: 0.3, xlag: 300 * MS, ..b() });
    }
    v
}

// T-0319's setting for each switch
fn fault_setting(f: u32, pooled: bool) -> Cfg {
    let b = || Cfg::base(pooled);
    let hand = [0., 0., 1., 1., 1., 0., 0., 0., 0.];
    match f {
        4 => Cfg { name: "f4", only: Some(F), world: 0.02, mix: hand, ..b() },
        5 => Cfg { name: "f5", only: Some(F), world: 0.004, mix: [1., 0., 0., 0., 0., 0., 0., 0., 0.], mig_refresh: 0.0, mig_col: 0.0, tx: 0.0, held: 0.0, ..b() },
        12 => Cfg { name: "f12", world: 0.2, mix: [3., 3., 1., 1., 1., 0., 0., 0., 0.], ..b() },
        14 => Cfg { name: "f14", servers: 2, several: true, ..b() },
        15 => Cfg { name: "f15", rr: 1.0, tx: 0.6, two: 1.0, gap2: 300 * MS, gap: 30_000.0, world: 0.3, mix: [3., 0., 0., 3.5, 3.5, 0., 0., 0., 0.], one_value: true, ..b() },
        16 => Cfg { name: "f16", tx: 0.9, two: 1.0, gap2: 300 * MS, sp: 1.0, gap: 40_000.0, world: 0.2, held: 0.05, ..b() },
        17 => Cfg { name: "f17", only: Some(CAST), gap: 30_000.0, held: 0.4, held_app: 1.0, held_two: 1.0, held_gap: 300 * MS, tx: 0.36, two: 1.0, gap2: 300 * MS, rr: 1.0, world: 0.3, mix: [3., 0., 0., 3.5, 3.5, 0., 0., 0., 0.], one_value: true, ..b() },
        18 => Cfg { name: "f18", splitgap: 20 * MS, ..b() },
        21 => Cfg { name: "f21", land: 1.0, ..b() },
        22 => Cfg { name: "f22", land: 1.0, tx: 0.9, two: 1.0, gap: 50_000.0, world: 0.2, mix: [0., 0., 0., 1., 1., 0., 0., 0., 0.], ..b() },
        23 => Cfg { name: "f23", lockwait: 20 * MS, tx: 0.0, held: 0.0, world: 0.2, mix: [0., 0., 1., 0., 1., 0., 0., 0., 0.], ..b() },
        24 => Cfg { name: "f24", budget: 8, only: Some(ST), burst: 1.0, burst_lo: 4, burst_hi: 8, gap: 50_000.0, world: 0.3, mix: [0., 0., 0., 0., 0., 0., 1., 0., 0.], ..b() },
        25 => Cfg { name: "f25", co_gap: 50 * MS, ..b() },
        27 => Cfg { name: "f27", tx: 0.6, retry0: true, co_gap: 50 * MS, timeout: 0.15, one_value: true, ..b() },
        28 => Cfg { name: "f28", two: 1.0, world: 0.2, ..b() },
        29 => Cfg { name: "f29", two: 1.0, world: 0.2, ser: 0.25, retry2: true, ..b() },
        30 => Cfg { name: "f30", role_limit: 4, ..b() },
        31 => Cfg { name: "f31", tx: 0.6, two: 0.9, gap2: 300 * MS, sp: 0.9, gap: 80_000.0, world: 0.2, mix: [1., 0.5, 0.5, 0.5, 0.5, 0.25, 6., 0.25, 0.], ..b() },
        34 => Cfg { name: "f34", held: 0.4, held_app: 1.0, held_rerun: 0.9, held_two: 1.0, held_gap: 300 * MS, gap: 40_000.0, ..b() },
        120 => Cfg { name: "f120", only: Some(NOC), tx: 0.8, held: if pooled { 0. } else { 0.1 }, world: 0.1, mix: [1., 0., 0., 4., 0., 0., 2., 0., 0.], ..b() },
        123 => Cfg { name: "f123", only: Some(TWO), tx: 0.8, held: if pooled { 0. } else { 0.1 }, world: 0.1, mix: [1., 0., 0., 4., 0., 0., 0., 0., 0.], ..b() },
        36 => Cfg { name: "f36", only: Some(TWO), tx: 0.8, held: if pooled { 0. } else { 0.1 }, world: 0.1, mix: [1., 0., 0., 4., 0., 0., 0., 0., 0.], ..b() },
        38 => Cfg { name: "f38", only: Some(TRIG), held: 0.4, held_app: 1.0, held_two: 1.0, held_gap: 300 * MS, gap: 40_000.0, mig_refresh: 0.0, world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() },
        132 => Cfg { name: "f132", long: 1.0, gap: 120_000.0, ..b() },
        // the thirty-second review's FJ2(b): the read at open ignored, a connection judged by its open time alone
        47 => Cfg { name: "f47", servers: 2, several: true, only: Some(F), world: 0.03, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() },
        // option (c): switch 48 is FJ2(b) as written, by the epoch's <n> everywhere with no read at a transaction's
        // end, the open question's option (a), caught by I4's bound per change of a server's <n>; switch 49 leaves out
        // the read at a transaction's end, caught by I8's clause on errors with no read
        48 => Cfg { name: "f48", servers: 2, several: true, only: Some(ST), world: 0.3, mix: [1., 2., 0., 0., 0., 0., 2., 0., 0.], ..b() },
        49 => Cfg { name: "f49", servers: 2, several: true, only: Some(F), tx: 0.9, sp: 1.0, two: 1.0, world: 0.03, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], ..b() },
        // option (b) on xid wraparound: switch 50 is option (c)'s <n>-only compare, caught by I8 where a lowering and
        // a migration back return a server's <n> to a connection's; switch 51 the xmin compare without the horizon,
        // caught by I8 where after the counter goes round a migration back has the xmin a connection opened under
        50 => Cfg { name: "f50", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], xback: 0.05, ..b() },
        51 => Cfg { name: "f51", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], xq: 8, xburn: 2, xback: 0.05, ..b() },
        // the thirty-third review's FK1: switch 52 is the gap before option (a), C as for an xmin of 0 when the open
        // finds no row, caught by I8's clause on a written comment judged unchanged where the comment is written and
        // removed again while a connection that opened with no row lives
        52 => Cfg { name: "f52", servers: 2, several: true, only: Some(F), world: 0.1, mix: [4., 0., 0., 0., 0., 0., 0., 0., 0.], nocom: true, xrm: 0.05, ..b() },
        _ => Cfg { name: "defaults", ..b() },
    }
}

fn run(c: &Cfg, seed0: u64, count: u64, threads: usize) -> (BTreeMap<&'static str, (u32, String)>, BTreeMap<&'static str, u64>) {
    let next = Arc::new(AtomicU64::new(0));
    let acc = Arc::new(Mutex::new((BTreeMap::<&'static str, (u32, String)>::new(), BTreeMap::<&'static str, u64>::new())));
    let mut hs = vec![];
    for _ in 0..threads {
        let (next, acc, c) = (next.clone(), acc.clone(), c.clone());
        hs.push(std::thread::spawn(move || {
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= count {
                    break;
                }
                let mut s = Sim::new(c.clone(), seed0 + k);
                s.spawn(Box::pin(world::driver()), 0);
                run_loop(&mut s);
                world::end_checks(&mut s);
                let mut a = acc.lock().unwrap();
                if s.fails.keys().any(|k| !k.starts_with("lit ") && !k.starts_with("ez ") && !k.starts_with("mid ")) {
                    a.0.entry("ANY").or_insert((0, String::new())).0 += 1;
                }
                for (k2, (_, m)) in s.fails.iter() {
                    let e = a.0.entry(k2).or_insert((0, format!("seed {}: {}", seed0 + k, m)));
                    e.0 += 1;
                }
                for (k2, n) in s.cnt.iter() {
                    let e = a.1.entry(k2).or_insert(0);
                    if k2.ends_with("(max)") { *e = (*e).max(*n) } else { *e += n }
                }
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    Arc::try_unwrap(acc).unwrap().into_inner().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let which = a.get(1).map_or("all", |x| x.as_str());
    let fault: u32 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let seed0: u64 = a.get(3).map_or(0, |x| x.parse().unwrap());
    let count: u64 = a.get(4).map_or(256, |x| x.parse().unwrap());
    let mode = a.get(5).map_or("both", |x| x.as_str());
    let verbose = std::env::var("V").is_ok();
    let threads = std::env::var("T").map_or(11, |x| x.parse().unwrap());
    if let Some(x) = which.strip_prefix("set") {
        let f: u32 = x.parse().unwrap();
        let mut c = fault_setting(f, mode == "pooled");
        c.fault = fault;
        let (f1, _) = run(&c, seed0, count, threads);
        for (k, (x, m)) in &f1 {
            println!("{} {} e.g. {}", x, k, m);
        }
        return;
    }
    if which == "faults" {
        let pl = [1, 6, 7, 8, 9, 10, 14, 20, 22, 23, 25, 26, 27, 28, 29, 33, 35, 36, 37, 38, 39, 40];
        for f in (0..41u32).chain([132, 47, 48, 49, 50, 51, 52]) {
            for pooled in [false, true] {
                if (pooled && !pl.contains(&f)) || (!pooled && [22, 23, 26, 27, 35].contains(&f)) || f == 0 {
                    continue;
                }
                let mut c = fault_setting(f, pooled);
                let (f0, _) = run(&c, seed0, count, threads);
                c.fault = if f == 132 { 32 } else { f };
                let (f1, _n1) = run(&c, seed0, count, threads);
                if std::env::var("V").is_ok() { println!("{:?}", _n1); }
            let show = |x: &BTreeMap<&'static str, (u32, String)>| x.iter().filter(|(k, _)| !k.starts_with("lit ") && !k.starts_with("ez ") && !k.starts_with("mid ")).map(|(k, v)| format!("{}={}", k, v.0)).collect::<Vec<_>>().join("; ");
                println!("switch {} [{}]: {}   | no fault: {}", f, if pooled { "pooled" } else { "straight" }, show(&f1), show(&f0));
            }
        }
        return;
    }
    for pooled in [false, true] {
        if (mode == "straight" && pooled) || (mode == "pooled" && !pooled) {
            continue;
        }
        for mut c in settings(pooled) {
            if which != "all" && c.name != which {
                continue;
            }
            c.fault = fault;
            for f in ["noreset", "real", "notrig", "noboth", "pooled2", "nonoc", "notwo"] {
                if std::env::var("OPT").is_ok_and(|o| o.split(',').any(|x| x == f)) {
                    match f {
                        "noreset" => c.noreset = true,
                        "real" => c.retired_real = true,
                        "pooled2" => c.pooled2 = pooled,
                        "notrig" => c.trig = false,
                        "nonoc" => c.nocast = false,
                        "notwo" => c.twot = false,
                        _ => c.both_stmt = false,
                    }
                }
            }
            let t = std::time::Instant::now();
            let (f, n) = run(&c, seed0, count, threads);
            println!("== {} [{}] fault {} seeds {}..{} ({:.1}s)", c.name, if pooled { "pooled" } else { "straight" }, fault, seed0, seed0 + count, t.elapsed().as_secs_f64());
            for (k, (x, m)) in &f {
                println!("   FAIL {:4}/{} {}{}", x, count, k, if verbose { format!("   e.g. {}", m) } else { String::new() });
            }
            if verbose {
                for (k, x) in &n {
                    println!("        {} = {}", k, x);
                }
            }
        }
    }
}
