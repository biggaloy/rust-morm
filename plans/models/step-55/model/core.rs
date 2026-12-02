// Throwaway model for step 55's EZ round: R-1270's procedure on a discrete-event scheduler.
// One async fn per call; the code between two awaits is one step.
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

pub const MS: u64 = 1000;
pub const S: u64 = 1_000_000;

thread_local! { static SIM: Cell<*mut Sim> = const { Cell::new(std::ptr::null_mut()) }; }
pub fn w() -> &'static mut Sim {
    SIM.with(|s| unsafe { &mut *s.get() })
}

pub struct Sleep {
    at: u64,
    armed: bool,
}
impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        let s = w();
        if !self.armed {
            self.armed = true;
            s.seq += 1;
            let (q, c) = (s.seq, s.cur);
            s.heap.push(Reverse((self.at, q, c)));
            Poll::Pending
        } else if s.now >= self.at {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}
pub fn sleep(d: u64) -> Sleep {
    Sleep { at: w().now + d, armed: false }
}
// wait in the pool's queue until a slot or a connection comes back
pub struct Wait {
    p: usize,
    armed: bool,
}
impl Future for Wait {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.armed {
            return Poll::Ready(());
        }
        self.armed = true;
        let s = w();
        let c = s.cur;
        s.pools[self.p].waiters.push_back(c);
        Poll::Pending
    }
}
pub fn wait(p: usize) -> Wait {
    Wait { p, armed: false }
}
type Task = Pin<Box<dyn Future<Output = ()>>>;

#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn p(&mut self, x: f64) -> bool {
        self.f() < x
    }
    pub fn r(&mut self, a: u64, b: u64) -> u64 {
        if b <= a { a } else { a + self.next() % (b - a + 1) }
    }
    pub fn n(&mut self, k: u64) -> u64 {
        self.next() % k
    }
    pub fn exp(&mut self, mean: f64) -> u64 {
        (-(1.0 - self.f()).ln() * mean) as u64
    }
}

#[derive(Clone, Debug)]
pub struct Cfg {
    pub name: &'static str,
    pub pooled: bool,
    pub procs: usize,
    pub servers: usize,
    pub several: bool,
    pub w: u64,
    pub e: u64,
    pub pend_max: usize,
    pub cool_max: usize,
    pub caches: bool,
    pub max: usize,
    pub budget: usize,
    pub role_limit: usize,
    pub events: usize,
    pub gap: f64,
    pub burst: f64,
    pub burst_lo: u64,
    pub burst_hi: u64,
    pub world: f64,
    // mig, lower, drop, keep, col, nothing, stored, refuse, relabel-by-hand
    pub mix: [f64; 9],
    pub mig_refresh: f64,
    pub mig_col: f64,
    pub tx: f64,
    pub held: f64,
    pub two: f64,
    pub gap2: u64,
    pub rr: f64,
    pub sp: f64,
    pub retry0: bool,
    pub retry2: bool,
    pub ser: f64,
    pub held_two: f64,
    pub held_app: f64,
    pub held_rerun: f64,
    pub long: f64,
    pub held_gap: u64,
    pub timeout: f64,
    pub land: f64,
    pub lockwait: u64,
    pub one_value: bool,
    pub only: Option<u8>,
    pub client: bool,
    pub co_gap: u64,
    // the thirty-first review's FI1: the review's trace, scripted (world::fi1_driver), and the longest read of <n>
    pub fi1: bool,
    // the thirty-second review's FJ2: its trace, scripted (world::fj2_driver)
    pub fj2: bool,
    // option (c)'s scripts (world::fj2c_driver): 1 the review's trace with savepoints first, 2 a lowering and a
    // migration that bring <n> back to the value a connection opened under
    pub fj2c: u8,
    pub read_hi: u64,
    pub retired_real: bool,
    pub both_stmt: bool,
    pub trig: bool,
    pub noreset: bool,
    pub splitgap: u64,
    // the owner's option (b) on xid wraparound (xid.rs): the 32-bit xmin's modulus, 2^32 unless a setting makes it
    // small so the counter goes round in a run; the xid world's rates per tick of about 20 ms (xid_driver): up to
    // xburn xids burnt, a wraparound event, a long transaction, the same text set again by hand, a lowering followed
    // by a migration back; the share of migrations whose cutover took its xid before it commits (xslow); and how
    // long a standby may still count an ended long transaction running (xlag)
    pub xq: u64,
    pub xburn: u64,
    pub xwrap: f64,
    pub xltx: f64,
    pub xsame: f64,
    pub xback: f64,
    pub xslow: f64,
    pub xlag: u64,
    // the thirty-third review's FK1 (the owner's option (a)): whether the database starts with no `_morm` comment
    // (nocom), and the rate per tick of xid_driver of a removal of the comment by hand (xrm), DROP SCHEMA _morm or
    // COMMENT ON SCHEMA _morm IS NULL, which lowers <n> to 0 and leaves no row
    pub nocom: bool,
    pub xrm: f64,
    pub pooled2: bool,
    pub wait_at: u64,
    pub fault: u32,
    pub readfail: f64,
    pub proc_lag: bool,
    pub path_out: bool,
    pub nocast: bool,   // statement 9, which casts no parameter, in the load
    pub twot: bool,     // statement 10, which casts parameters to two types, in the load
    pub stc: bool,
}
impl Cfg {
    pub fn base(pooled: bool) -> Cfg {
        Cfg {
            name: "defaults",
            pooled,
            procs: 1,
            servers: 1,
            several: false,
            w: S,
            e: S,
            pend_max: 64,
            cool_max: 64,
            caches: true,
            max: 4,
            budget: 5,
            role_limit: 1000,
            events: 2000,
            gap: 20.0 * 1000.0,
            burst: 0.2,
            burst_lo: 2,
            burst_hi: 8,
            world: 0.055,
            mix: [4., 2., 2., 2., 2., 1., 2., 1., 0.],
            mig_refresh: 0.5,
            mig_col: 0.5,
            tx: 0.35,
            held: if pooled { 0.0 } else { 0.10 },
            two: 0.3,
            gap2: 10 * MS,
            rr: 0.5,
            sp: 0.3,
            retry0: false,
            retry2: false,
            ser: 0.02,
            held_two: 0.3,
            held_app: 0.5,
            held_rerun: 0.5,
            long: 0.0,
            held_gap: 10 * MS,
            timeout: 0.01,
            land: 0.5,
            lockwait: 500,
            one_value: false,
            only: None,
            client: true,
            co_gap: 0,
            fi1: false,
            fj2: false,
            fj2c: 0,
            read_hi: 200 * MS,
            retired_real: false,
            both_stmt: true,
            trig: true,
            noreset: false,
            splitgap: 500,
            xq: 1 << 32,
            xburn: 0,
            xwrap: 0.0,
            xltx: 0.0,
            xsame: 0.0,
            xback: 0.0,
            xslow: 0.0,
            xlag: 0,
            nocom: false,
            xrm: 0.0,
            pooled2: false,
            wait_at: 0,
            fault: 0,
            readfail: 0.01,
            proc_lag: false,
            path_out: false,
            nocast: true,
            twot: true,
            stc: true,
        }
    }
}

// ---- world ----
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum TS {
    Cur,
    Dropped,
    Kept,
    Retired,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Label {
    Shared,
    New(u32),
    Newest,
    Bad,
    RetX,
    RetReal,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Named {
    Cur,
    Kept(u32),
    Ret(u32),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Err {
    A0,
    XX,
    D42804,
    P22 { named: Named, ret: bool, lab: Label, stored: bool },
    T57,
    S40,
    F25,
    // the twenty-ninth review's FG1: another server error off the no-confirm list, such as a STRICT read's P0002
    // when the stored row is gone, or one the function raises further on
    OT,
    // the thirtieth review's FH1: another 22P02 that isn't enum_in's, such as bad text for a number, same SQLSTATE
    N22,
}
impl Err {
    pub fn code(&self) -> u8 {
        match self {
            Err::A0 => 1,
            Err::XX => 2,
            Err::D42804 => 3,
            Err::P22 { .. } => 4,
            Err::T57 => 5,
            Err::S40 => 6,
            Err::F25 => 7,
            Err::OT => 8,
            Err::N22 => 4,
        }
    }
    pub fn noconf(&self) -> bool {
        matches!(self, Err::T57 | Err::S40 | Err::F25)
    }
}
pub const CAST: u8 = 0;
pub const COL: u8 = 1;
pub const PATH: u8 = 2;
pub const F: u8 = 3;
pub const ST: u8 = 4;
pub const H: u8 = 5;
pub const BOTH: u8 = 6;
pub const TRIG: u8 = 7;
pub const STC: u8 = 8; // SELECT (c::st)::text, (($1::text)::st)::text: a column's text beside the parameter's cast
pub const NOC: u8 = 9; // SELECT (c::st)::text: no parameter cast
// INSERT ... ($1::st, $2::kind) or ($1::st, $2::pair), or SELECT ($1::st)::text, (c::kind)::text FROM s: a parameter
// cast beside a second type, a parameter's cast to it or a conversion of the statement's own SQL, or a composite or
// domain over st beside st; after a hand-made change the stale conversion's message names the type of st's cast
pub const TWO: u8 = 10;
pub fn casts(k: u8) -> bool {
    matches!(k, CAST | TRIG | STC | TWO)
}
pub fn castlike(k: u8) -> bool {
    matches!(k, CAST | STC | NOC | TWO)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    None,
    Stmt(u64),
    Sess(u64),
    Kept(u32),
    Path,
    Data,
    Inj,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Spec {
    pub stmt: u8,
    pub val: u8,
    pub label: Label,
    pub path: u8,
    pub shape: u8,
}
impl Spec {
    pub fn bytes(&self) -> (u8, Label) {
        (self.val, self.label)
    }
}
pub type Text = (u8, i64, u64);
#[derive(Clone, Debug)]
pub struct Copy {
    pub id: u64,
    pub at: u64,
    pub ty: u32,
    pub resets: u32,
    pub planned: u64,
    pub col: u32,
    pub path: u8,
    pub by: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Comp {
    pub ver: u32,
    pub refresh: u32,
    pub at: u64,
}
pub struct Sess {
    pub opened: u64,
    // FJ2: the server this session is on, straight to Postgres
    pub srv: usize,
    pub f: Option<Comp>,
    pub s: Option<Comp>,
    pub h: Option<(u8, u32, u32, u64)>,
    pub b: Option<(u32, u32)>,
    pub copies: Vec<(Text, Copy)>,
}
#[derive(Clone, Debug)]
pub struct Out {
    pub r: Result<u32, Err>,
    pub cause: Cause,
    pub oracle: Result<u32, u8>,
    pub cached: bool,
    pub copy: Option<u64>,
    pub copy_at: u64,
    pub copy_by: usize,
    pub comp: Option<Comp>,
    pub sess_opened: u64,
    pub t: u64,
    pub ver: u32,
    // FJ2: the session's server, when the change that left its compiled code stale replayed there, and whether that
    // change was a migration's
    pub srv: usize,
    pub rep_at: u64,
    pub mig: bool,
}

pub struct Db {
    pub n: i64,
    pub nhist: Vec<(u64, i64)>,
    pub replay: Vec<Vec<(u64, i64)>>,
    // state, since when in it, when it left current
    pub types: Vec<(TS, u64, u64)>,
    pub col: u32,
    pub colhist: Vec<u64>,
    pub resets: u32,
    pub refresh: u32,
    pub stored_bad: bool,
    // the twenty-ninth review's FG1: what the stored text holds when it isn't _morm_retired_x: 0 a good label, 1
    // NULL, 2 no row (the function answers NULL), 3 a value its function fails on another way (Err::OT); the
    // thirtieth review's FH1: 4 another bad label (another 22P02 from enum_in), 5 a good label and bad text for a
    // number the function reads next (a 22P02 from another routine, Err::N22)
    pub stored_alt: u8,
    pub stored_nm: bool,
    pub last_change: u64,
    pub refused_until: u64,
    pub last_refusal_end: u64,
    pub last_reconnect: u64,
    // the thirty-second review's FJ2: per server, when each type version became current there (a standby replays a
    // change after its commit), whether each version was left by a migration, the replay times of the change made
    // now (a migration's type change and its <n> replay together), and the scripted trace's lags
    pub tlag: Vec<Vec<u64>>,
    pub vmig: Vec<bool>,
    pub mig_t: Option<(u64, Vec<u64>)>,
    pub force_d: Option<Vec<u64>>,
}
// ---- pool ----
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Act {
    None,
    Clear, // salt behind PgBouncer
    Replace,
}
pub struct Entry {
    pub stmt: u8,
    pub bytes: Option<(u8, Label)>,
    pub err: u8,
    pub marked: bool,
    pub xx: bool,
    pub replace: bool,
    pub expiry: u64,
    pub id: u64,
}
pub struct Epoch {
    pub id: u64,
    pub t: u64,
    pub n: i64,
    pub end: u64,
    pub susp: bool,
    pub noextra: bool,
}
pub struct Conn {
    pub id: u64,
    pub opened: u64,
    pub sgen: u64,
    pub cgen: u64,
    pub cc: (u64, u64),
    pub sess: usize,
    pub cache: HashMap<u8, Text>,
    pub last_srv: usize,
    pub mark: Option<u64>,
    // the thirty-second review's FJ2(b): the <n> it opened under, read as it opened, in a pool that reaches several
    // servers straight to Postgres; and whether row A4's mark came from that <n> alone
    pub nopen: i64,
    pub mark_n: bool,
    // the read at open's leftovers, option (c): a stale-session error returned as it is with no read of <n> on this
    // connection, so its transaction's end reads <n> on it (endchk); and that read found it changed or failed, so it's
    // closed before it's used again or goes back to the pool (closepend)
    pub endchk: bool,
    pub closepend: bool,
    // option (b) on xid wraparound: the read at open's <n>, xmin and C (xid.rs)
    pub xo: crate::xid::OpenRd,
}
pub struct ActRec {
    pub t: u64,
    pub n: i64,
    pub snap: u64,
    pub snap_lit: u64,
    pub lr_lit: i64,
    pub rise: u64, // how many times the last-read <n> had risen when the <n> it was taken under was current
    pub rise_lit: u64,
    pub kind: Act,
    pub cgen: u64,
}
#[derive(Default)]
pub struct Pool {
    pub sgen: u64,
    pub cgen: u64,
    pub due: Act,
    pub starting: bool,
    pub win: Option<(u64, i64, u64)>,
    pub epoch: Option<Epoch>,
    pub epoch_seq: u64,
    pub extra: u32,
    pub entries: VecDeque<Entry>,
    pub cool: VecDeque<(u8, u64)>,
    pub n: i64,
    pub snap: u64,
    pub rises: u64,
    pub tickets: u64,
    pub horizon: u64,
    pub highest: i64,
    pub marker: (i64, u64),
    pub step_n0: i64,
    pub step_snap: u64,
    pub step_rise: u64,
    pub idle: Vec<Conn>,
    pub slots: usize,
    pub open: usize,
    pub waiters: VecDeque<usize>,
    // records
    pub acts: Vec<ActRec>,
    pub adopts: Vec<u64>,
    pub epochs: Vec<(u64, u64, u64, u64, u64)>, // id, t, snap, rises, open at start
    pub ep_repl: HashMap<u64, u32>,
    pub ep_open: HashMap<u64, u32>,
    pub cg_repl: HashMap<u64, u32>,
    pub sopens: Vec<u64>,
    // the twenty-eighth review's FF1: each stale-driven replacement, when it's counted, and whose it is, 0 an
    // epoch's (a replacement, a discard, a held connection's release), 1 a *replace* action's at checkout
    pub repl_t: Vec<(u64, u8)>,
    // FJ2(b): replacements and opens of connections old only by the <n> they opened under, per epoch
    pub byn_repl: HashMap<u64, u32>,
    pub byn_t: Vec<u64>,
    // option (c): connections closed at their transaction's end, when that read found their server's <n> changed
    // since they opened (endc_t), or when it failed (endc_fail)
    pub endc_t: Vec<u64>,
    pub endc_fail: u64,
    // the twenty-ninth review's FG2: each connection whose own confirming run requested *replace* (rows A2 and B3),
    // by id, until a checkout replaces it
    pub req_conn: HashMap<u64, u64>,
    // a debugging record of each epoch replacement: time, epoch, site (1 A2 beside, 2 A2 in its slot, 3 B3's
    // discard, 4 a held release), printed with DBGR=1 when R-0981's span check fails
    pub repl_dbg: Vec<(u64, u64, u8)>,
    pub owed: Vec<(u64, u64, bool)>,
    pub applied_snap: u64,
    pub inflight: Vec<u64>,
    pub overl: HashMap<u64, bool>,
    pub confs: Vec<(u64, bool)>,
    pub unconfs: Vec<u64>,
    pub req_t: Vec<u64>,
    pub co_t: Vec<u64>,
    pub acts_t: Vec<u64>,
    pub fails_tx: HashMap<(u8, bool), Vec<(u64, u64)>>,
    // the twenty-fifth review's FC1: each search_path SchemaChanged with no .retry(n), as (its run's error, its run's start,
    // and, for the twenty-sixth review's FD1, its transaction's start, before its checkout)
    pub path_fx: HashMap<u8, Vec<(u64, u64, u64)>>,
    pub removals: HashMap<u8, Vec<u64>>,
    // the twenty-seventh review's FE1: each cool-down entry removed before its expiry, as (when, 1 a pool-wide action,
    // 2 an adoption or a moved <n>, 3 the cap), and each statement's last row D2 Error::SchemaChanged
    pub cool_rm: HashMap<u8, Vec<(u64, u8)>>,
    pub d2_sc: HashMap<u8, u64>,
    pub created: HashMap<u8, Vec<u64>>,
    pub moved: Vec<(u64, i64, u64)>,
}
impl Default for Act {
    fn default() -> Self {
        Act::None
    }
}
pub struct Srv {
    pub sess: usize,
    pub busy: bool,
    pub kill: bool,
}

pub struct Sim {
    pub now: u64,
    pub seq: u64,
    pub cur: usize,
    pub heap: BinaryHeap<Reverse<(u64, u64, usize)>>,
    pub tasks: Vec<Option<Task>>,
    pub rng: Rng,
    pub c: Cfg,
    pub db: Db,
    pub sess: Vec<Sess>,
    pub pools: Vec<Pool>,
    pub srv: Vec<Srv>,
    pub ids: u64,
    pub hand: bool,
    pub fails: BTreeMap<&'static str, (u32, String)>,
    pub cnt: BTreeMap<&'static str, u64>,
    pub seen_copy: HashSet<u64>,
    pub sc_copy: HashSet<u64>,
    pub app_copy: HashSet<u64>,
    pub noreset_at: HashMap<u32, u64>,
    pub connfail: HashMap<u64, u32>,
    // FI1's script: the next open that succeeds changes the stored text to a good label, before the run on it
    pub fi1_arm: bool,
    // FJ2: servers the next opens land on, in order, straight to Postgres; random when empty
    pub land_q: VecDeque<usize>,
    // option (c): the transaction each connection first returned a stale-session error as it is in with no read of
    // <n> on it, by connection id, and a counter of transactions (an attempt, a call outside one)
    pub nr_txn: HashMap<u64, u64>,
    pub txn_seq: u64,
    // option (b) on xid wraparound: its own random stream, so settings without the xid world draw as before; the
    // xid state; and the end of the main driver, which stops the xid driver
    pub xrng: Rng,
    pub xs: crate::xid::XState,
    pub xdone: bool,
}

impl Sim {
    pub fn new(c: Cfg, seed: u64) -> Box<Sim> {
        let mut s = Box::new(Sim {
            now: 0,
            seq: 0,
            cur: 0,
            heap: BinaryHeap::new(),
            tasks: vec![],
            rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x55AA_1234_77),
            c: c.clone(),
            db: Db {
                n: 1,
                nhist: vec![(0, 1)],
                replay: vec![],
                types: vec![(TS::Cur, 0, u64::MAX)],
                col: 0,
                colhist: vec![0],
                resets: 0,
                refresh: 0,
                stored_bad: false,
                stored_alt: 0,
                stored_nm: false,
                last_change: 0,
                refused_until: 0,
                last_refusal_end: 0,
                last_reconnect: 0,
                tlag: vec![],
                vmig: vec![false],
                mig_t: None,
                force_d: None,
            },
            sess: vec![],
            pools: vec![],
            srv: vec![],
            ids: 0,
            hand: false,
            fails: BTreeMap::new(),
            cnt: BTreeMap::new(),
            seen_copy: HashSet::new(),
            sc_copy: HashSet::new(),
            app_copy: HashSet::new(),
            noreset_at: HashMap::new(),
            connfail: HashMap::new(),
            fi1_arm: false,
            land_q: VecDeque::new(),
            nr_txn: HashMap::new(),
            txn_seq: 0,
            xrng: Rng(seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ 0x0BAD_5EED_1234),
            xs: crate::xid::XState::new(c.servers, c.xq, 1000, c.nocom),
            xdone: false,
        });
        s.db.replay = (0..c.servers).map(|_| vec![(0, 1)]).collect();
        s.db.tlag = (0..c.servers).map(|_| vec![0]).collect();
        if c.xq < (1 << 32) {
            let b = s.xrng.r(c.xq, 2 * c.xq);
            s.xs = crate::xid::XState::new(c.servers, c.xq, b, c.nocom);
        }
        // FK1: a database with no `_morm` comment reads as <n> 0 with no row, the pool's start read included
        let n0: i64 = if c.nocom { 0 } else { 1 };
        if c.nocom {
            s.db.n = 0;
            s.db.nhist = vec![(0, 0)];
            s.db.replay = (0..c.servers).map(|_| vec![(0, 0)]).collect();
        }
        for _ in 0..c.procs {
            s.pools.push(Pool { n: n0, tickets: 1, horizon: 1, highest: n0, marker: (n0, 0), step_n0: n0, ..Pool::default() });
        }
        if c.pooled {
            for _ in 0..3 {
                let id = s.new_sess();
                s.srv.push(Srv { sess: id, busy: false, kill: false });
            }
        }
        s
    }
    pub fn id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }
    pub fn new_sess(&mut self) -> usize {
        let o = self.now;
        // FJ2: straight to Postgres a session is on one server, the scripted one or one at random
        let srv = if self.lagmode() { self.land_q.pop_front().unwrap_or_else(|| self.rng.n(self.c.servers as u64) as usize) } else { 0 };
        self.sess.push(Sess { opened: o, srv, f: None, s: None, h: None, b: None, copies: vec![] });
        self.sess.len() - 1
    }
    pub fn fail(&mut self, k: &'static str, m: String) {
        let e = self.fails.entry(k).or_insert((0, m));
        e.0 += 1;
    }
    pub fn wake(&mut self, p: usize) {
        if let Some(t) = self.pools[p].waiters.pop_front() {
            self.seq += 1;
            let (n, q) = (self.now, self.seq);
            self.heap.push(Reverse((n, q, t)));
        }
    }
    pub fn inc(&mut self, k: &'static str) {
        *self.cnt.entry(k).or_insert(0) += 1;
    }
    pub fn inc_by(&mut self, k: &'static str, n: u64) {
        *self.cnt.entry(k).or_insert(0) += n;
    }
    pub fn cur_ver(&self) -> u32 {
        (self.db.types.len() - 1) as u32
    }
    // FJ2: straight to Postgres with more than one server, each server replays every type change at its own delay
    pub fn lagmode(&self) -> bool {
        !self.c.pooled && self.c.servers > 1
    }
    // the type version current on server k now
    pub fn sver(&self, k: usize) -> u32 {
        if !self.lagmode() {
            return self.cur_ver();
        }
        let now = self.now;
        self.db.tlag[k].iter().rposition(|t| *t <= now).unwrap_or(0) as u32
    }
    // when the version after v became current on server k: the replay there of the change that left v
    pub fn rep_at(&self, k: usize, v: u32) -> u64 {
        if !self.lagmode() {
            return self.db.types[v as usize].1;
        }
        self.db.tlag[k].get(v as usize + 1).copied().unwrap_or(u64::MAX)
    }
    // the <n> server k holds now
    pub fn n_now_at(&self, k: usize) -> i64 {
        if self.c.servers <= 1 {
            return self.db.n;
        }
        let now = self.now;
        self.db.replay[k].iter().rev().find(|x| x.0 <= now || x.0 == 0).unwrap().1
    }
    // enum_in on server k: a version still current there is current, whatever the primary holds
    pub fn enum_in_at(&self, k: usize, v: u32, l: Label) -> Result<u32, Err> {
        if self.lagmode() && v == self.sver(k) && v != self.cur_ver() {
            let ret = matches!(l, Label::RetX | Label::RetReal);
            let has = match l {
                Label::Shared => true,
                Label::New(x) => x <= v,
                _ => false,
            };
            return if has { Ok(v) } else { Err(Err::P22 { named: Named::Cur, ret, lab: l, stored: false }) };
        }
        self.enum_in(v, l)
    }
    pub fn spawn(&mut self, t: Task, at: u64) {
        let id = self.tasks.len();
        self.tasks.push(Some(t));
        self.seq += 1;
        let q = self.seq;
        self.heap.push(Reverse((at, q, id)));
    }

    // ---- Postgres ----
    pub fn enum_in(&self, v: u32, l: Label) -> Result<u32, Err> {
        let (st, _, _) = self.db.types[v as usize];
        let ret = matches!(l, Label::RetX | Label::RetReal);
        let named = match st {
            TS::Cur => Named::Cur,
            TS::Kept => Named::Kept(v),
            TS::Retired => Named::Ret(v),
            TS::Dropped => return Err(Err::XX),
        };
        let has = match (st, l) {
            (TS::Retired, Label::RetReal) => true,
            (TS::Retired, _) => false,
            (_, Label::Shared) => true,
            (_, Label::New(x)) => x <= v,
            (_, Label::Newest) => v == self.cur_ver(),
            _ => false,
        };
        if has { Ok(v) } else { Err(Err::P22 { named, ret: ret || matches!(named, Named::Ret(_)), lab: l, stored: false }) }
    }
    pub fn stored(&self) -> Label {
        if self.db.stored_bad { Label::RetX } else { Label::Shared }
    }
    pub fn stored2(&self) -> Label {
        if self.db.stored_nm { Label::Newest } else { Label::Shared }
    }
    pub fn oracle(&self, sp: &Spec) -> Result<u32, u8> {
        self.oracle_at(sp, None)
    }
    // FJ2: what a fresh session on the call's server answers; a function compiles against that server's catalog
    pub fn oracle_at(&self, sp: &Spec, k: Option<usize>) -> Result<u32, u8> {
        let cur = self.cur_ver();
        if let Some(k) = k.filter(|_| self.lagmode() && matches!(sp.stmt, F | TRIG | ST)) {
            let ck = self.sver(k);
            if ck != cur {
                return match sp.stmt {
                    F | TRIG => self.enum_in_at(k, ck, sp.label).map_err(|e| e.code()),
                    _ if !self.db.stored_bad && self.db.stored_alt == 3 => Err(Err::OT.code()),
                    _ if !self.db.stored_bad && self.db.stored_alt >= 4 => Err(Err::N22.code()),
                    _ if !self.db.stored_bad && self.db.stored_alt != 0 => Ok(ck),
                    _ => self.enum_in_at(k, ck, self.stored()).map_err(|e| e.code()),
                };
            }
        }
        match sp.stmt {
            CAST | F | TRIG | TWO => self.enum_in(cur, sp.label).map_err(|e| e.code()),
            ST if !self.db.stored_bad && self.db.stored_alt == 3 => Err(Err::OT.code()),
            ST if !self.db.stored_bad && self.db.stored_alt >= 4 => Err(Err::N22.code()),
            ST if !self.db.stored_bad && self.db.stored_alt != 0 => Ok(cur),
            ST => self.enum_in(cur, self.stored()).map_err(|e| e.code()),
            STC => self.enum_in(cur, self.stored2()).and_then(|_| self.enum_in(cur, sp.label)).map_err(|e| e.code()),
            NOC => self.enum_in(cur, self.stored2()).map_err(|e| e.code()),
            _ => Ok(0),
        }
    }
    fn comp(&mut self, sid: usize, f: bool) -> Comp {
        let k = self.sess[sid].srv;
        let (cur, rf, now) = (self.sver(k), self.db.refresh, self.now);
        let slot = if f { &mut self.sess[sid].f } else { &mut self.sess[sid].s };
        match slot {
            Some(c) if c.refresh == rf => *c,
            _ => {
                let v = if self.c.fault == 41 { self.db.types.iter().rposition(|t| t.0 == TS::Retired).map_or(cur, |x| x as u32) } else { cur };
                let c = Comp { ver: v, refresh: rf, at: now };
                *slot = Some(c);
                c
            }
        }
    }
    // how: Some(text) runs a cached copy of that text, preparing it on a miss; keep: Some(text) drops any copy of
    // that text and prepares it again; neither: unnamed
    pub fn exec(&mut self, sid: usize, sp: &Spec, how: Option<Text>, keep: Option<Text>, by: usize) -> Out {
        let now = self.now;
        let cur = self.cur_ver();
        let mut copy: Option<Copy> = None;
        let mut was = false;
        if let Some(t) = how.or(keep) {
            if how.is_none() {
                self.sess[sid].copies.retain(|(x, _)| *x != t);
            }
            let pos = self.sess[sid].copies.iter().position(|(x, _)| *x == t);
            if let Some(i) = pos {
                let x = self.sess[sid].copies.remove(i);
                self.sess[sid].copies.push(x);
                was = true;
            } else {
                let id = self.id();
                let c = Copy { id, at: now, ty: cur, resets: self.db.resets, planned: now, col: self.db.col, path: sp.path, by };
                self.sess[sid].copies.push((t, c));
                if self.c.pooled && self.sess[sid].copies.len() > 16 {
                    self.sess[sid].copies.remove(0);
                }
            }
            let rs = self.db.resets;
            let l = self.sess[sid].copies.last_mut().unwrap();
            if l.1.resets != rs {
                l.1.resets = rs;
                l.1.ty = cur;
                l.1.planned = now;
            }
            copy = Some(l.1.clone());
        }
        let k = self.sess[sid].srv;
        let oracle = self.oracle_at(sp, Some(k));
        let mut comp = None;
        let mut ver = cur;
        let (r, cause) = match sp.stmt {
            CAST | TWO => {
                let v = copy.as_ref().map_or(cur, |c| c.ty);
                ver = v;
                let mut r = self.enum_in(v, sp.label);
                if sp.stmt == TWO {
                    // the stale cast's type is kept under a name the statement's other cast has, or inside a kept
                    // composite or domain whose field or base type is the one the statement also casts to
                    if let Err(Err::P22 { named: Named::Kept(_), ret, lab, stored }) = r {
                        r = Err(Err::P22 { named: Named::Cur, ret, lab, stored });
                    }
                }
                let cause = match r {
                    Err(_) if v != cur => Cause::Stmt(self.db.types[v as usize].1),
                    _ => Cause::None,
                };
                (r, cause)
            }
            STC | NOC => {
                let v = copy.as_ref().map_or(cur, |c| c.ty);
                ver = v;
                let stored = |e| if let Err::P22 { named, ret, lab, .. } = e { Err::P22 { named, ret, lab, stored: true } } else { e };
                let r = self.enum_in(v, self.stored2()).map_err(stored).and_then(|x| if sp.stmt == STC { self.enum_in(v, sp.label) } else { Ok(x) });
                let cause = match r {
                    Err(_) if v != cur => Cause::Stmt(self.db.types[v as usize].1),
                    _ => Cause::None,
                };
                (r, cause)
            }
            TRIG => {
                let v = copy.as_ref().map_or(cur, |c| c.ty);
                ver = v;
                match self.enum_in(v, sp.label) {
                    Err(e) => (Err(e), if v != cur { Cause::Stmt(self.db.types[v as usize].1) } else { Cause::None }),
                    Ok(_) => {
                        let c = self.comp(sid, true);
                        comp = Some(c);
                        ver = c.ver;
                        let r = self.enum_in_at(k, c.ver, sp.label);
                        let ck = self.sver(k);
                        let cause = match r {
                            Err(Err::P22 { named: Named::Kept(x), .. }) => Cause::Kept(x),
                            Err(_) if c.ver != ck => Cause::Sess(self.db.types[c.ver as usize].1),
                            _ => Cause::None,
                        };
                        (r, cause)
                    }
                }
            }
            COL | PATH | BOTH => {
                let a0 = match &copy {
                    Some(c) if sp.stmt == PATH && c.path != sp.path => Some(Cause::Path),
                    Some(c) if c.col != self.db.col && (sp.stmt != PATH || sp.path == 0) => Some(Cause::Stmt(self.db.colhist[(c.col + 1) as usize])),
                    _ => None,
                };
                match a0 {
                    Some(x) => (Err(Err::A0), x),
                    None if sp.stmt == BOTH => {
                        let (cv, rf) = (self.db.col, self.db.refresh);
                        match self.sess[sid].b {
                            Some((c, r)) if r == rf && c != cv => (Err(Err::D42804), Cause::Sess(self.db.colhist[(c + 1) as usize])),
                            Some((_, r)) if r == rf => (Ok(0), Cause::None),
                            _ => {
                                self.sess[sid].b = Some((cv, rf));
                                (Ok(0), Cause::None)
                            }
                        }
                    }
                    None => (Ok(0), Cause::None),
                }
            }
            F | ST => {
                let c = self.comp(sid, sp.stmt == F);
                comp = Some(c);
                ver = c.ver;
                let l = if sp.stmt == F { sp.label } else { self.stored() };
                let mut r = self.enum_in_at(k, c.ver, l);
                let ck = self.sver(k);
                // FG1: NULL or no row never reaches the conversion, and answers; a value the function fails on
                // another way fails so on any session; a session whose compiled type was dropped fails first
                if sp.stmt == ST && !self.db.stored_bad && self.db.stored_alt == 4 {
                    // FH1: another bad label fails in enum_in on every session, naming the type that session
                    // compiled, so a stale one's names the retired type, which holds _morm_retired_
                    r = self.enum_in_at(k, c.ver, Label::Bad).map_err(|e| if let Err::P22 { named, ret, lab, .. } = e { Err::P22 { named, ret, lab, stored: true } } else { e });
                } else if sp.stmt == ST && !self.db.stored_bad && self.db.stored_alt == 5 {
                    // FH1: a good label, then bad text for a number: a stale session fails at the label first
                    if r.is_ok() {
                        r = Err(Err::N22);
                    }
                } else if sp.stmt == ST && !self.db.stored_bad && self.db.stored_alt != 0 && r != Err(Err::XX) {
                    r = if self.db.stored_alt == 3 { Err(Err::OT) } else { Ok(ck) };
                }
                let cause = match r {
                    // FH1: another bad label is bad on every session, the kept type's and the current one's alike;
                    // only a stale session's, naming the retired type, is that session's error
                    Err(Err::P22 { named, lab: Label::Bad, .. }) if sp.stmt == ST && !matches!(named, Named::Ret(_)) => Cause::None,
                    Err(Err::P22 { named: Named::Kept(v), .. }) => Cause::Kept(v),
                    Err(Err::OT) | Err(Err::N22) => Cause::None,
                    Err(_) if c.ver != ck => Cause::Sess(self.db.types[c.ver as usize].1),
                    _ => Cause::None,
                };
                (r, cause)
            }
            _ => {
                let cv = if sp.shape == 0 { self.db.col } else { 0 };
                let rf = self.db.refresh;
                match self.sess[sid].h {
                    Some((sh, c, r, at)) if r == rf => {
                        comp = Some(Comp { ver: c, refresh: r, at });
                        if sh != sp.shape {
                            (Err(Err::D42804), Cause::Data)
                        } else if c != cv {
                            (Err(Err::D42804), Cause::Sess(self.db.colhist[(c + 1) as usize]))
                        } else {
                            (Ok(0), Cause::None)
                        }
                    }
                    _ => {
                        self.sess[sid].h = Some((sp.shape, cv, rf, now));
                        (Ok(0), Cause::None)
                    }
                }
            }
        };
        if !matches!(sp.stmt, CAST | F | ST | TRIG | STC | NOC | TWO) {
            ver = 0;
        }
        Out {
            r,
            cause,
            oracle,
            cached: was,
            copy: copy.as_ref().map(|c| c.id),
            copy_at: copy.as_ref().map_or(0, |c| c.planned),
            copy_by: copy.as_ref().map_or(by, |c| c.by),
            comp,
            sess_opened: self.sess[sid].opened,
            t: now,
            ver,
            srv: k,
            rep_at: if matches!(sp.stmt, F | ST | TRIG) { comp.map_or(0, |c| self.rep_at(k, c.ver)) } else { 0 },
            mig: !matches!(sp.stmt, F | ST | TRIG) || comp.is_some_and(|c| self.db.vmig.get(c.ver as usize).copied().unwrap_or(false)),
        }
    }
    pub fn visible(&self, o: &Out) -> bool {
        match (o.r, o.oracle) {
            (Err(e), Err(x)) => e.code() != x,
            (Err(_), Ok(_)) => true,
            _ => false,
        }
    }
    // the change that left the copy a run used stale, if any
    pub fn copy_change(&self, sp: &Spec, o: &Out) -> Option<u64> {
        match sp.stmt {
            CAST | STC | NOC | TWO if o.cached && o.ver != self.cur_ver() => Some(self.db.types[o.ver as usize].2),
            COL | PATH | BOTH => match o.cause {
                Cause::Stmt(t) if o.r == Err(Err::A0) => Some(t),
                _ => None,
            },
            _ => None,
        }
    }
}

pub fn run_loop(s: &mut Box<Sim>) {
    SIM.with(|c| c.set(&mut **s as *mut Sim));
    let waker = Waker::noop();
    loop {
        let next = {
            let m = w();
            match m.heap.pop() {
                None => break,
                Some(Reverse((t, _, id))) => {
                    m.now = t;
                    m.cur = id;
                    let k = m.tasks[id].take();
                    (id, k)
                }
            }
        };
        if let (id, Some(mut t)) = next {
            let mut cx = Context::from_waker(waker);
            if t.as_mut().poll(&mut cx).is_pending() {
                w().tasks[id] = Some(t);
            }
        }
    }
}
