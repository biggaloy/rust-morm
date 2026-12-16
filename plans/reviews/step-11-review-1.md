# Step 11, review 1 (deep): PR #15 at `e4933fa`

Independent review of step 11 (`morm::Pool`), PR #15, branch `step-11-pool`, head `e4933fa`, the whole PR (`git diff origin/main...origin/step-11-pool`). Read on the PR branch: `rules.md`, `contracts.md`, `steps/11-pool.md` and its "Reads" list (proof 12); step 12's R-0675 and step 14's lines on `__client()` and the generation word, only to check what this step leaves to them. On `origin/main`: INDEX's "Step 11 built (2026-12-17)" and the step 10 entries it relies on (S10-4 (a), "Step 10 merged"), and the PR body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 6 (S11-1 to S11-6). S11-1 is the serious one: a request dropped mid-statement leaves its backend running outside the pool, so the pool's `max` and the connection budget are exceeded silently. S11-2 needs the owner: the budget is keyed by the configured address, so the same server reached two ways gets two budgets.
- **Nits:** 2 (S11-7, S11-8), for `plans/backlog.md`.
- **Ready apart from the open questions?** No: S11-1 and S11-3 to S11-6 need one fix round, and S11-2 needs the owner's choice first.
- The rest is right and well tested on real servers: checkout runs no query (checked on `pg_stat_activity`), warm start, growing and the two-stage idle shrinking, `max_queries`, `max_lifetime` and `recycle_when` only on return, `PoolBusy`, `25006` discard and failover to the new primary across two servers, the `53300` backoff, the stale-generation counter (once each, never behind a pooler), `pool_stats()`, `db.pool(name)`, and step 10's tests on the pooled `__client()`. Choices 2 to 9 and 11 to 17 are sound; choice 1 is S11-2. Choice 17 (the budget behind PgBouncer) is replaced by step 12's R-0675, which is in step 12's text. `deadpool` 0.13.1 is the crate `contracts.md` names for `morm`, with default features off; it adds only `deadpool-runtime`.

## Checks run

- `check_coverage.py --step 11 --code crates tests benches fuzz .github` and the plain form, on `e4933fa`: 1301 requirements, 337 test obligations, 0 problems, both.
- `check_step_refs.py`: 217 pairs, 0 gaps. `budget.py`: 60 steps, 0 over the cap. `decisions_by_step.py` with origin/main's `INDEX.md` (`4380d47`): 225 Decisions, 726 bindings, 0 gaps (on the PR branch's older INDEX it reports the 2 Dependabot gaps the PR body names; main has since placed that entry). The PR changes nothing under `plans/`, so `manifest.json` is unchanged and no ID needs an INDEX entry.
- CI on `e4933fa`: every job green: coverage, fmt, clippy, unit, trybuild, doc, integration on Postgres 15 to 18 over TCP and a socket, pooler, msrv, features, ci.
- Local, on throwaway servers under `~/.claude/scratch/s11r1` (Postgres 18.6 and 17.11), target directory in this worktree's scratch, offline: `cargo test -p morm-tests --test pool --test config` passed, 16 and 19, over a socket on 18.6. The end-to-end test's restart printed 1 failed attempt for the default pool and 0 for the others.
- **My own probes** (a test file in a scratch checkout, never pushed, on 18.6 and 17.11, the same on both):
  - **A: dropped requests.** Pool `min = 1`, `max = 2`. Eight times: check out, start `SELECT pg_sleep(20)`, drop it after 100 ms with `tokio::time::timeout`. Then `pool_stats().size` was 0, and `pg_stat_activity` showed **8** backends of the app, all still `active` in `pg_sleep` (S11-1).
  - **B: one server, two addresses.** `[database]` over the socket and `[pools.jobs]` over `127.0.0.1`, both `max = 1000`, `max_connections = 100`: the default pool got `(1, 92)` and `db.pool("jobs")` also `(1, 92)`, 184 together, with no warning about the other (S11-2).
  - **C: what a plain login role can read.** `pg_control_system()`'s `system_identifier`: yes. `current_setting('data_directory')`: no (permission denied). Bears on S11-2's options.

## Findings

### S11-1 · blocks · R-0629, R-0650, R-0633 · `crates/morm/src/pool.rs` (`Pooled::drop`), `tests/tests/pool.rs` (`each_query_holds_only_its_own_connection`)

**What's wrong.** A `Pooled` dropped with a statement in flight is taken out of the pool with `Object::take` and its client dropped. That lowers deadpool's size at once, but tokio-postgres's connection task keeps the socket until the statement's response arrives, and the server keeps running it. Nothing cancels it. So the pool opens replacements while the old backends still hold server slots: the pool's `max` and the process's budget are exceeded, silently, for as long as the statements run (with `statement_timeout = "off"`, the default, that's unbounded). R-0629's "timeouts work normally" and R-0650's shared budget don't hold under timeouts, the common way a request is dropped. The orphaned backends also eat into the safety margin, which bears on the owner's second question.

**Evidence.** Probe A above: 8 live backends for a pool of `max = 2`, its size 0. The PR's own test confirms the backend survives: after checking the timed-out pid isn't handed on, it ends with `select pg_terminate_backend({timed_out})`, which only finds it because it's still running `pg_sleep(30)`. The doc comment on `Pooled` says the connection "is closed when it returns".

**Fix.** When a connection retires with a statement in flight: send a cancel request through the client's `CancelToken` (with the pool's TLS setting, bounded by `connect_timeout`), and keep the connection counted in the pool's size, so `max` and the budget still hold, until its connection task has ended (for example, return the slot only from a task that awaits the cancel and the connection's end, or hold a permit the connection task releases). Test, on a real server: after a timed-out `pg_sleep(30)`, its backend is gone within a bound, and repeated drops on a pool at `max` never leave more than `max` backends for the app in `pg_stat_activity`.

### S11-2 · blocks · owner choice · R-0650, T-0086, choice 1 · `crates/morm/src/pool.rs` (`Server::read`, `fit`)

**What's wrong.** Pools share a budget only when their configured host lists are equal. R-0650 says pools open in one process share the budget "so `db.pool("jobs")` beside the default pool can't double it". With one profile on the socket and another on TCP, or on a host name and its IP, or two DNS names for one server, the budget doubles with no warning. The PR body records the gap but nothing warns the user, and an app that reaches its server over a socket while a job profile uses TCP is ordinary.

**Evidence.** Probe B above. The key is `hosts.to_vec()` from the config (`Server::read`'s `id`).

**Options.**
- (a) Key the budget by the server's identity, read in the same startup statement: `pg_control_system()`'s `system_identifier` (a plain login role can read it on 17.11 and 18.6; check 15 and 16) with `pg_is_in_recovery()`, so a primary and its physical replicas, which share the identifier, keep separate budgets. Replicas of one primary would share one budget: conservative, and loud, since lowering always warns. Survives restarts. No extra round trip.
- (b) Key by `system_identifier` and `pg_postmaster_start_time()`: exact per running server, but a pool opened after a server restart, beside pools opened before it, gets a budget of its own.
- (c) Keep the configured key and add a loud README notice: pools reaching one server by different addresses each get the whole budget; use the same `host` and `port` in every profile.

**Recommendation.** (a): it never exceeds the budget silently, costs nothing at checkout, and errs only toward a lowered pool with a warning. Add a T-0086 case for two addresses of one server.

### S11-3 · blocks · contracts · `plans/plan-approved/contracts.md` (`impl Db`), `crates/morm/src/conn.rs`, `crates/morm/src/lib.rs`

**What's wrong.** `rules.md`: "A change to a shared signature also updates `contracts.md`." `contracts.md` still freezes `pub fn __client(&self) -> &tokio_postgres::Client`; the code is now `pub async fn __client(&self) -> Result<Pooled<'_>>`, which changes more than the return type the comment left to step 11. New items aren't recorded: the public `morm::ConnInfo` and `ConnectOptions::recycle_when(impl Fn(&ConnInfo) -> bool + Send + Sync + 'static)`, and the hidden `Db::__limits()`, `Db::__raise_generation()` and `morm::__private::Pooled` with `start()` and `finished()`, the entry point step 14's `Conn::run` builds on. S10-4 (a) records hidden test accessors in `contracts.md`, and step 14 reads `contracts.md` by section to find what it builds on and removes.

**Fix.** Update the `impl Db` block (the `__client` signature and the two new hidden accessors, with who removes them), add `ConnInfo` and `recycle_when`'s signature, and name `Pooled`, `start` and `finished` beside the internal query entry point's row. Rerun `budget.py` and `check_step_refs.py` (step 14's budget is tight).

### S11-4 · blocks · R-0642, T-0065 · `tests/tests/pool.rs` (`a_connection_that_returns_25006_or_an_admin_shutdown_is_discarded`), `crates/morm/src/pool.rs` (`must_discard`)

**What's wrong.** R-0642 holds two rules, `25006` and the admin shutdown, and `rules.md` asks for a test of each. The admin-shutdown case uses `pg_terminate_backend`, which also closes the socket, so `Pooled::drop`'s `is_closed()` check discards the connection whether or not `must_discard` knows `57P01`. Removing the `ADMIN_SHUTDOWN` arm would leave the test passing. The arm matters where the error arrives on a connection that stays open, as a pooler can do.

**Fix.** Add a test where the `57P01` branch decides: for example an in-process server, as the R-0603 test uses, that answers a query with an `ErrorResponse` carrying `57P01` and keeps the socket open, then check the connection isn't returned to the pool. Keep the real-server case too.

### S11-5 · blocks · R-0603 · `crates/morm/src/connect.rs` (tests), `.github/workflows/ci.yml`

**What's wrong.** R-0603 ("refuses to connect to a server below 15") is tested only against an in-process server that reports `server_version` `14.11`; `rules.md` says integration tests run against real Postgres. The parsing and refusal logic are well tested; what's unproven is a real 14 server's login and that `Db::connect` returns `ServerTooOld` through the pool.

**Fix.** Add a `postgres:14` service to one CI job and an integration test that `Db::connect()` against it returns `Error::ServerTooOld { version_num }` with `version_num` from 140000 to 149999 and opens nothing. Keep the unit tests.

### S11-6 · blocks · R-0632, R-0633 · `crates/morm/src/pool.rs` (`limits`), `crates/morm/src/conn.rs` (`ConnectOptions::min`, `max`)

**What's wrong.** `morm.toml` and `MORM_POOL_MIN`/`MAX` refuse `min` or `max` below 1 (the shipped file: "a whole number, 1 or more"). `Db::options().min(0)` and `.max(0)` aren't checked, and `limits` turns them into 1 silently (`min.max(1), max.max(1)`), so an explicit value in code is changed without a word.

**Fix.** Refuse 0 from `.min()` and `.max()` with `Error::Config` naming the call, as the file does, when the pool opens; drop the silent `max(1)`. Add a test.

### S11-7 · nit · R-0652 · `crates/morm/src/pool.rs` (`fit`)

R-0652's example line is `morm: pool max 160 lowered to 92 (...)`; the warning sink frozen in step 03 writes `morm: warning: pool max 160 lowered to 92 (...)`. The message itself matches. Step 50's README should quote the line as printed.

### S11-8 · nit · PR body

The checks section says `decisions_by_step.py` exits 1 on 2 gaps; on origin/main (`4380d47`) it now reports 0. "Leftovers" says `contracts.md` is unchanged as if nothing were needed there (S11-3).

## Bearing on the owner's two questions

- **A pool opened when the budget is used up (question 1).** Under (a), each such pool keeps 1 connection over the budget, and there's no limit on how many pools do so: six named pools opened after the default pool takes the whole budget put six connections over it, more than the margin of 5, so other clients on the server get "too many clients". If (a) stays, it may be worth counting those extra connections against the margin and refusing once it's spent. S11-2's key also decides which pools count as "the same server" here.
- **The safety margin (question 2).** Until S11-1 is fixed, connections dropped mid-statement consume the margin silently, so no fixed margin is safe under timeouts. Once it's fixed, the margin covers only what morm can't see, plus whatever question 1's answer lets pools hold over the budget.
