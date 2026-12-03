// The owner's option (b) on xid wraparound (INDEX's Decisions, "xid wraparound (2026-12-02)"): the comment row's
// versions with their writers' full xids, a 32-bit xmin (modelled modulo Cfg::xq, 2^32 unless a setting makes it
// small so the counter goes round within a run), each server's snapshot (its lowest running xid H0 and its next xid
// N, the snapshot's xmin and xmax), wraparound events and long transactions that hold H0 back.
//
// Each xid, or block of burnt xids, has per server the time that server learns it (seen, its first WAL record
// replayed) and the time it ends there (done, its commit or abort replayed); on a server at time t the snapshot's
// next xid is one more than the highest xid seen, and its lowest running xid the lowest xid below that not done, as
// a standby's known-assigned xids give it. WAL replays in order on each server (wal_last), so a standby that has
// replayed a write has replayed every record before it.
//
// The procedure, by mode (Sim::fj2_mode): b'h' the decision as written in (the default): a read counts the server
// changed when <n> or xmin differs from the open's, or its next xid is above C, the first full xid at or after the
// open's H0 whose low 32 bits are the open's xmin; b'x' (switch 51) the xmin compare without the horizon; b'c'
// (switch 50, or FJ2_OPT=c) the <n>-only compare of option (c), as at d4e23d9.
//
// The thirty-third review's FK1, the owner's option (a): a version can be no row (the comment removed by hand, or a
// database that starts with none, Cfg::nocom), read as <n> 0 with no xmin (NOROW, which differs from every xmin);
// with no row at the open, C is the open's lowest running xid H0. Switch 52 is the gap before it, C as for an xmin
// of 0; FK1_OPT=n0 takes C from the open's next xid instead, the option the review rejected (its probe 5).
use crate::core::*;

pub const NOROW: u64 = u64::MAX;

pub struct Xr {
    pub x0: u64,
    pub len: u64,
    pub seen: Vec<u64>,
    pub done: Vec<u64>,
    // a transaction that can hold H0 back past a later write: a long transaction, or a slow cutover's parent
    pub older: bool,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct OpenRd {
    pub n: i64,
    pub xmin: u64,
    pub c: u64,
    pub n0: u64,
    pub vid: u64,
    pub xfull: u64,
    // the model's own record, not the procedure's: since the thirty-seventh review's FO1, a transaction that took its
    // xid before this version's write, or at or before the last xid seen on the connection's server with the
    // version's 32 bits, ran there at the open, the text's condition for spare (ii) and the crossing; with FO_OFF=1
    // the earlier record, at or before the last such xid below the open's next xid
    pub older: bool,
    // FK1: the open found no row
    pub norow: bool,
    // FO1 and FO2, the model's own record: the last xid seen on the server at the open with the version's 32 bits
    // (the version's write itself until the counter goes round past it); whether a transaction that took its xid
    // before that xid ran there (FO1's "before", the wording before the fix); and whether one that took its xid
    // before the version's write did (the comment's last write, not the crossing)
    pub last: u64,
    pub strict: bool,
    pub pre: bool,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Rd {
    pub n: i64,
    pub xmin: u64,
    pub h0: u64,
    pub next: u64,
    pub vid: u64,
    pub xfull: u64,
}
pub struct XState {
    pub next: u64,
    pub recs: Vec<Xr>,
    // the indices of records that may still run somewhere, pruned as time passes
    pub live: Vec<usize>,
    // per server: (visible from, <n>, writer's full xid, version id, no row)
    pub cv: Vec<Vec<(u64, i64, u64, u64, bool)>>,
    // FK1: the next committed write is a removal, leaving no row
    pub norow_next: bool,
    // spare (iii), FK1: times of replacements and closes of connections that opened with no row
    pub sp3: Vec<u64>,
    pub wal_last: Vec<u64>,
    pub vseq: u64,
    pub force: Option<Vec<u64>>,
    // a slow cutover's parent, taken before its write commits: (record index, whether the write runs in a savepoint
    // with an xid of its own)
    pub parent: Option<(usize, bool)>,
    // spares and writes, for the checks: (time, server, C) of spare (i); time of spare (ii), and whether an older
    // transaction still ran on that server then
    pub sp1: Vec<(u64, usize, u64)>,
    pub sp2: Vec<(u64, bool)>,
    // the thirty-eighth review's FP1: each spare (ii) after its transaction ended, as (time, pool, server, the
    // connection's open time, the end it follows: the latest end on that server of a transaction the condition
    // counts now, or None if there's none); and the records that can hold H0 back (Xr::older), for that end
    pub sp2a: Vec<(u64, usize, usize, u64, Option<u64>)>,
    pub olds: Vec<usize>,
}
impl XState {
    pub fn new(servers: usize, q: u64, base: u64, nocom: bool) -> XState {
        let k = servers.max(1);
        let _ = q;
        XState {
            next: base + 1,
            recs: vec![Xr { x0: base, len: 1, seen: vec![0; k], done: vec![0; k], older: false }],
            live: vec![],
            cv: (0..k).map(|_| vec![(0, if nocom { 0 } else { 1 }, base, 0, nocom)]).collect(),
            norow_next: false,
            sp3: vec![],
            wal_last: vec![0; k],
            vseq: 0,
            force: None,
            parent: None,
            sp1: vec![],
            sp2: vec![],
            sp2a: vec![],
            olds: vec![],
        }
    }
}
// the thirty-seventh review's FO1 and FO2: FO_OFF=1 keeps the earlier classing of spare (ii) and the crossing
pub fn fo_off() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("FO_OFF").is_ok_and(|v| !v.is_empty()))
}
pub fn horizon(xmin: u64, h0: u64, q: u64) -> u64 {
    h0 + ((xmin + q - h0 % q) % q)
}
impl Sim {
    fn nsrv(&self) -> usize {
        self.c.servers.max(1)
    }
    // when each server replays a WAL record written now: in order, at its own delay straight to Postgres with several
    // servers, at once elsewhere
    pub fn wal_times(&mut self) -> Vec<u64> {
        let now = self.now;
        let k = self.nsrv();
        let mut v = vec![];
        for i in 0..k {
            let d = if let Some(f) = &self.xs.force { f[i] } else if self.lagmode() { self.xrng.r(0, 800 * MS) } else { 0 };
            let t = (now + d).max(self.xs.wal_last[i]);
            self.xs.wal_last[i] = t;
            v.push(t);
        }
        v
    }
    // take xids: a block of len, seen and done at once (burnt), or one that runs until xend
    pub fn xtake(&mut self, len: u64, running: bool, older: bool) -> usize {
        let ts = self.wal_times();
        let x0 = self.xs.next;
        self.xs.next += len;
        let done = if running { vec![u64::MAX; ts.len()] } else { ts.clone() };
        self.xs.recs.push(Xr { x0, len, seen: ts, done, older });
        let i = self.xs.recs.len() - 1;
        if running {
            self.xs.live.push(i);
        }
        if older {
            self.xs.olds.push(i);
        }
        i
    }
    // a running record ends: each server learns it at its own replay, a standby a while later when extra is set
    pub fn xend(&mut self, i: usize, extra: u64) {
        let ts = self.wal_times();
        for (k, t) in ts.into_iter().enumerate() {
            let e = if k > 0 || self.lagmode() { self.xrng.r(0, extra) } else { 0 };
            self.xs.recs[i].done[k] = t + e;
        }
    }
    // a committed write of the comment row: its writer's xid (a new one, the slow cutover's parent's, or a
    // subtransaction's taken now under that parent), visible on each server at ts (the <n>'s replay times)
    pub fn xwrite(&mut self, n: i64, ts: &[u64]) {
        let now = self.now;
        let k = self.nsrv();
        let x = match self.xs.parent.take() {
            Some((pi, sub)) => {
                let x = if sub {
                    let x = self.xs.next;
                    self.xs.next += 1;
                    self.xs.recs.push(Xr { x0: x, len: 1, seen: ts.to_vec(), done: ts.to_vec(), older: false });
                    x
                } else {
                    self.xs.recs[pi].x0
                };
                self.xs.recs[pi].done = ts.to_vec();
                x
            }
            None => {
                let x = self.xs.next;
                self.xs.next += 1;
                self.xs.recs.push(Xr { x0: x, len: 1, seen: ts.to_vec(), done: ts.to_vec(), older: false });
                x
            }
        };
        for i in 0..k {
            self.xs.wal_last[i] = self.xs.wal_last[i].max(ts[i]);
        }
        self.xs.vseq += 1;
        let vid = self.xs.vseq;
        let norow = std::mem::take(&mut self.xs.norow_next);
        for i in 0..k {
            let t = if self.c.servers <= 1 { now } else { ts[i] };
            self.xs.cv[i].push((t, n, x, vid, norow));
        }
        self.inc("(h) committed writes of the comment row");
    }
    // what a read on server k at t finds: the row version and the snapshot's bounds
    pub fn xread(&mut self, k: usize, t: u64, strict: bool) -> Rd {
        let q = self.c.xq;
        let vis = |a: u64| if strict { a < t } else { a <= t };
        let e = *self.xs.cv[k].iter().rev().find(|e| vis(e.0) || e.0 == 0).unwrap();
        // the snapshot's next xid: one more than the highest xid this server has seen
        // (the snapshot's xmax: one more than the highest xid ended there; records that aren't long transactions or
        // parents end in WAL order, so the first such one ended, from the newest, bounds the rest)
        let mut next = 0;
        for r in self.xs.recs.iter().rev() {
            if vis(r.done[k]) || r.done[k] == 0 {
                next = next.max(r.x0 + r.len);
                if !r.older {
                    break;
                }
            }
        }
        // its lowest running xid: the lowest xid below next not yet done on this server
        let horizon_t = t.saturating_sub(20 * S);
        let mut h0 = next;
        let recs = &self.xs.recs;
        self.xs.live.retain(|i| recs[*i].done.iter().any(|d| *d > horizon_t));
        for i in self.xs.live.iter() {
            let r = &self.xs.recs[*i];
            let running = if strict { r.done[k] >= t } else { r.done[k] > t };
            if r.x0 < next && running {
                h0 = h0.min(r.x0);
            }
        }
        // the versions written after a long transaction began are counted in recs, not live; a write's own record is
        // done at its visibility, so a version not yet visible is above next or running in live through its parent
        Rd { n: e.1, xmin: if e.4 { NOROW } else { e.2 % q }, h0, next, vid: e.3, xfull: e.2 }
    }
    // the read at open, kept per connection: <n>, xmin and C (and the model's own record of the version)
    pub fn xopen(&mut self, k: usize) -> OpenRd {
        let now = self.now;
        let r = self.xread(k, now, false);
        let q = self.c.xq;
        let norow = r.xmin == NOROW;
        // FK1(a): with no row, C is the open's lowest running xid; switch 52, the gap before it, takes C as for an
        // xmin of 0; FK1_OPT=n0 from the open's next xid
        let c = if !norow {
            horizon(r.xmin, r.h0, q)
        } else if self.c.fault == 52 {
            horizon(0, r.h0, q)
        } else if std::env::var("FK1_OPT").as_deref() == Ok("n0") {
            r.next
        } else {
            r.h0
        };
        // the model's own record: a transaction still running there that took its xid at or before the last xid with
        // the version's 32 bits, the version's write itself unless the counter went round. FO1: that last xid is the
        // last one the server has seen (its first record replayed), so a transaction holding it, or one before it
        // while it and every later xid still run, counts; the earlier record (FO_OFF=1) took the last one below the
        // open's next xid, which leaves those out
        let (mut older, mut strict, mut pre, mut last) = (false, false, false, 0);
        if !norow {
            let hi = self.xs.recs.iter().rev().find(|x| x.seen[k] <= now || x.seen[k] == 0).map_or(r.next, |x| x.x0 + x.len);
            let hi = hi.max(r.next);
            last = hi - 1 - ((hi - 1 + q - r.xmin) % q);
            let last_lit = r.next - 1 - ((r.next - 1 + q - r.xmin) % q);
            for i in self.xs.live.iter() {
                let x = &self.xs.recs[*i];
                if !(x.older && x.done[k] > now) {
                    continue;
                }
                if fo_off() {
                    older |= x.x0 <= last_lit;
                }
                // running on this server: it has seen the transaction's xid and not yet its end
                if x.seen[k] > now {
                    continue;
                }
                // break 130: FO1's gap, the crossing's condition as worded before the fix, a transaction that took
                // its xid before the last xid with the 32 bits, so one holding that xid itself counts in no class
                if !fo_off() {
                    older |= if self.c.fault == 130 { x.x0 < last } else { x.x0 <= last };
                }
                strict |= x.x0 < last;
                pre |= x.x0 < r.xfull;
            }
        }
        self.inc("(h) reads at open");
        if norow {
            self.inc("(k) reads at open that found no row");
        }
        if !norow && !fo_off() && older && !pre {
            self.inc("(o) opens in the crossing: a transaction no newer than the last xid with the 32 bits ran");
            if c >= r.next {
                self.inc("(o) opens in the crossing with C at or above the open's next xid (FO2)");
            }
            if !strict {
                self.inc("(o) opens in the crossing held only by a transaction holding that last xid itself (FO1)");
            }
        }
        OpenRd { n: r.n, xmin: r.xmin, c, n0: r.next, vid: r.vid, xfull: r.xfull, older, norow, last, strict, pre }
    }
    // a later read's verdict against the open's: 0 unchanged; 1 changed by a write (<n> or xmin, or with mode b'c'
    // <n> alone); 2 spare (i), the next xid past C with C at or above the open's next xid; 3 spare (ii), C below it,
    // a transaction older than the version's write running at the open. The model checks it against the versions
    // themselves: a later version judged unchanged fails I8's new clause
    pub fn xjudge(&self, mode: u8, o: &OpenRd, nopen: i64, r: &Rd) -> u8 {
        if r.n != nopen {
            1
        } else if mode != b'c' && r.xmin != o.xmin {
            1
        } else if mode == b'h' && r.next > o.c {
            // FO1 and FO2: spare (ii), the comment's last write or the crossing, by the text's condition at the open
            // (the model's record o.older); FO_OFF=1 the earlier classing, by C against the open's next xid
            if o.norow { 4 } else if fo_off() { if o.c >= o.n0 { 2 } else { 3 } } else if o.older { 3 } else { 2 }
        } else {
            0
        }
    }
    pub fn xverdict(&mut self, mode: u8, o: &OpenRd, nopen: i64, r: &Rd) -> u8 {
        let mut v = self.xjudge(mode, o, nopen, r);
        // the model knows the versions: past C with a later version read is a write caught by the horizon (its xmin
        // the same 32 bits after the counter went round), not a spare
        if v >= 2 && r.vid != o.vid {
            v = 1;
            if o.norow {
                // FK1(a): no row at the open and no row again, the comment written and removed between
                self.inc("(k) no row at the open and again, the comment written and removed between, caught by C = H0");
            } else {
                self.inc("(h) a later version with the same xmin, caught by the horizon");
            }
        }
        let lit = mode == b'c' && self.c.fault != 50;
        if v == 0 && r.vid != o.vid && !lit {
            let m = format!("t={} n={} xmin={} next={} opened under vid {} (full xid {}, C {}, N0 {}) read vid {} (full xid {})", self.now, r.n, r.xmin, r.next, o.vid, o.xfull, o.c, o.n0, r.vid, r.xfull);
            self.fail("I8 (h) a connection whose server's comment was written since it opened judged unchanged", m);
        }
        let at = || format!("C={} N0={} last={} next={}", o.c, o.n0, o.last, r.next);
        if v == 2 {
            self.inc("(h) spare (i): next xid past C");
            // FO1: a connection counted changed by a C below its open's next xid is spare (ii) or the crossing; one
            // with neither condition at its open is a spare no stated condition covers
            if !fo_off() && o.c < o.n0 {
                self.fail("(o) spare (i) with C below the open's next xid", format!("t={} {}", self.now, at()));
            }
        }
        if v == 4 {
            self.inc("(k) spare (iii): no row at the open, next xid past its H0");
        }
        if v == 3 {
            if o.c < o.n0 {
                self.inc("(h) spare (ii): C below the open's next xid");
            } else {
                self.inc("(o) spare (ii): the crossing, C at or above the open's next xid (FO2)");
            }
            if fo_off() {
                if !o.older {
                    self.fail("(h) spare (ii) with no transaction older than the comment's last write running at the open", format!("t={} C={} N0={}", self.now, o.c, o.n0));
                }
            } else if o.pre {
                // R-0981: for the comment's last write C is that write's xid, below the open's next xid (an earlier
                // xid with its 32 bits only where the model's small modulus lets a transaction outlive a whole round)
                self.inc("(o) spare (ii): the comment's last write");
                if o.c >= o.n0 {
                    self.fail("(o) spare (ii) by the comment's last write with C at or above the open's next xid", format!("t={} {} write={}", self.now, at(), o.xfull));
                }
                if o.c != o.xfull {
                    self.inc("(o) spare (ii): the comment's last write, C an earlier xid with its 32 bits (small modulus)");
                }
            } else {
                // R-0981: for the crossing C is that last xid itself (an earlier one only where the model's small
                // modulus lets a transaction outlive a whole round)
                self.inc("(o) spare (ii): the crossing");
                if o.c > o.last {
                    self.fail("(o) the crossing with C above the last xid with the 32 bits", format!("t={} {}", self.now, at()));
                }
                if o.c != o.last {
                    self.inc("(o) spare (ii): the crossing, C an earlier xid with the 32 bits (small modulus)");
                }
                if !o.strict {
                    self.inc("(o) spare (ii): the crossing held only by a transaction holding the last xid itself (FO1)");
                    self.fail("lit FO1 the crossing counts only a transaction that took its xid before the last xid with the 32 bits", format!("t={} {}", self.now, at()));
                }
            }
        }
        if v == 0 && mode == b'h' && !fo_off() && r.vid == o.vid && !o.norow && o.older {
            if o.pre {
                // R-0981: its first read counts it changed
                self.fail("(o) spare (ii) by the comment's last write judged unchanged", format!("t={} {}", self.now, at()));
            } else {
                // FO2: in the crossing, unchanged until a transaction with an xid at or after C has ended there
                self.inc("(o) reads in the crossing that found the connection unchanged, nothing at or after C ended (FO2)");
                self.fail("lit FO2 the crossing counts a connection changed at its first read", format!("t={} {}", self.now, at()));
            }
        }
        v
    }
    // the condition's limit on server k now: a transaction that took its xid at or before it counts (the server's
    // current comment version's write, or, since FO1, the last xid the server has seen with its 32 bits; FO_OFF=1:
    // the write, which counts at or before it too, where the text says before, a write's xid never running then)
    fn xlim(&self, k: usize) -> u64 {
        let now = self.now;
        let e = self.xs.cv[k].iter().rev().find(|e| e.0 <= now || e.0 == 0).unwrap();
        if fo_off() || e.4 {
            e.2
        } else {
            let q = self.c.xq;
            let xmin = e.2 % q;
            let hi = self.xs.recs.iter().rev().find(|x| x.seen[k] <= now).map_or(e.2 + 1, |x| x.x0 + x.len).max(e.2 + 1);
            hi - 1 - ((hi - 1 + q - xmin) % q)
        }
    }
    // whether a transaction older than the server's current comment version, or, since FO1, no newer than the last
    // xid the server has seen with its 32 bits, still runs there now (FO_OFF=1: the first only)
    pub fn xolder_now(&self, k: usize) -> bool {
        let now = self.now;
        let lim = self.xlim(k);
        self.xs.live.iter().any(|i| {
            let x = &self.xs.recs[*i];
            x.older && x.x0 <= lim && x.done[k] > now
        })
    }
    // the thirty-eighth review's FP1: the latest end on server k, at or before now, of a transaction the condition
    // counts now (its xid at or before xlim); the limit only rises, so every transaction the condition counted at a
    // connection's open is among them, and once none runs, each has ended at or before that end
    pub fn xlast_end(&self, k: usize) -> Option<u64> {
        let now = self.now;
        let lim = self.xlim(k);
        self.xs.olds.iter().filter_map(|i| {
            let x = &self.xs.recs[*i];
            (x.x0 <= lim && x.done[k] <= now).then_some(x.done[k])
        }).max()
    }
    // spare (ii): record it, and after its transaction ended the end it follows (FP1)
    pub fn xsp2(&mut self, p: usize, k: usize, opened: u64) {
        let now = self.now;
        let o = self.xolder_now(k);
        self.xs.sp2.push((now, o));
        if !o {
            let e = self.xlast_end(k);
            self.xs.sp2a.push((now, p, k, opened, e));
        }
    }
    // the model's own check of spare (ii)'s cause, kept for xverdict
    #[allow(dead_code)]
    pub fn xq(&self) -> u64 {
        self.c.xq
    }
}

// the xid world, straight to Postgres in the settings that turn it on: burnt xids, wraparound events (the counter
// moved round, as pg_resetwal or about 2^32 real transactions would), long transactions holding an xid, the same
// text set again by hand, and lowerings each followed by a migration back
pub async fn xid_driver() {
    loop {
        let g = {
            let s = w();
            if s.xdone {
                return;
            }
            s.xrng.exp(20_000.0)
        };
        sleep(g.max(1)).await;
        let s = w();
        let b = s.c.xburn;
        if b > 0 {
            let n = s.xrng.r(0, b);
            if n > 0 {
                s.xtake(n, false, false);
            }
        }
        if s.xrng.p(s.c.xwrap) {
            let q = s.c.xq;
            let n = q - s.xrng.r(1, 8.min(q - 1));
            s.xtake(n, false, false);
            s.inc("(h) wraparound events");
        }
        if s.xrng.p(s.c.xltx) {
            let i = s.xtake(1, true, true);
            let d = s.xrng.r(100 * MS, 2 * S);
            let now = s.now;
            s.inc("(h) long transactions");
            s.spawn(Box::pin(ltx_end(i, d)), now);
        }
        if s.xrng.p(s.c.xsame) {
            let n = s.db.n;
            crate::world::bump(s, n);
            s.inc("(h) the same text set again by hand");
        }
        // FK1: the comment removed by hand, while there is one; a share of removals take their xid before they
        // commit, as slow cutovers do
        if s.c.xrm > 0.0 && s.xrng.p(s.c.xrm) && s.db.n > 0 && !s.xs.cv[0].last().unwrap().4 {
            if s.c.xslow > 0.0 && s.xrng.p(s.c.xslow) {
                let i = s.xtake(1, true, true);
                let d = s.xrng.r(MS, 100 * MS);
                let now = s.now;
                s.inc("(k) removals that took their xid before they commit");
                s.spawn(Box::pin(slow_rm(i, d)), now);
            } else {
                crate::world::remove_comment(s);
            }
        }
        if s.xrng.p(s.c.xback) {
            let n = s.db.n;
            if n > 0 {
                crate::world::bump(s, n - 1);
                let d = s.xrng.r(MS, 50 * MS);
                let now = s.now;
                s.inc("(h) lowerings by hand followed by a migration back");
                s.spawn(Box::pin(mig_back(d)), now);
            }
        }
    }
}
async fn ltx_end(i: usize, d: u64) {
    sleep(d).await;
    let s = w();
    let extra = s.c.xlag;
    s.xend(i, extra);
}
async fn slow_rm(i: usize, d: u64) {
    sleep(d).await;
    let s = w();
    if s.xs.cv[0].last().unwrap().4 {
        // the comment is gone already: this removal deletes nothing and ends
        s.xend(i, 0);
        return;
    }
    s.xs.parent = Some((i, false));
    crate::world::remove_comment(s);
}
async fn mig_back(d: u64) {
    sleep(d).await;
    let s = w();
    crate::world::migrate_now(s);
}
