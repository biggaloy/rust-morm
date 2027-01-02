# PR #49, third focused check: question 11 built, and a starting pool's first connection

Independent checker; I didn't write the PR. Scope: everything since `f904b976` up to `aba0bc95`, without what the merges of #48 and `main` brought in, but with how their conflicts were resolved. `plans/models/` was not read or run.

**Verdict: not ready to merge yet. One finding blocks, P49-16,** and its fix is one line of code with two tests to adjust. Closed pools do what the owner chose, on 15 to 18. The budget held in every load I ran.

| | Grade | Would it misbehave, lose data or mislead? |
|---|---|---|
| P49-16 | blocks | Yes: a healthy pool's start is held up for its whole `wait_timeout` without need, and the README says it isn't. No data is lost |
| P49-17 | nit | Slightly: with default settings a hung server delays another pool's start, and the README doesn't say so |
| P49-18 | nit | No: the code is right, but two of its rules have no test |

## Blocking

**P49-16 (blocks, `pool.rs` `start_waits`): after one start fails on a server that doesn't answer, every next start in the process waits its whole `wait_timeout`, whatever server it goes to and however much room there is.**

The rule is `None => full.closing.is_some()`: a closed pool that never logged in may be on any server, so its process is waited for "whatever the room". R-0650 and the README say a start waits only when a budget is full ("with no connection open if the budget has no room for one").

To reproduce: a listener that accepts and never answers, a start there that ends by `connect_timeout`, then a start on a healthy server with `max = 5` of a budget of 92. The same on 15, 16, 17 and 18:

| | `f904b976` (18) | `aba0bc95` (15 to 18) |
|---|---|---|
| The healthy pool's start | 7 ms | 5.0 s, the default `wait_timeout` |
| Each retry on the hung server, `connect_timeout = "500ms"` | 0.5 s | 5.5 s |

- It grows with `wait_timeout`, which the README tells users with slow exits to raise.
- In a load of two servers with a hung start now and then, the slowest start took 10 s, its `wait_timeout`, against 0.2 s without the hung ones. About 100 starts got done instead of about 1,100.
- A refused connection, or a login the server refuses, isn't affected: the next start took under 10 ms.

**Fix:** `None => false`. The cut-off login still counts 1 on every server, before and after the login, so a full server is still waited for. With that change the healthy start takes 6 ms and each retry 0.5 s.

- **What it gives up:** the bound can be passed only on a server where no other pool of the process is open, and whose whole budget is no bigger than the number of cut-off logins still counted, so 1 in the usual case. If that matters, R-0650 should say so, as it does for question 12.
- **Tests that pin the rule:** `a_start_dropped_in_its_login…`, where the next pool would then have its own connection open while it waits for its `max`, and the unit test `a_pool_starts_to_connect_only_where…`.
- Keeping the rule instead would need the README and R-0650 to say that one hung server holds up every start, which is the owner's to choose.

## Nits

- **P49-17 (choice 64): with default settings, the wait for another pool's login nearly always applies.** `max = "auto"` is 20 times the cores, 240 on my machine against a budget of 92, so one place always "would lower its `max`".
  - A default pool started beside one whose server hangs took 5.0 s instead of 26 ms. It waits for the login, and after that fails, for its process. It then keeps `max = 91` for good.
  - The same wait follows a failed start, so P49-16's fix alone doesn't help a default pool.
  - R-0650 says a pool waits for that login; the README doesn't. **Fix:** a sentence in the README. Or don't wait when the pool's own `max` is above the whole budget anyway: it's lowered either way, and would lose 1 place of 92.
- **P49-18 (`slow_exits.rs`): two rules with no test.** I wrote a test for each; both pass on this head and fail with the fault.
  - **A replacement whose login is still going when `db.close()` runs out its `shutdown_timeout`.** With `let _ = stop.send(())` in `Tasks::add` turned into a plain drop, every test passes, and the call's statement runs on the server after `db.close()` has returned. The existing test covers a checkout and a hold, which a second check catches.
  - **The second wait ends when a closed pool's share runs out.** Without `first_back()` in `fit_waiting`, every test passes, and a pool waits on to its own `wait_timeout`. The existing test has the closed pool holding the whole budget, so only the first wait is tested. Closing a pool of 2 on a budget of 4 covers it.

## What I checked

**Closed pools** (15 to 18):
- The share is kept for idle, busy, cancelled, dropped and hold-outliving pools, until the processes have ended, at most `wait_timeout`.
- `db.close()` with busy connections took its `shutdown_timeout` and no more (300 ms and 1.0 s), as on `f904b976`. Their callers got the error at once.
- The sockets were gone when `wait_timeout` ran out, and no task was left.
- A runtime that shuts down isn't held up, by the PR's own test, which fails without the rule.

**Starting pools:**
- Every wait has a deadline. A pool that waits before it connects holds nothing, and a login waits for no pool, so I found no way for two to deadlock, by reading or under load.
- The load: four tasks for 15 s on two servers with a budget of 8 each, opening, closing, dropping and reopening pools of 4, with dropped starts and slow statements. About 840 to 1,220 starts on each version. At most 8 processes on each server, no pool refused, and the slowest start took 0.19 s. On `f904b976` the same load reached 9 and 10.
- **Choice 60:** a start on a second server waits for a full first one. With a closed pool holding all 92 of the first, a start on the other took 5.0 s instead of 8 ms. That one is documented, in R-0650 and the README.
- A physical standby that is promoted keeps its primary's `system_identifier`, so the budget treats it as the same server. I read this in the code and didn't run a failover.

**P49-15, fixed:** the new test fails with the plain drop.

**The test that failed in CI** passes 40 of 40 on each version, and 15 of 15 over TCP under 24 busy loops. Under the same loops, all of `slow_exits` passes 4 of 4 and `pool` 3 of 3 on each version.

**Faults:** I put in 25, one at a time, against `slow_exits`, `pool` and the unit tests. 23 were caught; the other two are P49-18.

**The conflicts** in `connect.rs`, `pool.rs` and `tests/Cargo.toml` are resolved as the PR says: each place keeps both sides, in the right order.

**The texts:** R-0629, R-0981, R-1270, T-0311 and T-0318 lost nothing when shortened. R-0650 and the README say what the code does, apart from P49-16 and P49-17.

## Question 12

**The facts are right.** With a budget of 4 in use and the 1 allowed over it, six pools refused at the same moment brought the server to 11 processes. Each was refused within 7 ms.

Two things the owner may want beside (b):
- **Its cost is a little smaller than stated.** After a failover to a promoted standby, (a) refuses the pool too, because the budget sees the same server. (b) is wrong only where an address now leads to a different server, or to one that has changed between primary and standby.
- **A form with no table:** compare the new pool's addresses with those of the connections that open pools have now, and refuse only on a match with a pool on that server. Nothing is remembered once those connections close, so it can be out of date only as long as they are.

## Checks

- **CI:** green on `aba0bc95`, both runs, every job.
- **The whole integration suite** passes on 15 to 18, apart from one `config.rs` test that needs a locale my servers don't have, and two TLS tests on my 16, which is built without OpenSSL. The 209 unit tests, fmt and clippy pass.
- **Checkers:** `check_coverage.py`, both forms, 1,316 requirements, 352 test obligations, 0 problems; `check_step_refs.py` 0 gaps; `budget.py` 0 over the cap; `decisions_by_step.py` 0 gaps. They find nothing on the trees merged with `main`, #41 or #50 either.
- **Merges:** `main` (`de3a8ac1`) and #41 (`7d14e804`) merge with no conflict. #50 (`1abb0dc6`) conflicts in one `use` line of `connect.rs`; both sides are needed. On that result:
  - clippy is clean and the 215 unit tests pass;
  - `slow_exits`, `stale`, `pool`, `hold`, `statements`, `reads` and `unnamed` pass on 15 and 17;
  - `smoke`, `pooler`, `pooler_stale`, `pooler_reads` and `pooler_types` pass behind PgBouncer 1.20.1 and 1.26.1, and `pooler_timezone` behind 1.26.1, on 15 and 18.
- **PR body:** accurate where I checked it, apart from what P49-16 changes in choice 60.

**Not checked:** the other PgBouncer versions, the standby tests and the loom model, which I left to CI; the PR body's own run counts.
