# PR #48 review: the remaining timing races in the integration tests

Independent reviewer; I didn't write the PR. Scope: `git diff a68c2895 origin/fix-test-timing-races`, head `41a273e6`, stacked on PR #47. `plans/models/` was not read or run.

**Verdict: not ready to merge yet.** Five findings block (P48-1 to P48-5), all in tests and all small. Four tests no longer catch a fault they caught at `a68c2895` (P48-1 to P48-3), one has a new race, and one hangs on the very fault it's about. Four nits (P48-6 to P48-9).

The rest of the change is sound: most rewritten tests are stricter than before, and the overlaps are now certain instead of likely.

## How it was checked

I put each fault into the library and ran the changed test, and the `a68c2895` version where the comparison matters, on throwaway Postgres 18.6.

| Fault | Test | `a68c2895` | This PR |
|---|---|---|---|
| The extra tries again with the backoff after its `53300`, beside the old connection | `under_a_role_connection_limit…` | fails | **passes** (P48-1) |
| The extra tries a second time after its `53300` | the same | fails | **passes** (P48-1) |
| `hold_warn_after` ignored, always 1 h | `pool_stats_lists_each_hold…` | fails | **passes** (P48-2) |
| Idle connections looked at every 30 s, whatever `idle_timeout` says | `the_pool_starts_warm…`, `select_1_through_every_pool_type…` | both fail | **both pass** (P48-3) |
| `wait_timeout` ignored | `a_wait_past_wait_timeout…` | fails in 2 s | **hangs** (P48-5) |
| The momentary extra never used | `text_turned…` | passes | **hangs** (P48-6) |
| An epoch's extras not ended by a `53300` | `under_a_role_connection_limit…` | not run | fails |
| A slot opened without waiting for the old process | the same | fails | fails |
| `stale_epochs` never counted | the same | not run | fails |
| Two extras at once | `text_turned…` | not run | fails |
| The replaced connection kept open | the same | fails | fails |
| A dropped call keeps the extra | `a_call_dropped…` | not run | fails |
| `wait_timeout` doubled | `a_wait_past_wait_timeout…` | not run | fails (601 ms) |
| `max_holds` not enforced | `max_holds_caps…` | not run | fails |
| Dropped statements never cancelled | `requests_dropped…`, `each_query_holds…`, and 2 in `hold.rs` | not run | fail |
| A dropped statement's slot freed 100 ms before it's cancelled | `requests_dropped…`, `a_hold_whose_on_connect…` | fail | fail |
| The pool one connection short of `max` (no overlap) | 2 in `stale.rs`, 2 in `hold.rs`, 2 in `pool.rs`, 1 in `statements.rs` | the 2 in `stale.rs` fail | each run fails |

## Findings

### Blocking

**P48-1 (blocks): a replacement that keeps trying beside its old connection after a `53300` is no longer caught. `tests/tests/stale.rs`, `under_a_role_connection_limit…` (R-0981, T-0311)**

- R-0981: after a `53300` on the extra, morm closes the old connection first and opens in its slot. T-0311 asks for "five connection attempts for its four replacements".
- The test now asserts `r > 0` for that first replacement, so any number of refusals passes.
- Passing `true` for `false` to `manager_open` in `exec.rs`, one word, makes the extra retry beside the old connection for the whole `wait_timeout`. The test passes (in 126 s instead of 2 s), and so does all of `stale.rs`. The old test fails at once.
- The reason for the change is right: a refused process can still be counted when the slot's open comes, so an exact total is racy. The open beside the old connection isn't, though: it's refused before the old one is closed.
- **Fix:** turn on `log_disconnections` and assert exactly one refusal logged before the old connection's disconnection line, for the first replacement of each epoch. I tried it on the first of the three places: it counts 1 in three runs of three, and 15 with the fault. Every later count can stay as it is. T-0311's "five connection attempts" then needs the same wording, since the slot's open may be refused and tried again; that's a plan wording change for the coordinator.

**P48-2 (blocks): nothing shows `hold_warn_after` is used any more. `tests/tests/hold.rs`, `pool_stats_lists_each_hold…` (R-0700)**

- The setting went from `"150ms"` to `"1h"`, which is its default, and the clock moves 2 h. A pool that ignores the setting warns just the same.
- With the setting ignored in `hold.rs`, the new test passes and the old one fails.
- **Fix:** use a value other than the default, and check both sides of it: for example `"3h"`, no warning after moving 2 h, one after 2 h more.

**P48-3 (blocks): idle connections may close half a minute late. `tests/tests/pool.rs`, `the_pool_starts_warm…` and `select_1_through_every_pool_type…` (R-0634, R-0635, T-0043)**

- The limits went from 1 s, 5 s and 10 s to 60 s. The task that closes idle connections runs every `idle_timeout / 4`, capped at 30 s, so 60 s is longer than the one delay this code can really have.
- With that task always on 30 s, for an `idle_timeout` of 300 ms, both new tests pass (93 s) and both old ones fail.
- **Fix:** a limit well under 30 s for these waits, such as 10 s, which a slow machine still meets, or a unit test of the interval worked out from the two settings. 60 s is fine for the other waits in the file.

**P48-4 (blocks): a new race. `tests/tests/standby_stale.rs`, `open_xid_case` with `prepared` (T-0311)**

- `BEGIN; INSERT …` and `PREPARE TRANSACTION` used to be one statement string. They're now two round trips, on a connection whose database has `idle_in_transaction_session_timeout = '1s'`, set just before.
- A stall of over a second between them ends the session. With 1.1 s put there the test fails: `PREPARE TRANSACTION 'morm_sb_open': connection closed`. The old form was never idle in the transaction, so it had no such window.
- **Fix:** send all three in one string again for the prepared case, or open `holder` before the `ALTER DATABASE`.

**P48-5 (blocks): the `wait_timeout` test hangs when `wait_timeout` is ignored. `tests/tests/pool.rs`, `a_wait_past_wait_timeout_is_pool_busy…` (R-0643, R-0627)**

- R-0643 says "Waits are never infinite", and this is its test. The other connection is now busy until the test ends it, which is after the wait, so an endless wait is never ended. I stopped it at 200 s; the old test failed in 2 s.
- `ci.yml` sets no `timeout-minutes`, so the job would sit until GitHub's own limit, with no message.
- **Fix:** put both `run(&db, "SELECT 1")` waits under `tokio::time::timeout(HANG, …)`. On the stopped clock that one goes off at once.

### Nits

**P48-6 (nit): three more waits have no limit.** The PR body says each helper "fails after 60 s instead of hanging".

- `text_turned…`'s `pause.reached().await`: with the extra never used, the forty calls end and the test waits for ever. The old test passed with that fault, and other tests catch it, so it only hides the message. **Fix:** a limit around it.
- `Gate::close` waits for the lock, and `Gate::together` for the calls after the gate opens, both with no limit. **Fix:** the same, inside the helpers.

**P48-7 (nit): two upper limits are left that a slow machine can break, and the PR body doesn't name them.** `a_pool_started_while_an_extra_fills_the_budget…` still gives pool `c` 10 s to start, and `the_new_connections_run_decides…` gives each of morm's own statements on a new connection 2 s (`statement_timeout`; it was 300 ms). Both are far wider than what failed before. **Fix:** `HANG` for the first; name the second in the body.

**P48-8 (nit): the forty-statement peak is now arranged so that the open library bug can't show, and the test doesn't say so. `tests/tests/stale.rs`, `text_turned…`**

- Holding the extra until the other three are replaced is a fair way to make the count exact, and "one extra, and never a second" is a stronger check than the peak was. But `peak <= 5`, "never past max + 1", now holds only in this order of events; see "The library bug" below.
- **Fix:** one line in the comment naming R-0981's open question. Once the owner decides, the library's fix needs its own test with slow exits.

**P48-9 (nit): the PR body.** "Still caught: the extra tried again after a `53300`" is true of later replacements in the epoch, not of the one that was refused (P48-1). "The others weren't what the test proves" isn't true of idle shrinking (P48-3) or `hold_warn_after` (P48-2). The 60 s sentence is P48-6.

## What's right

- **Successful opens instead of exact refusals:** sound, apart from P48-1. An "authorized" line comes before the role limit is checked, so authorized less refused is the number of opens that succeeded. `r == 0` for the second to fourth replacements is exact: once the first has succeeded, no refused process is still counted.
- **The advisory-lock overlaps:** every gate is on the database its statements run on, `reached` counts only its own key there, and the key is released as each statement ends. A lost overlap fails.
- **tokio's clock:** `wait_timeout` is held to 300 to 310 ms with the clock stopped, and doubling it fails. `db.hold()` past `max_holds` is checked on its first poll, which is stricter than the 500 ms before.
- **The other removed limits** are replaced by something as strong: a checkout that succeeds while the other slot is busy, and statements of 600 s that must end.
- **P47-4, P47-5 and P47-6** are fixed.
- **`test-util`** is only in `morm-tests`, which isn't published. `cargo tree -e features,normal` shows it in neither `morm` nor `morm-migrate`. The release builds `morm-admin` with `-p`, where a dev-dependency's features don't apply.
- **Older than this PR, for the backlog:** `raising_the_generation…` is meant to show that a checkout makes no extra round trip (T-0147), but it looks only at each backend's last statement. An extra `SELECT 1` at every checkout passes, in the old version too.

## The library bug: confirmed, and the *replace* action has it too

My own test: a pool of `max = 4`, each connection having made 400 temporary tables so that its server process exits slowly, and the pool's client backends in `pg_stat_activity` counted throughout. Three runs each on 17 and 18.6, all the same:

| | Peak, quick exits | Peak, slow exits |
|---|---|---|
| Four replacements, one after another (row A2) | 4 or 5 | **8** |
| Four checkouts after the generation was raised (*replace*) | 4 | **8** |

- **Row A2** is as the author reported: the extra is given back after the open, before the old connection is dropped, and nothing waits for the old process.
- **At checkout** the gap is wider: no extra is taken at all. `Manager::recycle` returns an error, `deadpool` drops the old connection and opens the next at once, so up to `2 × max` processes can be there, and the process's budget doesn't count them. R-0981's sentence on `max + 1` is about row A2, but T-0311 claims the bound "in every branch", and R-0650's budget can be passed either way.
- By reading only: a connection retired by `max_lifetime`, `max_queries` or `recycle_when` gives its slot up at once too, so the next open can come beside its old process.

**Option (a) looks sound for row A2.** I tried it in a scratch copy on 18.6: the peak with slow exits went from 8 to 5, and 23 of `stale.rs`'s 24 tests passed. The other, `a_call_dropped…`, asserts that the extra is free right after the call, and would have to wait for it. What the fix has to settle:

1. The pool's bit and the budget's count must both stay taken until the old connection's socket task ends, while the epoch's own step (the count, a `53300`, a suspension) still happens after the open.
2. The wait ends at `wait_timeout` at the latest, or an unreachable server would keep the extra for ever. So the bound holds only for exits quicker than that, as with a slot's open today, and R-0981 should say so.
3. The background task must hold the pool's share of the budget, as `cancel_and_close` does, so a pool closed meanwhile doesn't give it back early.
4. While an old process is exiting, the next replacement goes in its slot and its call waits for its own old process. And a pool that starts while an extra is taken waits longer than the "at most one connection open" R-0981 promises. Both follow from the design; the second changes that sentence.

**Option (a) does nothing for the checkout.** That needs its own answer, a second question for the owner: wait for the old process inside `recycle` before the new open (the bound holds, and up to `max` checkouts wait once each per action), or say that the bound doesn't cover it.

## Checks

- **CI:** green on `41a273e6`, for the push and the pull request, every job.
- **Coverage checker:** `--step 14 --code crates tests benches fuzz .github` and plain: 1,315 requirements, 348 test obligations, 0 problems.
- **Locally:** `repo_policy` 38 passed, `morm`'s unit tests 181 passed, fmt and clippy (`--workspace --all-targets --all-features`) clean.
- **Merges** with no conflict into `origin/main` (`aaf9780f`), and with #40 (`ffb7e930`) and #41 (`5c199f64`).
- **Runs of the PR's tests:** `standby_stale` once on 18.6, without the wraparound test. Under 24 busy loops on 12 cores, `stale`, `pool`, `hold` and `statements` 3 times each on 17.11 and on 18.6: no failure.

**Not checked:** the wraparound test, `pooler_stale.rs` and Postgres 15 and 16, all CI only; the delays and run counts in the PR body, apart from the runs above; the known C2 panic, which is out of scope.
