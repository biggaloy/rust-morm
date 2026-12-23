# Step 12, review 3 (a check): PR #23 at `2e69808`

The last review under "Review cap"; after it, only focused checks. Scope: fix round 2's changes since review 2's head, `git diff 255fe02 origin/step-12-hold-pooler` (eight commits, `8c9a66f` to `2e69808`; no merge of main in between). Read on the PR branch: `rules.md`, `steps/12-hold-pooler.md` and its Reads; on `origin/main`: `reviews/step-12-review-2.md`, INDEX's "Step 12's review 2" and "Step 12's review 2 choices", and the PR body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 1, S12-14, for the owner: fix round 2's choice 20. When the listener hears of a loss first, its `ConnectionLost` clears the mark for every other use too, so another task's next query reconnects with no error, and a session advisory lock (or temp table, or `SET`) that task took on the lost session is gone without that task ever being told. Reproduced on 18.6 and 17.11. It would make the library behave wrongly and can lose data (mutual exclusion silently broken), and the README's "the next use returns `ConnectionLost`" misleads code that shares a hold with a listener.
- **Nits:** 1, S12-15, for `plans/backlog.md`: the README says notices are logged "as tokio-postgres logs them", but the log target is now `morm::connect`, not `tokio_postgres::connection`.
- **Review 2's findings:** S12-9, S12-10, S12-11 (a), S12-12, the queue's README line and S12-13 are built as decided; details below. S12-9 holds at every cut-off point I found, apart from what S12-14 is about.
- **Ready to merge?** No, not until the owner decides S12-14: fix it now with a focused check (recommended, option A below), or queue it with a loud README notice. Everything else is ready.

## Review 2's findings, as decided

- **S12-9 (R-1303, R-0697): fixed, cancel-safe.** A loss is recorded in `Held::losses`, a `std::sync::Mutex` (choice 19), in the same poll that finds it, and cleared only by `report()`, in the poll that returns `ConnectionLost`. Every await a use can be cut off at, checked by reading `hold.rs`:
  - `self.inner.lock().await` at the start of `ready()` and `notification()`: nothing taken yet.
  - `reopen()`/`open()` (a reconnect): runs only after `report()` has returned any pending loss; cut off, `Taken` closes the new connection and the hold has none, with no loss outstanding (the earlier one was returned).
  - `rows()`, a statement cut off: the connection stays stored with `in_flight`; the next use finds it closed (`is_closed()`, or the statement's error through `failed()`), then `lost()`.
  - `lost()`'s wait for the socket task: the connection is taken out and the loss recorded (`uses`, plus `listener` when the hold listens) before the wait; a use cut off there leaves both for the next ones.
  - `notification()`'s `rx.lock().await.recv().await`: cancel-safe (an unbounded receiver); reading `Event::Closed` records the loss synchronously, before the loop's next `inner.lock().await`, the window review 2 found.
  - A loss found both ways at once (the listener reads `Closed` while a query is in `lost()`): `record()` keeps the first mark, `recorded` makes the later `Closed` skipped, and each side returns it once. The same race can leave a stale id in `recorded`; ids are unique, so it never skips another connection's `Closed`.
  The two new tests (`a_notification_read_cut_off_while_it_finds_a_loss_still_reports_it_once`, `a_query_cut_off_while_it_finds_a_loss_never_lets_the_next_use_reconnect_silently`) pass on 18.6 and 17.11 and both fail on `255fe02`'s `hold.rs` (run here: "cut after 51.2ms" and "cut after 0ns: Ok(..)"). What remains is not a cut-off window but the choice-20 rule: S12-14.
- **S12-10 (R-1303): fixed.** The README, `notification()`'s doc comment and R-1303 give the safe order: reconnect with any use (`held.listen(channel)`), reload, then read; what arrives between is kept. `a_listener_that_reconnects_then_reloads_then_reads_misses_nothing` reads a `NOTIFY` sent after the reconnect and before the reload. (Under S12-14's option A, that reconnecting `listen()` can return `ConnectionLost` once more; the README line would say so.)
- **S12-11 (a): built.** `drive` logs each `AsyncMessage::Notice` with `log::info!("{}: {}", severity, message)`, the exact format of tokio-postgres 0.7.19's own `Connection` future (`connection.rs` line 351), for pooled and held connections alike. `log` is a direct dependency with its reason in `crates/morm/Cargo.toml` and in `workspace.rs`'s allow list; it was already in `Cargo.lock`, so no new crate. README line. `server_notices_are_logged_at_info_from_pooled_and_held_connections` checks a `RAISE WARNING` from the pool and a `RAISE NOTICE` from a hold. One wording nit: S12-15.
- **S12-12 (R-0698, R-0629): fixed.** `Held::open` ends with `inner.in_flight = taken.in_flight;`; a channel's `LISTEN`, which queues behind the abandoned statement, clears it truthfully. `a_hold_whose_on_connect_abandons_a_statement_never_puts_the_pool_over_max` is probe G as a test (at most 2 backends, the `pg_sleep(3)` cancelled).
- **Queue (a):** stays unbounded; the README now says a hold that listens but never reads keeps every notification until it reads or is released, and R-1303 says "kept until read, also by a hold that never reads".
- **S12-13:** step 11's test polls the backend count until it's 2, with a 2 s deadline, as recommended.

## Choices 19 to 21

- **19 (a plain lock for the losses): sound.** The guard is never held across an await; the compiler would refuse it otherwise, since `Held`'s futures must be `Send` and a `std::sync::MutexGuard` isn't. Taking the hold's async lock is itself an await, so the plain lock is what makes recording synchronous.
- **20 (two marks; `notification()` clears both): not sound.** S12-14.
- **21 (`log` in the test crate): sound;** it's a dev-only crate already in `Cargo.lock`.

## R-1303's change

It says what the code does: kept until read, also by a hold that never reads; `ConnectionLost` once, even if another use reconnected or a call was cut off; then reconnect, reload, read. `manifest.json` carries the new text, and the coverage checker is at 0 problems. It doesn't mention choice 20's effect on other uses; that's part of S12-14.

## Nothing earlier regressed

The diff touches only `hold.rs`'s loss reporting and `open()`'s one flag, `drive`'s notice arm, the README lines, R-1303 and tests. Review 1's S12-1 and S12-2 tests (reconnect cut off part way, a taken connection never pooled) and every other `hold` and `pool` test pass on both servers.

## Checks run

- On `2e69808`: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and the plain form: 1304 requirements, 338 test obligations, 0 problems, both. `check_step_refs.py`: 217 pairs, 0 gaps. `budget.py`: 60 steps, 0 over the cap; step 12 at 20%, step 41 at 99% (177,793 of 180,000). `decisions_by_step.py`: 264 Decisions, 794 bindings, 0 gaps.
- **Merging:** `git merge-tree` of `origin/main` (`eb752d5`) and the PR head is clean (tree `29b39a0`); main's side is plan-only. On that merged tree: coverage 0 problems both forms, step refs 0 gaps, budget 0 over, `decisions_by_step.py` 277 Decisions, 817 bindings, 0 gaps.
- **CI on `2e69808`:** push run 51256684400 and pull request run 51256692825, 26 jobs each, all green, no annotation on any check run (no PgBouncer version skipped).
- **The PR body** is accurate: fix round 2's bullets, choices 19 to 21 (choice 20 says plainly that "a query after that reconnects without an error"), the IDs and the checks. Its claim that both S12-9 tests fail on `255fe02`'s `hold.rs` was confirmed here.
- **Local, offline, on throwaway servers the test harness started under `~/.claude/scratch/s12r3`:** `cargo test -p morm-tests --test hold --test pool` on 18.6 and on 17.11: `hold` 23 passed (25 with my two probes in the same binary), `pool` 22 passed, on each.
- **My probes**, added to a local copy of `tests/tests/hold.rs` at the PR head, never committed and since removed:
  - **H: the listener hears first.** A hold listening on `ch` takes `pg_advisory_lock(7777001)`; `notification()` waits; the backend is terminated. The listener gets `ConnectionLost`. Then the "worker" runs `SELECT pg_advisory_unlock(7777001)` on the same hold: `Ok(false)`, on a new backend, with 0 advisory locks; no error. Same on 18.6 and 17.11.
  - **I: an older listener mark takes a newer loss's mark.** Per round: a loss W found and returned by a query (the listener's mark for W stays pending); a new session X takes an advisory lock; X is ended while `SELECT pg_sleep(0.05)` runs, the statement cut off at delays 0 to 5 ms in 25 µs steps; then the listener reads, then the worker runs `SELECT 1`. Of the cut rounds, the worker's `SELECT 1` succeeded on a new session with no error in 50 of 51 on 18.6 and 46 of 48 on 17.11: X's loss is never returned as itself to anyone; the listener's `ConnectionLost` for W cleared X's `uses` mark.

## Findings

### S12-14 · blocks · owner · choice 20 · R-0697, R-1303 · `crates/morm/src/hold.rs` (`Held::report`, `Held::lost`), README ("Shutdown and held connections")

**What's wrong.** A loss sets two marks, `uses` and `listener`. `report(inner, true)`, which `notification()` calls, takes both, so when the listener returns `ConnectionLost` first, no other use is ever told: the next query (from another task) reconnects with no error. Two ways it happens:
- the listener hears first, which is the usual order for an idle hold, since it's the one waiting (`Event::Closed`, or its own `is_closed()` check and `lost(.., true)`);
- the listener has an older loss's mark pending, and another task's query is cut off in `lost()` for a newer one: `report(true)` returns the older loss and drops the newer `uses` mark with it (`heard.or(uses)` after `uses.take()`).

The pattern R-0688 and the README recommend, one listener task on a hold while other code runs statements on it (R-1303's own test runs a query on the hold while a read waits), is exactly the case. Whatever session state the other task set up on the lost session, a session advisory lock, a temp table, a `SET` outside `on_connect`, is gone, and that task carries on as if it still has it. Choice 20 counts the listener's error as "the next use" (R-0697's words), so the letter holds, but R-0697's purpose, that code relying on the session learns it's gone, doesn't, and nothing in the README warns that a listener's error is the only one.

**Would it** make the library behave wrongly and lose data: a task that took `pg_advisory_lock` to guard a job keeps running it after the lock silently went, so another process can take the lock and run the same job. It misleads the user too, since the README says the next use returns `ConnectionLost`.

**Evidence.** Probes H and I above, on 18.6 and 17.11.

**Options for the owner.**
- **(A) Each kind of use is told once.** `notification()` takes only the `listener` mark (or `uses` when no `listener` mark is set, for a hold that doesn't listen); `uses` is cleared only by a statement use (`run`, `listen`). A hold used only to listen then gets one more `ConnectionLost` from the use that reconnects (the README's `held.listen(channel)`), and calls it again; the README line says so. In `report()`, take `uses` only when it's the mark being returned. Small and leaves no silent path.
- **(B) As (A), but a listener's error also clears `uses` when the lost session never ran a statement other than `on_connect`'s and `LISTEN`.** A per-connection flag set by `Conn::run`. Listener-only holds keep today's README order unchanged; any hold that ran a statement keeps the mark for the next statement use. One more rule to explain, and it errs only towards an extra `ConnectionLost`.
- **(C) Keep choice 20, with a loud README notice:** on a hold shared by a listener and other tasks, the listener's `ConnectionLost` may be the only one, so keep session advisory locks, temp tables and `SET`s on a hold no listener reads, or check the backend pid. Gives up R-0697's guarantee for shared holds.

**Recommendation:** (A): one rule, every task that uses the hold learns of the loss, and the cost is one extra `ConnectionLost` on a listener-only hold's reconnect, which the README already tells it to make. Test: probes H and I as tests (the worker's next statement is `ConnectionLost`, then a new session), and the listener-only path (`notification()` `ConnectionLost`, `listen()` `ConnectionLost` once, then `Ok` and the reload-then-read order still misses nothing). R-1303 or R-0697 gets one clause: every use is told, the listener once and other uses once.

### S12-15 · nit · README ("Shutdown and held connections"), `crates/morm/Cargo.toml`

**What's wrong.** "go to the `log` crate at `info`, ..., as tokio-postgres logs them": the level and format match, but the record's target is now `morm::connect`, where tokio-postgres used `tokio_postgres::connection`. An app that enabled notices with a target filter such as `RUST_LOG=tokio_postgres=info` no longer sees them.

**Fix.** Name the target in the README line ("with the target `morm::connect`"), or log with `target: "morm::notice"` and name that. Backlog, or fold into S12-14's focused fix.
