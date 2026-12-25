# Step 14, review 3 (the last): PR #35 at `c96e170`

Review 3 under "Review cap", focused on fix rounds 2 and 2b. Scope: `git diff fbb27ed origin/step-14-statements` without what the merge of main (`6ff5259`) brought in, so in effect `git diff 6ff5259 c96e170` (20 files, +527 −108). Read on `origin/main`: `plans/reviews/step-14-review-2.md`, INDEX Decisions "Step 14's review 2" to "Step 14's fix round 2b", `plans/briefs/step-14-fix-2.md` and `-fix-2b.md`. Read on the PR: its body's fix round 2 section and choices 30 to 33, the changed R-0981, T-0311, T-0300 and R-1238, and R-0543 (step 29). I didn't read or run `plans/models/`, and started no subagents.

## Summary

- **Blocks:** 2 (S14-22, S14-23). Neither loses data. Both make the library behave wrongly in a narrow case, and S14-23's warning also misleads.
  - **S14-22:** a replacement in the old connection's slot opens its new connection without waiting for the old one's server process to end. So with the budget full the process briefly holds one connection past its budget, and under a role or server connection limit the open is refused with `53300` and retried. T-0311's "five connection attempts" and the budget-full order test then depend on which process wins a race. That race explains round 2's role-limit failure just as well as the epoch does, and widening the epoch doesn't touch it. Shown on Postgres 18.6.
  - **S14-23 (owner question):** with S14-17 (a), a pool started while another pool's extra is open, with nothing else left in the budget, is marked as the one pool that keeps a connection over the budget, for its whole life. Its warning then says so even after the extra is given back. A later pool that would have opened with that warning is refused with `Error::Config`. Shown by a unit probe.
- **Nits:** 1 (S14-24), for `plans/backlog.md`.
- **Is PR #35 ready to merge?** No. Under "Review cap" (5), both blockers go to the owner: fix now with a focused check, or queue with a loud README notice. S14-23 needs a choice first. My recommendation is to fix both now: each is small, and S14-22 is behind a test that can fail CI.
- **The rest is right.** S14-16, S14-17 (a) and S14-18 are built as decided (S14-23 is a corner S14-17's decision didn't cover). The guard can't return an extra twice or leak one at any point where the call can be dropped. Round 2b's scratch drop ends only sessions on the run's own database that `FORCE` would have ended anyway, and its test proves the fix on 15 to 18. Choices 30 to 33 are sound. R-0981, T-0300 and R-1238 say what the code does, apart from S14-22 and S14-23. Every checker is clean, CI is green on both runs, and the PR merges cleanly with origin/main.

## Checks run

- **Checkers on `c96e170`:**
  - `check_coverage.py --step 14 --code crates tests benches fuzz .github` and the plain form: 1314 requirements, 348 test obligations, 0 problems each.
  - `check_step_refs.py`: 228 pairs (113 read, 115 explained), 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap. Step 14 is at 174,562 (97%) and step 41 at 173,581 (96%), matching the PR body.
  - `decisions_by_step.py`: 449 Decisions, 1186 bindings, 0 gaps, with its file unchanged.
- **Merges:**
  - `git merge-tree` merges PR #35 with origin/main at `19c3bca` cleanly. Main's only changes since are under `plans/`.
  - On that tree: both coverage forms at 0 problems. `check_step_refs.py` has 0 gaps. `budget.py` is 0 over, with the same step 14 and 41 figures. `decisions_by_step.py` gives 453 Decisions, 1194 bindings, 0 gaps, with the merged file matching what it writes.
  - For the coordinator: that merged tree, merged in turn with step 31's PR #39 at `d597519`, conflicts in `plans/plan-approved/coverage.md` and `tools/manifest.json`. That is PR #39's to resolve after #35 lands. Its `crates/morm-migrate/src/scratch.rs` change, two test fields, merges cleanly with round 2b's.
- **CI on `c96e170`:** green on both runs, push 51838384924 and pull_request 51838390502, all 26 jobs each. In each of the 16 integration jobs (15 to 18, TCP and socket, both runs), `a_role_that_may_not_end_autovacuum_still_drops_its_database` passed twice, once per feature set of the migration suite, each time after over 60 s of waiting for autovacuum. `under_a_role_connection_limit_each_epoch_tries_the_extra_once_then_opens_in_the_slot` passed in every job. Round 2's role-limit failure is in push run 51820247296 (`c52f239`), job `integration (pg 16, unix)`: `left: (2, 6)`, `right: (1, 5)`.
- **Throwaway servers**, in this worktree's scratch with sockets under `~/.claude/scratch/s14r3`: Postgres 18.6 (Manjaro's package) and 17.11 (`/opt/pgsql-17`), with `log_connections` on as the tests set it. Every probe was appended to the PR's files in this worktree, run, then reverted. None was committed.
  - **P1, the role-limit case as it is**, with a hand-added print at each replacement and at each refused in-slot open. 3 runs, then 8 more under 16 busy-loop processes on 12 cores. All passed. The four replacements were decided 0.4 s apart, the fourth about 1.2 s after the first, so the old 2 s epoch had 0.8 s to spare and the new 5 s has 3.8 s. No in-slot open was refused.
  - **P2, the role-limit case with slow-exiting old processes** (S14-22). The same scene, but each of the four connections first creates 800 temporary tables, which its server process drops as it exits. Result: `stale_replacements` 4 and `(refused, authorized) = (21, 25)` where T-0311 says `(1, 5)`. Each in-slot open was refused with `53300` up to five times (retried after 10, 20, 40, 80 and 160 ms) while the old process exited.
  - **P3, the budget-full slot rule with a slow-exiting old process** (S14-22). This is `at_max_a_replacement_is_..._in_the_slot_once_it_is_full`'s `slot_full` case, with `log_disconnections` on, after the one connection creates 800 temporary tables. In 3 runs out of 3, the new connection's `connection authorized` line came before the old one's `disconnection` line. The process held 2 connections where its budget is 1.
  - **P4, `fit` with an extra open** (S14-23), a unit probe beside `a_pool_started_during_another_pools_replacement_counts_its_extra_as_used`. The server has a budget of 3. A pool A gets `max = 2`; B and C each ask for 1.
    - With no extra open, B gets 1 and C keeps 1 over the budget, with the warning.
    - With A's extra open while B starts, B gets 1 and the warning "pool `b` keeps 1 connection over the connection budget (... 3 used by other pools in this process, 1 of them a replacement's momentary extra open now) ... a further pool opened here on this server is refused".
    - Once A's extra is given back, C is refused: `Error::Config` "pool `c` can't open: ... and pool `b` already keeps 1 connection over it".
  - **P5, `DROP DATABASE` as a `CREATEDB` owner** with another role's session on the database, on 18.6:
    - Without `FORCE`, it fails after 5.03 s with `55006` "database ... is being accessed by other users", DETAIL "There is 1 other session using the database." It doesn't name the session.
    - With `FORCE`, it fails at once with `42501` "permission denied to terminate process".
  - **Round 2b's test** on 18.6 and 17.11: passes, in 11.1 s and 11.8 s.

## Review 2's findings, as decided

- **S14-16, fixed.**
  - **How it works.** `replacement` takes the process's budget as an owned `ExtraBudget`, inside the machine's step and only when the pool's bit and the epoch allow an extra. So `Replacement::Extra` always comes with a budget, which the `expect` relies on rightly. `ExtraHeld` holds it from before the first `.await`, the test pause, through the open. On the normal path, `replaced` moves the budget into `replaced_giving`'s closure and drops it under the machine's lock. If the future is dropped first, `Drop` runs `extra_dropped`, which clears the bit and drops the budget under that lock.
  - **No double return.** The budget is an `Option` taken once, so the two paths are exclusive. Each `ExtraBudget` exists only after a successful increment, and its `Drop` is the only decrement besides the test hooks. `give_extra` saturates and finds the pool by its unique id, so the count can't go negative or land on another pool. A pool's `Share` can't drop while one of its calls holds an extra, since the call borrows the pool.
  - **No leak.** Between `replacement` and building `ExtraHeld` there's no `.await`, so a drop can't land there.
  - **Lock order.** It's the machine, then `SHARES`, everywhere, so nothing can deadlock: `fit` and `Share::drop` take only `SHARES`.
  - **Tests.** `extra_dropped` neither suspends the epoch nor ends its extras, as recommended. The unit case and the `stale.rs` case (a timeout during the hidden pause, then the other pool's room and this pool's next extra) prove it.
- **S14-17 (a), fixed as decided:** `fit` adds every open extra on the server to the used part, and its warning says how many. The unit case shows a pool started during another's open gets one less. The decision didn't cover what happens when that leaves nothing in the budget: S14-23.
- **S14-18, fixed.** Through 1.20.1, 1.22 and 1.26.1, `morm_berlin` now has `standard_conforming_strings = off`. Before morm's runs, three plain clients each `SET` it off on a server session; with `server_round_robin = 1` these spread over the 3 server sessions. Every morm run reports `on`. Through 1.26.1's drops-timezone instance, `pooler_timezone.rs` gets R-1221's `Error::Config` for `morm_nonstandard`, naming the setting and both fixes. R-1238's list of instances is unchanged, and `repo_policy.rs` checks the new `ignore_startup_parameters`. Choice 32 holds: morm checks the zone first, so `morm_berlin` through that instance still gets the `TimeZone` refusal, which CI shows.
- **S14-19 to S14-21, fixed:** the records and `loom.rs`'s notes now say what review 2 asked.

## Round 2b: the scratch drop (`crates/morm-migrate/src/scratch.rs`)

- **It can't end a session on another database, or one that belongs to another live run.**
  - `drop_database` has two callers, `Guard::drop_now` and `Guard`'s `Drop`, and both pass the run's own database name. That name is made unique per run from the server's clock and 8 hex digits. `sweep` doesn't call it: it drops only databases with no session and never terminates anything.
  - The query is limited to `datname` = that name, so no session elsewhere is touched. Another live run never has a session on this run's database.
  - On that database it ends only the sessions of non-superuser roles whose privileges the caller has. That's a subset of what `WITH (FORCE)` itself would end, which is what step 29 already did. The `JOIN pg_roles` leaves out the autovacuum worker, whose process has no role, and the plain drop then ends it.
  - The fallback runs only on `42501`. A role that doesn't own the database also gets `42501`, but these databases are always the role's own.
- **The 5 s wait is right.** Without `FORCE`, `dropdb` waits for other sessions up to 50 times 100 ms (P5: 5.03 s), and sends each pass's autovacuum workers SIGTERM. Ended sessions that are still exiting are covered by the same wait.
- **The error doesn't name the session (S14-24).** A session that remains fails the drop with `55006` and a count (P5), and `Scratch::finish` reports that as `ScratchLeft`, naming the database. That's right for the user. But the function's comment, the PR body and the INDEX record say it names the session.
- **The test proves it on 15 to 18.** It waits for a real autovacuum worker, asserts `WITH (FORCE)` alone is refused with `42501` while the worker is there, so it fails on the old code, then drops the database. It passed in all 16 integration jobs, twice each, and locally on 17.11 and 18.6. The table's settings keep the worker busy for far longer than the test needs.
- **R-0543 needn't change.** It requires that each temporary database is dropped, and this makes that true where it wasn't; how is code detail. The README's "a drop the server refused can leave one" still covers a session of another role that remains.

## The role-limit test's wider epoch (`63f320b`)

On its own the change is sound and proves what T-0311 asks. The four failures still fall inside one epoch (P1: within about 1.2 s of 5 s). The wait after the epoch grows to match (5.1 s), so "once the epoch has ended, the next replacement tries beside its old connection first again" is still proved. It hides no bug in the epoch.

But round 2's evidence doesn't show the epoch was the cause. `(2, 6)` against `(1, 5)` is one more refused and one more authorized attempt. A fourth replacement in a new epoch gives exactly that. So does one in-slot open refused with `53300` while the old process is still exiting, then retried, which P2 shows the library does. The second is S14-22, and a longer epoch doesn't touch it.

## Choices 30 to 33

All sound. 30 is the guard's design checked above. 31's hidden pause costs one `OnceLock::get` per replacement and runs on 15 to 18. 32 is right by the check order. 33's lock around `MORM_CONFIG` is right for the binary's two tests.

## Findings

### S14-22 · blocks · R-0981 (the replacement in its slot), R-0650, T-0311 · `crates/morm/src/exec.rs` (`replace`, `Replacement::InSlot`), `crates/morm/src/pool.rs` (`Manager::open_slot`)

**What's wrong.** R-0981 says that when the extra can't be used, morm "closes the old connection first and opens the new one in its slot, and in its place in the budget". `replace` drops the old client and calls `open_slot(true)` at once. Dropping the client only tells its connection task to send `Terminate`. The old server process then has to exit, and it counts against `max_connections`, the role's `CONNECTION LIMIT` and the process's budget until it leaves the server's process array. The new connection is often authorized before that. Two cases:

- **Budget full:** the process holds `max + 1` connections on the server for the length of the old process's exit, which is what the in-slot rule exists to prevent. R-0650 counts a connection "until it has closed".
- **Role or server limit:** the new open is refused with `53300` and retried with the pool's backoff, each refusal a `FATAL` line in the server's log.

The call still succeeds either way.

**Evidence.**

- P2: `(21, 25)` attempts instead of T-0311's `(1, 5)`, with in-slot opens refused up to five times each.
- P3: the new connection authorized before the old one's `disconnection`, 3 runs out of 3.
- P1: with fast-exiting processes neither shows locally. CI's `(2, 6)` on pg 16 is what one such refusal gives.

**Effect.**

- **Behaves wrongly:** briefly one connection past the budget, which can cost another client a `53300` on a full server, plus refused attempts and backoff under a limit.
- **Tests:** T-0311's "five connection attempts" and the budget-full order assertion both rest on a race, so either can fail CI on a slow runner.
- No wrong rows, no data loss, nothing misleading.

**Recommended fix.** Before the in-slot open, wait until the server has closed the old connection, bounded by the pool's `wait_timeout`, then open.

- **Why the socket's close is the signal.** A backend's socket is closed by `socket_close`, an `on_proc_exit` callback. `proc_exit` runs those after `shmem_exit`, which has already taken the process out of the process array (`ProcKill`, `RemoveProcFromArray`). `log_disconnections`, registered later, runs before it. So the socket's end-of-file means the process no longer counts anywhere, and its `disconnection` line is already in the log. This comes from Postgres's `ipc.c`, `pqcomm.c` and `proc.c`; the fix's test should confirm it.
- **What to wait on.** tokio-postgres's connection task finishes after sending `Terminate` and shutting down its write side, not at the server's end-of-file. So morm has to keep reading the old socket to end-of-file (for example in its own connection task, or a watch on it, which `Slot` already holds as `watch`) and wait for that.
- **What R-0981 should say.** Its "closes the old connection first" should read: waits for the server to end it first. If the wait times out, open anyway, as now.
- **Tests.** Add P2 and P3 as tests: each old connection holding a few hundred temporary tables. Assert `(1, 5)` and the order on 15 to 18.

### S14-23 · blocks (owner question) · R-0981 ("a pool opened meanwhile counts it as used"), R-0650, R-0652 · `crates/morm/src/pool.rs` (`fit`)

**What's wrong.** With S14-17 (a), `fit` counts open extras as used. When that leaves nothing for a new pool, `left == 0`, and `fit` does what it does for a budget its pools' `max` values fill: the pool keeps 1 connection, and is marked as the one pool on the server that keeps 1 over. The mark lasts the pool's lifetime, but the extra that caused it is given back within one open. Afterwards:

- The pool's warning, "keeps 1 connection over the connection budget ... a further pool opened here on this server is refused", stays logged although the pools' `max` values now fit the budget exactly.
- The next pool that finds the budget used up is refused with `Error::Config`, naming the first pool as the one already over. Had the first pool started a moment later, it would have got its 1 without the mark, and this one would have opened, keeping 1 over with the warning.

So whether a pool opens or is refused depends on whether another pool's replacement was opening at the time. Lowering a `max` can't fix this corner, since a pool can't go below 1. In P4's terms, A's 2, its extra and B's 1 are 4 of 3 either way while the extra is open.

**Evidence.** P4.

**Effect.** It behaves wrongly, refusing a pool's start by timing, and misleads: the first pool's warning claims it holds the budget's one overrun, and the refusal says the same. It only happens when pools start while another pool's replacement opens, with the budget otherwise full. No wrong rows, no data loss.

**Options, for the owner:**

- **(a) The mark and the refusal go by the pools' `max` values only.** Open extras still lower a `max` as S14-17 (a) says, but a pool left at 0 only because of an open extra keeps 1 unmarked. Its warning says the budget is passed by one until that extra is given back. The process is then one over for at most one connection open in this corner, and R-0981 says so.
- **(b) A pool whose start would find the budget used up only because of open extras waits for them to be given back** (at most one connection open, bounded by the pool's `wait_timeout`), then runs `fit`. The budget always holds, and a pool's mark and `max` don't depend on timing. The cost: such a start can be slower by one open, and `fit` needs a wait outside the `SHARES` lock.
- **(c) Leave it,** with a loud README notice under the budget that a pool started during another pool's replacement may be marked as over, and a later pool refused.

**Recommendation:** (b). It keeps what S14-17 (a) was chosen for, that the budget then always holds, in the one corner where lowering can't. The wait is rare and short. Either way, R-0981's sentence should name the case, and a unit test like P4 should check it.

### S14-24 · nit · `crates/morm-migrate/src/scratch.rs` (`drop_database`'s comment), PR body (round 2b), INDEX "Step 14's fix round 2b"

All three say a session the drop can't end fails it "naming it" (INDEX: "naming any session it can't end"). Postgres's `55006` gives only a count (P5), and morm adds nothing. The PR body also says it ends "the role's own sessions". It ends the sessions of every non-superuser role whose privileges the role has, its own included. The code's behaviour is right, so only the words need changing.

## What I couldn't run

- Postgres 15 and 16 locally. Round 2b's test and the role-limit test rest on CI's green runs there. P2 and P3 ran only on 18.6.
- PgBouncer locally. S14-18's tests rest on CI's pooler jobs, which are green on both runs. I read the configs and tests, and review 2's P3 already showed the behaviour on 1.20.1 and 1.26.1.
- I didn't reproduce CI's slow runner, so which of the two causes gave round 2's `(2, 6)` isn't known. S14-22 stands either way: P2 and P3 show the race.
- S14-22's claim that the socket closes only after the process leaves the process array comes from Postgres's source, not a run. The recommended fix's test would show it.
