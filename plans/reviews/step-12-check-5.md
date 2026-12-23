# Step 12, focused check 5: PR #23 fix 4 at `cac4497`

A focused check under "Review cap": only what fix round 4 changed, `git diff 41b2551 origin/step-12-hold-pooler` (three commits: `hold.rs`'s `By` and `report()`, `listen()`'s and `notification()`'s doc comments, the README line, R-1303 and `manifest.json`, one new test and one changed one). Read on `origin/main`: `reviews/step-12-check-4.md`, INDEX Decisions "Step 12's check 4 choice", `briefs/step-12-fix-4.md`; R-1303 on the branch; the PR body's "Fix round 4". `plans/models/` wasn't read or run.

## Summary

- **Blocks:** none.
- **Nits:** none.
- **S12-16 (a) is built as decided.** `listen()` (`By::Listen`) takes neither mark in `report()`, and when it finds a loss itself, `lost()` records it for the statements and, on a listening hold, the listener, then returns that loss without taking either mark. Probes H, I and J pass on 18.6 and 17.11, and J and the changed listen-only test both fail on `41b2551`'s `hold.rs`. Four more probes of my own, covering other orders, also pass on both servers (below).
- **Ready to merge?** Yes. Checks at 0 problems on the head and on its merge with `origin/main`, CI green on both runs, and GitHub reports the PR `MERGEABLE`/`CLEAN`.

## S12-16 (a): each order checked

There are three call sites: `ready(By::Statement)`/`failed(.., By::Statement)` for every statement (`Conn::run`, the only other entry point), `ready(By::Listen)`/`failed(.., By::Listen)` for `listen()`, and `notification()`'s own `By::Listener` path. `record()` is unchanged. I read the code against each order:

- **The listener hears first, then reconnects with `listen()` (the README's order).** `notification()` records both marks (from `Event::Closed`, or `lost(.., Listener)`) and takes the listener's. If the old connection is still stored, the `known` check takes it out, since its id is on the `uses` mark. `listen()` takes nothing and reopens. Its `LISTEN` runs on the new session. The worker's next statement takes `uses` and gets `ConnectionLost`, and the new connection stays because its id isn't on the mark. Probe J: 10 of 10 rounds on each server.
- **`listen()` finds the loss itself while the listener isn't waiting** (`is_closed()` in `ready`, or `LISTEN`'s error through `failed`). `lost(.., Listen)` records both marks and returns `ConnectionLost` with neither mark taken. The next `listen()` reconnects, the worker's statement gets `ConnectionLost`, and `notification()` gets `ConnectionLost` once, then reads. Probe P1: 10 of 10 on each server. This is choice 23 at work.
- **The listener and a `listen()` from another task race on the same loss.** Every round, the worker was told. Probe P2: 30 rounds with delays from 0 to 8.7 ms.
- **The reconnecting `listen()` is cut off part way** (a timeout dropping it in `reopen()` or `LISTEN`). The marks are untouched, because `listen()` never clears any. A cut-off `reopen()` leaves the hold with no connection, which R-0699's existing rule covers. A completed `listen()` then reconnects, a notification sent after it is read, and the worker's next statement is `ConnectionLost`. Probe P3: 30 rounds, 25 cut on 18.6 and 20 on 17.11.
- **The worker hears first and takes its lock again on the new session, then the listener reconnects.** The listener's mark names the old connection and `uses` is empty, so `known` is false. `listen()` keeps the worker's new session and its lock. Probe P4: the same pid and 1 advisory lock after `listen()`, 10 of 10 rounds on each server.
- **An older `uses` mark left by a listen-only hold.** A pending `uses` mark means no statement has run since that loss, because every statement first takes the mark. Returning the older mark therefore still tells the first statement that could have relied on session state. The cost is one extra `ConnectionLost` for a statement on a hold that only listened before, which check 4's option (a) accepted.
- **Connections never stored and cut-offs while recording:** not touched by fix 4. Marks are still recorded before every await.

In every order I could find, a listener following the README's order never takes a worker's `ConnectionLost`. The worker's next statement after an unreported loss returns `ConnectionLost`, and a held advisory lock or other session state is never lost silently.

### No notification missed; no extra `ConnectionLost` on a listen-only hold

- The changed `a_listener_that_reconnects_then_reloads_then_reads_misses_nothing` passes on both servers. `listen()` succeeds at once, a notification sent before the reload is read, and the hold's first statement afterwards is `ConnectionLost` once. Without the fix, its `listen()` unwrap fails on the extra `ConnectionLost`.
- Every round of P1 to P4 reads the notification sent after the reconnect.
- When `listen()` finds the loss itself, `notification()` still returns `ConnectionLost` for it, so the listener runs the order again. That is correct, since notifications sent meanwhile are lost, and nothing is missed.
- Probe P5: a listen-only hold that runs its reload on the hold itself gets that statement's `ConnectionLost` from the reload. The README covers this ("whichever runs next also returns `ConnectionLost` once"). Running the reload again, or the whole order, misses nothing. No finding.

## Choices 23 and 24

- **23** (`listen()` leaves the listener's mark too): sound and needed. Without it, a loss found by `listen()` while the listener isn't waiting would never reach `notification()`, and the notifications sent before the reconnect would be lost without a word. P1 shows the listener is told.
- **24** (any use takes out a stored connection whose loss is on either mark): sound. A mark names a connection by its `Watch` id and is only recorded for a lost connection, so a connection that matches is gone. Taking it out lets `listen()` reopen instead of sending `LISTEN` to a dead socket. For statements and `notification()` it only adds a connection that is known to be lost. P4 shows a live new connection is never taken out.

## R-1303, the README and the doc comments

- **R-1303** says statement uses are told separately, even when the listener heard first, and that the listener reconnects with `held.listen()`, "which never takes the statement uses' report and returns `ConnectionLost` only for a loss it finds itself, repeated until it succeeds". That matches the code read literally and probes J and P1. `manifest.json` carries the same text, and coverage is at 0 problems. R-0697's and R-0699's words still hold.
- **The README** says `listen()` "never takes the other tasks' `ConnectionLost` from them (it returns `ConnectionLost` only if the new connection is lost too: call it again)". That is accurate in the order it describes: once `notification()` has returned the loss, that loss is recorded, so `listen()` can only report a later one. The removed "returns `ConnectionLost` once more" sentence is gone, and the code no longer does that.
- **The doc comments** on `listen()`, `notification()`, `Losses::uses`, `lost()`, `report()` and `By` match the code.

## Probes and tests run

P1 to P5 were added to a local copy of `tests/tests/hold.rs` at `cac4497` and run with the harness's throwaway servers (`TMPDIR` under `~/.claude/scratch/s12c5`). They were never committed and have since been removed.

- `cargo test --offline -p morm-tests --test hold --test pool` on 18.6 (`MORM_TEST_PG_MAJOR=18`) and on 17.11 (`MORM_TEST_PG_BIN=/opt/pgsql-17/bin`, `MORM_TEST_PG_MAJOR=17`): `hold` passed 31 (the PR's 26 plus P1 to P5) and `pool` passed 22, on each server.
- H (`a_worker_s_next_use_after_the_listener_heard_of_a_loss_returns_connection_lost`), I (`a_listener_told_of_an_older_loss_never_clears_a_newer_loss_for_other_uses`) and J (`a_listener_reconnecting_with_listen_never_takes_a_worker_s_connection_lost`) all pass on both servers.
- With `41b2551`'s `hold.rs` swapped in, on 18.6, J and the changed listen-only test both fail at `held.listen(..).unwrap()` with `ConnectionLost`.

## Checks run

- **On `cac4497`:** `check_coverage.py --step 12 --code crates tests benches fuzz .github` and the plain form both report 1304 requirements, 338 test obligations, 0 problems. `check_step_refs.py`: 217 pairs, 0 gaps. `budget.py`: 60 steps, 0 over the cap (step 12 at 20%). `decisions_by_step.py`: 264 Decisions, 794 bindings, 0 gaps.
- **Merging:** `git merge-tree --write-tree origin/main origin/step-12-hold-pooler` is clean (tree `c5de01a`). On that tree, coverage is at 0 problems in both forms, step refs 0 gaps, budget 0 over, and `decisions_by_step.py` 295 Decisions, 842 bindings, 0 gaps. GitHub reports PR #23 `MERGEABLE`, `CLEAN`.
- **CI on `cac4497`:** push run 51293415048 and pull request run 51293424297, 26 jobs each, all successful.
- **The PR body's "Fix round 4"** is accurate: S12-16 as built, the test and the changed test, choice 22 corrected in place for S12-17, R-1303 the only changed ID, `contracts.md` unchanged, and the local count of 26 `hold` tests.
