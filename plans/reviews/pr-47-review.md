# PR #47 review: stale-window tests independent of machine speed

Independent reviewer; I didn't write the PR. Head `0672fea2`, branch `fix-pooler-stale-flake`. `plans/models/` was not read or run.

**Verdict: not ready to merge.** The library hook is right and the race is fixed. But a stopped clock also hides two things the tests on `main` prove, and nothing else proves them now: that a window ends on the clock users' pools run on (P47-1), and that a cool-down lasts as long as it should (P47-2). Both fixes are a few lines of test code, and I tried both. One nit (P47-3).

## Findings

### Blocking

**P47-1 (blocks): no test shows a window ending on a pool's own clock any more. R-0982, R-0981, R-1246, T-0306, T-0311. `stale/mod.rs` (`StaleClock`, `RealClock`), `tests/src/session.rs` (`window_ends`)**

- **What's wrong:** every test that waits for a window, epoch or cool-down to end now does it on `StaleClock`, which has its own `Instant`. Users' pools run on `RealClock`, which these tests read once, when the test clock is made. The unit tests use their own clock too. So "the window ends in real time, as before" in the PR body is true of the test clock only.
- **Evidence:** I made `RealClock::now()` run 100 times too slowly, so a user's 60 s window would last 100 minutes.

  | Tests | Tests that fail |
  |---|---|
  | `main`'s, same broken library | 9: five in `stale.rs`, four in `pooler_stale.rs` |
  | This PR's | 1, `with_max_1_a_c2_call…` |
  | Unit tests in `stale::` | 0 |

- **The one that's left is an accident, and it's about to go.** `with_max_1_a_c2_call…` fails only because it usually misses its own case (PR #40's subject), so its statement enters a cool-down that has to end during the other call's 2 s sleep. Its replacement on `wip/pooler-c2-panic` (`5f21c3a7`), due with step 15's fix 3, stops the clock.
- **Fix, either one:**
  - Add a unit test on `Machine::new` (the real clock): with a 50 ms cool-down, take a salt, sleep 60 ms, and the next request is taken. I tried it: it passes, and fails with the slow clock.
  - Or make `StaleClock` run on the pool's own clock instead of its own `Instant`, so `window_ends` covers both.

**P47-2 (blocks): nothing notices a cool-down that ends too early, and five tests no longer notice a window or epoch that does. R-1246, R-0982, R-0981, T-0306, T-0311, T-0314. `pooler_stale.rs`, `stale.rs`**

- **What's wrong:** the clock is stopped at the moment the cool-down, window or epoch starts and doesn't move until the test lets it end. So the checks made "inside" it all run at its very first instant, and pass however short it is. On `main`, real time passed between them.
- **Evidence:** each length cut to a thousandth of `stale_cooldown`.

  | Cut to 1/1000 | `main`'s tests | This PR's tests |
  |---|---|---|
  | Cool-down (`Machine::cooldown`) | `the_cool_down_returns_the_error…` fails, 3 of 3 runs | **all pass**, 3 of 3 runs, and with the caches off; the unit tests pass too |
  | Epoch (`Machine::old`) | 5 tests fail | `an_epoch_replaces…`, `text_turned…` and `under_a_role_connection_limit…` now pass; the two ten-window tests still fail |
  | Window (`start_window`) | `a_migrations_raised…` and `a_second_hand_made_drop…` fail | both now pass; the two ten-window tests still fail |

- **Impact:** the cool-down is the serious one. If it ended at once, every call to a stale function behind PgBouncer would be retried on a second connection, and no test would say so.
- **Fix:** move the stopped clock to just before the end, then make the last check inside. In `the_cool_down_returns_the_error…`, `clock.advance(Duration::from_millis(1999))` before the second "no retry" check. I tried it: it passes, and fails with the short cool-down. The same idea, at 999 ms, belongs before the last inside check of the five tests above (in `under_a_role_connection_limit…`, while its four calls are running). It costs no time and doesn't depend on the machine.

### Nits

**P47-3 (nit): the ten-window pooler check isn't exact. PR body, and the comment on `at_most_one_salt_per_window`**

- The PR body says any two salts are checked to be a whole window apart, "exactly, where they allowed 50 ms of slack". Counts are sampled once per 20 ms round, so a salt is only known to fall between two samples. With the window cut to 97% (970 ms), both tests pass. `main`'s pass too.
- **Fix:** say "to within two 20 ms rounds" in both places.

## What was checked and is right

- **The hook:**
  - All the machine's time reads go through `Machine::now()`, and nothing outside the machine times a window, epoch, cool-down or pending entry. The other `Instant` reads in `pool.rs` are for waits, idle time and shutdown.
  - It carries on from the pool's own time, so connections opened before a test takes the clock still compare correctly. It's behind a mutex, only ever moves forward, and can't overflow with the values used.
  - It's in the `#[doc(hidden)]` `__private` module and documented like `pause_second_checkout`. No public API changed.
- **Cost:** a checkout or cached run with nothing stale still never reads the time (`a_checkout_and_a_cached_run_with_nothing_stale…` passes). When the time is read, there's one extra check of an unset `OnceLock`.
- **Nothing dropped:** the same tests with the same `covers:` tags. The only assertions removed are the two copies of the ten-window check, now one helper, and the two-process test's 5 s polling loop, now one exact count. No retries, and no timeout got longer.
- **No in-window step still depends on machine speed:** with `RealClock` running 200 times too fast, as if the machine were that much slower, all of the PR's tests pass. On `main` 8 fail.
- **The ten-window tests see what they saw before:** 2 salts in each pooler test, and 11 epochs in each direct one, on both branches.
- **Other ways of breaking the library:**

  | Change | Caught by the PR's tests |
  |---|---|
  | Window at half length | yes, by the ten-window tests; `main`'s pooler ones miss it |
  | Every request taken, window or not | yes, 6 tests |
  | Cool-down never returns the error at once | yes |
  | Cool-down 20% too long | yes |
  | Epoch never ends, or 20% too long | yes |
  | Epoch ignores a raised `<n>` | yes |
  | A new connection replaced again in the same epoch | yes, 6 tests |
  | Only the first epoch replaces | yes, 4 tests |
  | The standby's own read ignored | yes, 6 tests, wraparound included |

- **The PR body otherwise:** the failed run's two `0A000` times and counters match its log, both failure totals add up, and the list of changed tests is complete.

## Checks

| Check | Result |
|---|---|
| CI on `0672fea2` | green, push and pull request runs, no annotations |
| `check_coverage.py --step 14 --code …`, and plain | 0 problems each |
| `repo_policy` | 38 of 38 |
| `cargo fmt --check`, morm's unit tests, `stale::loom` | pass |
| Merges with `origin/main`, #40 (`ffb7e93`), #41 (`5c199f64`) | clean, also all together |
| `clippy` on `main` + #47 + #40, tests included | no warnings |
| `stale.rs`, `standby_stale.rs`, and `pooler_stale.rs` through PgBouncer 1.26.1 and 1.20.1 | all pass, on Postgres 17.11 and 18.6 |
| Under load (24 busy loops on 12 cores): `pooler_stale.rs` without `with_max_1_a_c2_call…`; `standby_stale.rs` without wraparound | pooler 2 of 2 on each version; standby 25 of 26 (below) |

Postgres and PgBouncer were throwaway servers. PgBouncer 1.26.1 was built from pgbouncer.org's tarball (its published SHA-256 matched), not run from CI's image.

**One standby failure, not from this PR.** Once, on 17 under load, `a_transaction_open_across_a_migration…` failed after polling the standby's `pg_snapshot_xmin` for 30 s. That is the test's own `end not replayed` limit, in lines this PR doesn't touch, and it doesn't involve the pool's clock. I didn't find what held the snapshot back, and it didn't happen again. It isn't on the list for the second test PR, so it could be added there.

## Not checked

- PgBouncer 1.22 and Postgres 15 and 16: CI only.
- The PR body's run counts and its table of delays put at each step: not repeated. The fast-clock run above tests the same claim another way.
