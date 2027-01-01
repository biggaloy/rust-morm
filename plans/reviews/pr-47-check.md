# PR #47 focused check: the fix for P47-1 to P47-3

Independent checker, the same one as `pr-47-review.md`; I didn't write the PR or the fix. Scope: `git diff 0672fea2 origin/fix-pooler-stale-flake`, head `a68c2895`. `plans/models/` was not read or run.

**Verdict: ready to merge.** P47-1, P47-2 and P47-3 are fixed, and nothing blocks. Three nits (P47-4 to P47-6), which can go to the backlog.

## The earlier findings

I put the same faults into the library again. Runs were on Postgres 17.11 or 18.6, or both where marked.

| Finding | Fault | Deliberate tests that fail now |
|---|---|---|
| **P47-1, fixed** | Real clock 100 times too slow | the new unit test, `a_window_an_epoch_and_a_cool_down_end_in_real_time…` |
| | Real clock 200 times too fast | the same unit test |
| **P47-2, fixed** | Cool-down cut to 1/1000, or by 2 ms (both versions) | 4 in `pooler_stale.rs`; 3 with the caches off |
| | Epoch cut by 2 ms (both versions) | 5 in `stale.rs`, 6 in `standby_stale.rs`, wraparound included (that one on 17 only) |
| | Epoch cut to 1/1000 | the same 5 and 2 more in `stale.rs`; 5 in `standby_stale.rs` (wraparound not run) |
| | Window cut to 1/1000, or by 2 ms (2 ms: both versions) | 5 in `pooler_stale.rs`; 1/1000 also fails 1 in `stale.rs` |
| **P47-3, fixed** | Window cut by 2 ms | both ten-window pooler tests, so "to the millisecond" is true |

All five tests P47-2 named fail again when their window or epoch is cut by 2 ms.

## The checks 1 ms before the end

They can't fail on a slow or coarse clock. The clock is stopped, so `last_ms` and `window_ends` are exact sums, and no machine time enters them. With a real 2.3 s stall put in every `last_ms`, longer than each 1 s and 2 s period, all the tests pass on both versions, through PgBouncer 1.26.1 and 1.20.1 too (wraparound left out). For the 60 s periods the same follows from the sums; I didn't stall those past their end.

The new unit test does use real time, but it asserts an end only after sleeping past it, and its upper bound is measured around the clock's own reading. A slow machine can't fail it. 20 of 20 runs passed.

## Nothing regressed

- **`StaleClock::start` removed:** nothing used it but the old `window_ends`, and no reference is left. The hook is otherwise as reviewed.
- **Other faults, still caught:** every request taken; the cool-down never returning its error; an epoch that never ends, or ignores a raised `<n>`; a connection replaced twice in one epoch; only the first epoch replacing; the standby's own read ignored.
- **Periods 1 ms too long are caught too:** 1 test for the cool-down, 4 for the epoch, 2 for the window, and unit tests for each, as the PR body says.
- **No assertion was dropped.** `text_turned…` runs its forty statements twice, and four tests now also check that it's still the same epoch.
- **The PR body's changed parts are true.** Its table of faults matches my runs. I didn't repeat its run counts.

## Findings

### Blocking

None.

### Nits

**P47-4 (nit, older than this PR): three unit tests hang instead of failing when a window ends late. `crates/morm/src/stale/tests.rs`**

- This is the endless loop the fixer saw. It's three tests, and they wait rather than loop:
  - `a_checkouts_swap_landing_between_a_steps_gate_and_its_swap_leaves_one_action`
  - `a_checkouts_take_begun_inside_a_step_that_moves_n_is_finished_under_the_n_it_began_under`
  - `behind_pgbouncer_a_held_finish_take_lets_no_run_clear_or_prepare_under_the_new_generation`
- **Why:** each waits on a channel for a thread to reach a point it only reaches once the window has ended. With the window 1 ms too long it never gets there, and the wait has no limit.
- **It hides no fault:** three other unit tests fail for the same one. But `ci.yml` sets no `timeout-minutes`, so the unit job would sit until GitHub's own limit.
- **Fix:** a small bound is enough. I changed the six `recv()` calls of this kind (lines 1152, 1250, 1280, 1323, 1375 and 1386) to `recv_timeout` with 5 s. All three then fail within 5 s, and the suite passes on the unbroken library. Bounding only the main thread's side isn't enough: the second test still hangs.

**P47-5 (nit, new in this fix): `under_a_role_connection_limit…` can hang the same way. `tests/tests/stale.rs`**

- Its new loop waits for `stale_epochs` to change with no limit. With the library no longer counting epochs, the test never ended; I stopped it after 40 s.
- **Fix:** give the loop a limit, such as 60 s, as `log_so_far` has.

**P47-6 (nit): the new unit test carries the wrong test-obligation tags. `crates/morm/src/stale/tests.rs`, line 448**

- It's tagged `T-0306, T-0311`, which are integration tests through PgBouncer and on a real server. It uses neither. `rules.md` says a tag means the test really exercises that ID, and no other unit test in the crate carries either.
- **Fix:** tag it `T-0318`, the stale machine's unit tests, and keep the three R tags.

## Checks

| Check | Result |
|---|---|
| CI on `a68c2895` | green, push and pull request runs, no annotations |
| `check_coverage.py --step 14 --code …`, and plain | 0 problems each |
| `repo_policy`, `cargo fmt --check`, morm's unit tests | 38 of 38, pass, 181 of 181 |
| Merges with `origin/main`, #40 (`ffb7e93`), #41 (`5c199f64`) | clean, also all together |
| `clippy` on `main` + #47 + #40, tests included | no warnings |
| All three test files, PgBouncer 1.26.1 and 1.20.1 | all pass on 17 and 18, wraparound included |
| Under 24 busy loops, both versions at once, without `with_max_1_a_c2_call…` and wraparound | all pass: `pooler_stale.rs` and `standby_stale.rs` 2 runs each per version, `stale.rs` at least 1 |

The one standby failure my review reported (30 s, `end not replayed`) didn't come back.

## Not checked

- PgBouncer 1.22 and Postgres 15 and 16: CI only.
- Loom wasn't run again here: the fix doesn't touch the code it covers, and CI ran it.
