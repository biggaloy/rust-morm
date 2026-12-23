# Step 12, focused check 4: PR #23 fix 3 at `41b2551`

A focused check under "Review cap": only what fix round 3 changed, `git diff 2e69808 origin/step-12-hold-pooler` (three commits: `hold.rs`'s `report()` and doc comments, the README line, R-1303 and `manifest.json`, two new tests and two changed ones). Read on `origin/main`: `reviews/step-12-review-3.md`, INDEX Decisions "Step 12's review 3 choice", `briefs/step-12-fix-3.md`; R-1303 on the branch; the PR body's "Fix round 3". `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 1, S12-16, for the owner. The README's own recovery order breaks S12-14 (a) on a hold shared with a worker: when the listener hears first and then reconnects with `held.listen(channel)`, as the README tells it to, that `listen()` is "the hold's first other use since the loss", so it takes the other uses' mark (its extra `ConnectionLost`), and the worker's next statement runs on a new session with no error. A session advisory lock is lost silently. Reproduced 10 of 10 rounds on 18.6 and on 17.11. It would make the library behave wrongly, lose data (mutual exclusion silently broken) and mislead a user (the README says such a task "learns its advisory locks ... went with the session, even when the listener heard first").
- **Nits:** 1, S12-17, for `plans/backlog.md`: choice 22 in the PR body says a hold not listening at the loss gets no `ConnectionLost` from `notification()`; when `notification()` finds the loss itself, it does return one (the other uses are still told, so nothing is lost).
- **S12-14 (a), as far as the code goes:** `report()` clears only its own kind of mark, so probes H and I are fixed: the listener's `ConnectionLost` never stands in for a statement use's, and a listener told of an older loss never clears a newer loss's mark. Rerun as tests, both pass on 18.6 and 17.11. What remains is that `listen()` counts as an "other use": S12-16.
- **Ready to merge?** No, not until the owner decides S12-16. Everything else is ready: checks at 0 problems, CI green on both runs, merges cleanly with `origin/main`.

## S12-14 (a): each order checked

`report(inner, listener)` now takes `losses.listener` for `notification()` and `losses.uses` for every other use (`hold.rs` 531-546); `record()` is unchanged (sets each mark only when it's empty; the listener's only when the hold listens). Read against every order a loss can be heard in:

- **The listener hears first** (`Event::Closed`, or its own `is_closed()` and `lost(.., true)`): both marks set; the listener takes `listener`; `uses` stays for the next statement use, which returns `ConnectionLost` and only then reconnects (`ready()` reports before `reopen()`). If the listener reconnects first by calling `notification()` again, `uses` still stays: probe M (below) passes.
- **A statement use hears first** (`is_closed()` in `ready()`, or the statement's error through `failed()`): `lost(.., false)` records both, returns `uses`; the listener returns `listener` later. Unchanged from review 3.
- **An older mark covers a newer loss:** a pending `uses` mark can only be older than the session the next statement use relied on if no statement use ran since, so returning the older one still tells that use, which had no state on the newer session. Same for `listener`. A connection matching the mark is taken out; one that doesn't (opened by the listener's reconnect) stays and is used after the `ConnectionLost`.
- **Both at once** (the listener reads `Closed` while a statement use is in `lost()`): each side takes its own mark once; a stale id may stay in `recorded`, as review 3 found, harmless.
- **Cut off anywhere:** marks are recorded before every await (`lost()` before its wait, `Event::Closed` synchronously), as review 3 confirmed; fix 3 doesn't touch recording.
- **Connections never stored** (a reconnect or `on_connect` that fails or is cut off): `Watch::ended` sends `Event::Closed` only for an adopted connection, so these never set a mark. Checked in `connect.rs`.

So within statement uses and `notification()`, every other use's next call after an unreported loss returns `ConnectionLost`, and the listener never clears another's mark. The exception is `listen()`, which is a statement use by this rule but is what the listener itself calls to reconnect: S12-16.

## Choice 22

Sound in effect and loses nothing: on a hold that listened to nothing when the loss was found by another use, only `uses` is set, so `notification()` reconnects and waits (probe K2: it waits, and the hold is on a new session), and the next statement use is told. But the PR body's description is incomplete: when `notification()` finds the loss itself (the stored connection `is_closed()` at its loop start, or an unrecorded `Event::Closed` while it waits), it returns `ConnectionLost` (from `lost()`'s `unwrap_or_else(|| lost.error())`, or `record(.., true)` setting the listener's mark), and the next statement use is still told (probe K: `notification()` `ConnectionLost`, then the worker's `pg_advisory_unlock` `ConnectionLost`). That only errs towards an extra error: S12-17, a records nit.

## R-1303's clause and the README line

- R-1303: "the hold's other uses are told separately, so the next of them returns `ConnectionLost` once too, even when the listener heard first, and a listener told of an older loss never clears a newer one's" is what the code does, read literally, since the listener's own reconnecting `listen()` is one of "the next of them". "Repeated past that use's own `ConnectionLost`" matches the code. `manifest.json` carries the new text; the coverage checker is at 0 problems.
- README and `notification()`'s doc comment: "so a task sharing the hold with the listener learns its advisory locks, temp tables and `SET`s went with the session, even when the listener heard first" is not what the code does when the listener follows the next sentence's recovery order on such a hold: S12-16. The listen-only part ("on a hold used only to listen, that call returns `ConnectionLost` once more ... call it again") is accurate.

## Probes

Added to a local copy of `tests/tests/hold.rs` at `41b2551`, run with the harness's throwaway servers under `~/.claude/scratch/s12c4`, never committed, since removed.

- **H and I** (fix 3's tests `a_worker_s_next_use_after_the_listener_heard_of_a_loss_returns_connection_lost`, `a_listener_told_of_an_older_loss_never_clears_a_newer_loss_for_other_uses`): pass on 18.6 and 17.11.
- **J: the README's recovery order on a shared hold.** A hold listening on `ch` takes `pg_advisory_lock(7012016)` (the worker's); the listener waits in `notification()`; the backend is terminated; the listener gets `ConnectionLost`; it then reconnects as the README says, `held.listen("ch")` twice: `Err(ConnectionLost)`, then `Ok(())`. Then the worker runs `SELECT pg_advisory_unlock(7012016)`: `Ok(false)` on a new session, no error, in 10 of 10 rounds on 18.6 and 10 of 10 on 17.11.
- **K: a hold not listening, `notification()` finds the loss itself.** Lock taken, backend terminated, `notification()` called: `Err(ConnectionLost)`; then the worker's unlock: `Err(ConnectionLost)`. Same on both servers.
- **K2: a hold not listening, the loss returned by a statement first.** `notification()` waits (timed out after 500 ms) and the hold is on a new session. Same on both.
- **M: the listener hears first, then calls `notification()` again** (which reconnects by itself), then the worker runs: the worker's unlock is `ConnectionLost`, then the session has 0 advisory locks, 10 of 10 rounds on both.

## Findings

### S12-16 · blocks · owner · S12-14 (a) · R-1303, R-0697, R-0699 · `crates/morm/src/hold.rs` (`Held::listen`, `Held::report`), README ("Shutdown and held connections"), `notification()`'s doc comment

**What's wrong.** S12-14 (a) splits the marks by kind of use, with `listen()` on the statement side: it reports and clears `uses`. But `listen()` is the call the README, `notification()`'s doc and R-1303 tell the listener to make to reconnect after its `ConnectionLost`, before reloading. On a hold the listener shares with a worker task, which is the case S12-14 was about, the listener's reconnect now takes the worker's report: the first `listen()` returns `ConnectionLost` (the README tells it to expect that and call again), the second reconnects, and the worker's next statement runs on the new session with no error. The same happens if the listener reconnects with any other statement, which the README allows ("with any use of the hold"). Calling `notification()` again instead keeps the worker's mark (probe M), but it reconnects and then waits, so the README's reconnect, reload, read order can't be followed with it.

**Would it** make the library behave wrongly and lose data: the worker that took `pg_advisory_lock` keeps running its job after the lock went, so another process can take it and run the same job; temp tables and `SET`s are gone the same way. It misleads the user: the README promises the worker "learns its advisory locks ... went with the session, even when the listener heard first", and the very next sentence gives the order that breaks that.

**Evidence.** Probe J above: 10 of 10 rounds on 18.6 and on 17.11, the worker's `pg_advisory_unlock` returns `Ok(false)` on a new backend.

**Options for the owner.**
- **(a) `listen()` is the listener's: it never reports or clears the other uses' mark.** `LISTEN`'s only session state is the channel list, which the hold subscribes again by itself (R-0699), so no task loses anything when `listen()` reconnects silently. `listen()` reports neither mark before reconnecting; a loss `listen()` itself finds is recorded as now and returned to it as `ConnectionLost`, without taking `uses`. The README's recovery order names `held.listen(channel)` as the reconnect (not "any use"), and the "returns `ConnectionLost` once more" sentence goes: a listen-only hold gets no extra error. A hold used only to listen keeps a `uses` mark until a statement runs on it, which then gets one `ConnectionLost`, which is safe. Tests: probe J (the worker's next statement is `ConnectionLost` after the listener's `listen()` reconnect, on 18.6 and 17.11), and the listen-only path back to `notification()` `ConnectionLost`, `listen()` `Ok`, reload, read, nothing missed.
- **(b) A reconnect call of its own,** `held.reconnect().await`, that opens a new connection when the hold has none, never reporting the other uses' mark; the README's order uses it. `listen()` stays a statement use. One more public call, with its own "use this when" line.
- **(c) Keep the code, with a loud README notice:** on a hold shared with other tasks, the listener must not reconnect with `listen()` or a statement; it calls `notification()` again, and reloads after the first notification it reads, accepting that what was sent between the loss and that read is lost. Gives up R-1303's miss-nothing order for shared holds.

**Recommendation:** (a). It closes the hole with no new API, keeps R-1303's order for every hold, and removes the listen-only hold's extra `ConnectionLost` rather than adding one. R-1303's clause becomes "the hold's statement uses are told separately ... `held.listen()` reconnects without taking their report"; R-0697's words hold.

### S12-17 · nit · choice 22 · PR body ("My own choices, continued")

**What's wrong.** Choice 22 says `notification()` on a hold that wasn't listening at the loss "opens a new connection and waits". That holds when another use found the loss (probe K2); when `notification()` finds it itself, it returns `ConnectionLost` once (probe K), and the next statement use is still told. Nothing is lost; only the record is incomplete.

**Fix.** One clause in choice 22: "unless it finds the loss itself, when it returns `ConnectionLost` too". Backlog.

## Checks run

- On `41b2551` (an export of the head): `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain: 1304 requirements, 338 test obligations, 0 problems, both. `check_step_refs.py`: 217 pairs, 0 gaps. `budget.py`: 60 steps, 0 over the cap; step 12 at 20%, step 41 at 99% (177,868). `decisions_by_step.py`: 264 Decisions, 794 bindings, 0 gaps.
- **Merging:** `git merge-tree --write-tree` of `origin/main` (`238a6c5`) and the head: clean, tree `6e1e40b`. On that tree: coverage 0 problems both forms, step refs 0 gaps, budget 0 over, `decisions_by_step.py` 285 Decisions, 827 bindings, 0 gaps.
- **CI on `41b2551`:** push run 51261180490 and pull request run 51261189273, 26 jobs each, all success, no check run with annotations.
- **Local, offline:** `cargo test -p morm-tests --test hold --test pool` with the probes added: `hold` 29 passed (25 of the PR's plus 4 probes; J prints the silent run rather than failing on it), `pool` 22 passed, on 18.6 and on 17.11.
- **The PR body's fix-round-3 section** is accurate apart from S12-17: `report()`'s change, the tests (both fail on `2e69808`'s `hold.rs` per the body; not rerun here), the two changed tests, R-1303 only, `contracts.md` unchanged.
