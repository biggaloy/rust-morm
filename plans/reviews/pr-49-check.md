# PR #49 focused check: the fixes for P49-1 to P49-10

Independent checker; I didn't write the PR. Scope: `git diff ce8374b2 origin/fix-connection-bound`, head `60e4ee41`. `plans/models/` was not read or run.

**Verdict: the library is ready; one test isn't.** P49-1 to P49-10 are fixed, and I found nothing wrong in how the library behaves. P49-11 blocks: a test this PR adds fails on servers with many databases, so it can turn `main`'s CI red at random. The fix is a few lines in the test. Three nits.

| | Grade | Would it misbehave, lose data or mislead? |
|---|---|---|
| P49-11 | blocks | No: only a test fails. The library does the right thing in it |
| P49-12 | nit | No: question 11 leaves out facts the owner needs to decide |
| P49-13 | nit | Hardly: one rare race can leave a call waiting with a connection idle |
| P49-14 | nit | No: two faults in the new code pass every test |

## Blocking

**P49-11 (blocks): `a_login_cut_off_counts_until_its_process_has_ended` also counts autovacuum. `tests/tests/slow_exits.rs`, `stop_logins` and `logins`**

This is the failure step 15's check 5 reported and couldn't explain: two logins waiting where the test expects one.

- **Cause:** the test stops logins with `ALTER DATABASE … SET default_text_search_config` and a lock on `pg_ts_config`. Postgres applies a database's settings to autovacuum workers too, so a worker that starts on the test's database stops at the same lock, and `logins` counts it.
- **Evidence:** in the failing runs, `ps` shows the two waiting processes as one `[local] startup waiting`, morm's, and one `autovacuum worker waiting`.

  | Postgres 17.11 | Runs that failed |
  |---|---|
  | Over 100 databases, left by earlier tests | 8 of 8 |
  | Few databases, `autovacuum_naptime = 1s` | 4 of 4 |
  | Few databases, default settings | 0 of 6 |
  | The first two kinds of server, `autovacuum = off` | 0 of 9 |

- **Why it looks random:** Postgres starts a worker every `autovacuum_naptime` divided by the number of databases, and a new database goes first. Each test leaves its database behind, so the risk grows with every run on a server. CI's servers are fresh, so it passes there most of the time. It isn't the version, nor `pg_stat_statements`, which that check's servers had loaded.
- **The library is right:** it has one login open throughout.
- **Fix, tried:** have the pool log in as a role of the test's own, and set the option with `ALTER ROLE … IN DATABASE …`, which a worker doesn't get. That passes 9 of 9 on the servers where the test failed, and all of `slow_exits` passes twice with `autovacuum_naptime = 1s`.

It blocks because PRs #47 and #48 were made to stop CI failing at random, and this brings that back.

## Nits

- **P49-12 (PR body, question 11): two more cases pass the budget.** Both need `db.close()` to reach `shutdown_timeout`.
  - **Connections still busy then.** Four running `pg_sleep(3)`, a budget of 5: a pool opened next got its full 4 at once, with 8 server processes until the statements ended. That lasts as long as the statement, not the few milliseconds of an exit. Since choice 51 it's so even while the old `Db` exists.
  - **A cancelled statement that hasn't ended.** The question says these keep the share. They do when the pool is dropped, but not here: the new pool got its full 4 in 5 ms.
  - Answer (a) has to cover both. The owner should have this before answering.
- **P49-13 (`pool.rs` `checkout_again`, by reading): a connection given back without waking a waiting call.** In row C2, the call holds one connection while it takes another. If the call is dropped while that other one is still opening, the held one goes back by a plain drop, not through `give`. A call waiting for a place can then miss it. It needs two threads to meet within microseconds, and the waiting call normally goes on a moment later, when the cut-off open's process ends. **Fix:** give it back through `give` there too.
- **P49-14 (`slow_exits.rs`): two faults in the cut-off login pass every test.** Best fixed together with P49-11.
  - **The socket's write side left open.** Each cut-off login would then keep its server process and its place for the whole `wait_timeout`. The test takes 180 s instead of 2 s and still passes, because its helper also waits 60 s, as long as the pool does. With that test's `wait_timeout` at `"5m"` it fails, as it should.
  - **No time limit on the socket.** Against a server that never answers, each cut-off login would leak a task and a socket. That needs a small listener that accepts and says nothing.

## The ten findings

My own tests, on 15.20, 16.16, 17.11 and 18.6 with the same result on each, and TLS on 17 and 18 only. Run on `ce8374b2` on 18, the cases for P49-1 to P49-4 show the defects the review described.

| Finding | Before (`ce8374b2`) | Now |
|---|---|---|
| P49-1, process hung after its login, `wait_timeout` 1 s | `PoolBusy` every time | The next call succeeds 1.0 s after the drop; the extra is back after 1.0 s, and the next pool gets its full `max` |
| P49-2, after the *replace* action, three slow exits | Three calls wait 3.0 s; 7 processes | All four calls done in 9 ms; 4 processes |
| P49-2, a call that waited for a slot first | not rerun | Gets the connection as it comes back, at 0.8 s of its 3 s |
| P49-3, six calls cut off in their login, `max = 1` | 6 processes | One more only each time `wait_timeout` passes, as the README says |
| P49-4, closed and reopened with a 300 ms exit | `max` 1 | `max` 4 after 0.31 s |
| P49-5, P49-7, P49-9 | no test | Tests added; the faults below are caught |
| P49-6, a checkout that finds an idle connection | 478 to 493 ns (`0490a2a9`) | 426 to 430 ns |
| P49-8 | nothing said | `PoolBusy`'s documentation and the README say it, correctly |
| P49-10 | shared server number | its own number |

## What else I checked

- **The hand-over:** 40 tasks on one connection for 8 s, with the other's process held, a quarter of the calls with short timeouts: 33,000 served and 11,000 dropped on 18, no error, and the slowest took 15 ms. No lost wake-up, and both connections worked afterwards. Order is kept, apart from a call at its deadline, which the review already described.
- **Nothing bad is handed over:** a connection that was killed, past `max_lifetime`, `max_queries` or `recycle_when`, or that had a read-only error is closed, and the waiting call gets a new one.
- **The wait on starting a pool:** no deadlock, since a starting pool holds no share while it waits.
  - Two pools started at once share what comes back, 4 and 2 of 6.
  - A pool opened by the task that still holds the old pool's connection waits its 1 s, then gets `max` 2, and the warning says 4 are a closed pool's.
  - Behind a closed pool that is the one over the budget, it's refused after 1 s with an error that says so, or opens as soon as that one ends.
  - A start dropped while it waits leaves nothing behind.
- **The cut-off login:** against a server that accepts and never answers, with and without TLS, 43 calls in 5 s. All sockets and tasks were gone 1.3 s after the pool closed, with `wait_timeout` at 1 s.
- **Timers and tasks:** the runtime shuts down in under 1 ms with logins, waits and an extra outstanding, and the budget is whole again. After a pool closes, what's left ends with the old processes or at `wait_timeout`. The exception is older than this PR: a process that hangs with an answer due keeps one task and one socket until it answers.
- **Mixed load,** two pools of 4 on a budget of 9, sixteen tasks for 20 s with drops, panics, aborts, killed backends, holds and replacements: peak 8 on 17 and on 18, no `PoolBusy` from a checkout, and every connection and the extra available afterwards.
- **Texts:** R-0643, R-0650, R-0981, T-0311, the README and the error's documentation match the code, apart from the sentence in R-0650 that question 11 is about. `manifest.json` agrees with the step files.
- **Question 11** is otherwise true as written: 8 processes for a budget of 5, whether the pool is dropped or closed.

## Faults put into the new code

17, one at a time, against the unit tests of the places and the pool, `slow_exits` and `pool`, on 18. Fifteen are caught:

- the place, or the extra, of an open that failed given no end time; the extra kept 60 s longer
- a returned connection waking nobody; the idle ones never looked at; one handed over unchecked, or with its age starting again
- a cut-off login not kept
- a start that doesn't wait for a closed pool's share, or for the closed pool over the budget; a dropped pool's share not marked as closing; `db.close()` keeping the share
- "too many clients" given a second `wait_timeout`, or taking no idle connection
- a place not counted again once its slot is reused

The other two are P49-14.

## Checks

- **CI:** green on `60e4ee41`, both runs, every job.
- **Checkers:** `check_coverage.py`, both forms, 1,315 requirements, 348 test obligations, 0 problems; `check_step_refs.py` 0 gaps; `budget.py` 0 over the cap; `decisions_by_step.py` 0 gaps. The same on the trees merged with `main` and with #41.
- **The whole integration suite** passes on 15 to 18, apart from tests in `config.rs` that need a locale, or a server built with TLS, that my machine doesn't have. The 193 unit tests and the loom model pass. Under 24 busy loops on 12 cores, `slow_exits`, `stale` and `pool` pass on 15 and 16, with autovacuum off.
- **Merges:** `main` (`75d9ec69`) and #41 (`4aa6bf83`) merge with no conflict. With #40 (`b834826c`) the conflicts are where the PR says. Resolved that way, clippy is clean, and `slow_exits`, `stale`, `pool`, `hold`, `statements`, `reads` and `unnamed` pass on 17 and 18. So do the pooler suites on 18 behind PgBouncer 1.20.1 and 1.26.1, on the merged tree and on this head.
- **Step 14's reading size** goes over its cap once #40 and #49 are both in, as step 15's check found. Each alone is under.
- **PR body:** accurate, apart from P49-12.

**Not checked:** PgBouncer 1.19.1 and 1.22 and the standby tests, which only CI ran; the pooler suites on 15 to 17; the run counts in the PR body, apart from the runs above.
