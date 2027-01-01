# PR #48 focused check: the fixes for P48-1 to P48-9

Same reviewer as `pr-48-review.md`; I didn't write the PR or the fixes. Scope: `git diff 41a273e6 origin/fix-test-timing-races`, head `0490a2a9`. `plans/models/` was not read or run.

**Verdict: ready to merge after #47.** P48-1 to P48-9 are fixed and nothing blocks. One nit (P48-10), which can go to the backlog.

## The earlier findings

I put my faults into the library again and ran the fixed tests on Postgres 18.6. Each fails with a message, and none hangs.

| Finding | Fault | Result now |
|---|---|---|
| **P48-1, fixed** | The extra retried beside the old connection for the whole `wait_timeout`, in the first, second or third replacement that gets one, one at a time | fails at that replacement's own assertion, each time |
| | The same, tried only once more | the same |
| **P48-2, fixed** | `hold_warn_after` ignored, always 1 h | fails |
| **P48-3, fixed** | Idle connections looked at every 30 s | both tests fail |
| **P48-4, fixed** | 1.1 s of stall before the statement string | passes; it's one string again, so there is no gap to stall in |
| **P48-5, fixed** | `wait_timeout` ignored | fails after 60 s |
| **P48-6, fixed** | The extra never used | `text_turned…` fails after 60 s, `a_call_dropped…` at once; `Gate::close` and `Gate::together` have the same limit |

- **P48-7:** the 10 s limit is gone, and the PR body and the test's comment now name the 2 s one and say why it stays.
- **P48-8:** the comment names R-0981's open question.
- **P48-9:** the corrected sentences are true.

## The new parts

- **Counting refusals before the old connection's end is exact.** The server logs a refusal before it tells the client, and morm closes the old connection only after that. The old process logs its disconnection before its socket closes, and morm opens in the slot only after that. So a retry in the slot can't be counted, and a second try beside the old connection always is.
- **`log_disconnections`** is turned on and reset under the lock the other tests that do so hold.
- **The 10 s limit on idle closing** is a limit on real time again, as it has to be. The idle times are 300 ms to 1.2 s, so a slow machine has over 8 s to spare.
- **T-0147, `raising_the_generation…`:** sound, and no new race. The server logs each message before the client gets its answer, `log_so_far` then reads past that point, and each connection's lines are counted from its own marker. An extra `SELECT 1` or an empty query at every checkout fails it; both passed before this PR too.
- **T-0311's new text** is true of the test, clause by clause, and the step file and `manifest.json` agree. It still proves R-0981's rule for `53300`: one try beside the old connection, then only slots for the rest of the epoch, then a try again in the next. It's stronger than "five attempts", which didn't say where each attempt was made. The bound of `max + 1` server processes with slow exits stays open, as the PR body says.

## Nothing regressed

Still caught: an epoch's extras not ended by a `53300`, a slot opened without waiting for the old process, epochs not counted, two extras at once, the replaced connection kept open, a dropped call keeping the extra, `wait_timeout` doubled, `max_holds` not enforced, dropped statements never cancelled, and a pool one connection short.

## Findings

### Blocking

None.

### Nits

**P48-10 (nit, older than this PR): a bare `Sync` at checkout isn't noticed. `tests/tests/pool.rs`, `raising_the_generation…` (T-0147, R-0626)**

- Read literally, T-0147 needs it: "a checkout with no change does no extra round trip", and a `Sync` with its answer is one. It's also the likeliest way to add one by accident, since it's what `tokio-postgres`'s `check_connection()` sends. With that call put in `recycle`, the test passes, as the server doesn't log a `Sync`.
- The library is right today: `recycle` asks only `is_closed()`.
- **Fix:** a `Sync` does move the backend's `state_change`, and a hold is a checkout that runs no statement. So read the three backends' `state_change`, take `db.hold()`, read them again and assert that nothing moved. I tried it: it passes, and fails with `check_connection()` in `recycle`. It's about seven lines. Or leave T-0147 as it is and put this in the backlog; nothing in this PR depends on it.

## Checks

- **CI:** green on `0490a2a9`, for the push and the pull request, every job.
- **Plan checkers:** `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain: 1,315 requirements, 348 test obligations, 0 problems. `check_step_refs.py`: 0 gaps. `budget.py`: 0 steps over the cap.
- **Locally:** `repo_policy` 38 passed; fmt and clippy (`--workspace --all-targets --all-features`) clean.
- **Merges** with no conflict into `origin/main` (`5decd214`), and with #40 (`ffb7e930`) and #41 (`5c199f64`); the coverage checker is at 0 problems with each of the two merged in.
- **Runs:** `standby_stale` twice on 17.11, without the wraparound test. Under 24 busy loops on 12 cores, `stale`, `pool` and `hold` 3 times each on 17.11 and on 18.6: no failure.

**Not checked:** the wraparound test, `pooler_stale.rs` and Postgres 15 and 16, all CI only; the PR body's own run counts.
