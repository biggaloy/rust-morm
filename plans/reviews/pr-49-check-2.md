# PR #49, second focused check: the fixes for P49-11 to P49-14

Independent checker; I didn't write the PR. Scope: `git diff 60e4ee41 f904b976`. `plans/models/` was not read or run.

**Verdict: PR #49 is ready but for question 11.** P49-11 to P49-14 are fixed, and nothing blocks. I found nothing wrong in how the library behaves. There is one nit, a missing test.

| | Grade | Would it misbehave, lose data or mislead? |
|---|---|---|
| P49-15 | nit | No: the code is right, but no test would notice if one line of it broke |

## Nit

**P49-15 (`pool.rs` `checkout_again`, `slow_exits.rs`): the second checkout that finishes has no test for how it gives back the first connection.**

- The new test covers the call dropped while its second connection opens. When the call isn't dropped, it swaps the two connections and gives the first back with `give(&self.pool.deadpool, got)`.
- With `drop(got)` there instead, all of `slow_exits`, `stale` and `hold` still pass on 18. A call waiting for a place would then miss an idle connection until something else woke it.
- **Fix:** the same test again, but with `door.open()` and `again.await` in place of `drop(again)`. The waiting call must still get `first`. I ran that version on 18: it passes 3 of 3 on this head and fails with the fault.

## The four findings

**P49-11, fixed.** The fixer is right that the fix I proposed wasn't enough. With `autovacuum_naptime = 1s` it failed 9 of 160 runs here (3 of 40 on each of 15, 16 and 17, none on 18). My 9 of 9 in the first check was too few runs to show it. The new test never failed:

| On each of 15, 16, 17 and 18 | Runs | Failures |
|---|---|---|
| 118 databases or more | 25 | 0 |
| `autovacuum_naptime = 1s` | 40 | 0 |
| The same, under 24 busy loops on 12 cores | 25 | 0 |
| All of `slow_exits`, the same way | 3 | 0 |

The first three rows include the new second-checkout test. On `ce8374b2`'s library the login test still fails on all four versions, with 5 processes where the limit is 1.

**P49-13, fixed.** The new test fails on the libraries of `ce8374b2` and `60e4ee41` on all four versions ("a later call got it"), and passes on this head. What I looked for in `checkout_again`:

- **A lost wake-up or a leaked place:** none. Each way out gives the held connection back through `give`. I ran 30 tasks for 8 s on a pool of 4, with calls dropped at random, killed backends, generations raised and one slow exit. On each version there were at most 4 processes, no `PoolBusy`, no call over 5 s, and all 4 connections usable afterwards.
- **A deadlock when every caller does it at once:** none. While it holds one connection, the call never waits for a slot or a place. 40 callers on a pool of 4, 20 on a pool of 1, and as many callers as connections, 2,000 times each, finish in about a second or less.
- **A wrong order:** none. A waiting call gets the connection before a later one.
- **The hook:** `__private` is `#[doc(hidden)]` and documented as "Not public API: it changes without notice". The hook sits beside `pause_second_checkout`, which is the same kind of thing.

**P49-14, fixed.** I put both faults in again. The write side left open and the missing time limit are each caught by the new unit test in `connect.rs`.

**P49-12, question 11, fixed.** Its text is true and complete. Both added cases match what I measured in the first check, and it says that (a) has to cover them.

## Checks

- **CI:** green on `f904b976`, both runs, every job.
- **The whole integration suite** passes on 15 to 18, apart from one test in `config.rs` that needs a locale my servers don't have. The 194 unit tests, fmt and clippy pass.
- **Checkers:** `check_coverage.py`, both forms, 1,315 requirements, 348 test obligations, 0 problems; `check_step_refs.py` 0 gaps; `budget.py` 0 over the cap; `decisions_by_step.py` 0 gaps. The same on the trees merged with `main` and with #41.
- **Merges:** `main` (`3be60db2`) and #41 (`4aa6bf83`) merge with no conflict. #40 (`8243e3fc`) conflicts in `connect.rs`, `pool.rs` and `tests/Cargo.toml`. With both sides kept:
  - clippy is clean and the unit tests pass;
  - `slow_exits`, `stale`, `pool`, `hold`, `statements`, `reads` and `unnamed` pass on 17 and 18;
  - the pooler suites pass behind PgBouncer 1.20.1 and 1.26.1, on 15 and 18;
  - `check_coverage.py` and `budget.py` find nothing.
- **PR body:** accurate where I checked it.

**Not checked:** PgBouncer 1.19.1 and 1.22, the standby tests and the loom model, which I left to CI (the places' code hasn't changed since I ran the model); the PR body's own run counts.
