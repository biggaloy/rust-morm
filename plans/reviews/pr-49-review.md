# PR #49 review: a pool counts server processes until they have ended

Independent reviewer; I didn't write the PR. Scope: `git diff 0490a2a9 origin/fix-connection-bound`, head `ce8374b2`, stacked on PRs #47 and #48. `plans/models/` was not read or run.

**Verdict: not ready to merge yet.** Five findings block. P49-1, P49-2 and P49-4 are new faults in the library, P49-3 is a case where the promised bound doesn't hold, and P49-5 is missing tests. Five nits.

The design is sound, and it fixes the bug it was built for. In every way a connection leaves the pool that I tried, the bound held for connections that were fully open. What blocks is around it: opens that fail or are dropped, checkouts that wait while a connection is idle, and pools that close.

| | Would it misbehave, lose data or mislead? |
|---|---|
| P49-1 | Misbehaves: a pool can refuse every call for as long as one server process hangs |
| P49-2 | Misbehaves: calls wait, or get `PoolBusy`, with a connection idle |
| P49-3 | Misleads: the README says "never", and there is a way past the bound |
| P49-4 | Misbehaves: a pool reopened at the wrong moment stays at `max = 1` for its whole life |
| P49-5 | Neither today: two new rules have no test that fails without them |

None loses data.

## Blocking

Each result below is the same on Postgres 15.20, 16.16, 17 and 18.6 unless it says otherwise. "Before" is `0490a2a9`, run on 17.

**P49-1 (blocks): an open that fails or is dropped after its login can keep its place for ever. `places.rs`, `connect.rs` `drive()`, `pool.rs` `open_slot` (R-0650, R-0981)**

- R-0650 says a connection counts "until its server process has ended … or for `wait_timeout` after it closed, whichever is shorter". Only a slot that drops starts that time. An open that never became a slot leaves its place as `Taken::Open`, which has no end time. `drive()` starts its own limit only in `drain()`, and it doesn't get there while an answer is still due.
- After the login, morm still sends the read of `<n>` in a pool that reaches several servers, the `target_session_attrs` check, and a `search_path` that isn't ASCII. A call dropped there, or `connect_timeout` during the last two, leaves such an open.
- **Seen, for a place:** `max = 1`, `wait_timeout = "1s"`, `servers = "several"`. A call is dropped during the read, and its server process then hangs (`SIGSTOP`). Every later call gets `PoolBusy`, four of four, with no connection in the pool, until the process answers. Before, the next call succeeded in 4 ms.
- **Seen, for the extra:** the same during a replacement's open. Three seconds after the drop, with `wait_timeout` at 1 s, the extra was still taken. With that pool then closed, another pool in the process opened with `max` 1 instead of 2 and was marked as the one over the budget. Before, the extra came back at once.
- Over TCP a dead host ends it after 60 s (`TCP_USER_TIMEOUT`). A hung process, or one behind a load balancer that keeps the connection alive, never does. Several hosts is the failover setup, where this is most likely.
- **Fix:** start the `wait_timeout` when the open fails or is dropped, for the place and for the extra, without depending on the socket task getting to `drain()`.

**P49-2 (blocks): a checkout waiting for an old process doesn't take a connection that comes back idle. `pool.rs` `create()`, `places.rs` `take()` (R-0643, R-0650)**

- The wait is inside `deadpool`'s `create`, which has already decided to open. A connection returned meanwhile goes to whoever asks next, never to the call that is waiting.
- **Seen, after the *replace* action:** `max = 4`, `wait_timeout = "3s"`, three of the four old processes slow to exit, four `SELECT`s at once. The first took 3 to 9 ms and its connection was then idle. The other three each waited the full 3.0 s, and then opened past the bound: 7 processes. One connection could have served all four in a few milliseconds. Before, all four took under 6 ms.
- **Seen, `PoolBusy`:** `max = 2`. A call waits 0.4 s for a slot, gets the one of a connection retired at `max_queries`, and the other connection comes back. The call gets `PoolBusy` 2.6 s later with that connection idle all the time. A call made after it got the connection in under 1 ms.
- So R-0643's "a request that can't get a connection" isn't true of these calls, the wait leads past the bound when it needn't, and later calls overtake the waiting one. The README's "a checkout of a full pool can wait for an old process" doesn't tell a user this either.
- Waiting for an old process when nothing is idle is the owner's choice, and it isn't in question.
- **Fix:** let the waiting checkout also wake when a connection comes back, and take it, within the same deadline. For example, `create` returns to `take()`, which asks the pool again. It's free for other checkouts if a return only looks at one flag that says someone is waiting.

**P49-3 (blocks): a login that is cut off isn't counted, and the texts say the bound holds. `connect.rs` `open_at` (README, R-0650, R-0981)**

- **Seen:** `max = 1`, `connect_timeout = "300ms"`, logins held up by a lock on `pg_authid`. Six calls one after another left six server processes, all waiting in their login, each holding a slot of `max_connections`. All of it took 1.8 s, well inside `wait_timeout`. Calls dropped by a timeout of the app's own do the same.
- This isn't new, but the texts are: the README's "its server processes never pass `max`", and R-0650's "never pass `max` … however slowly they exit, as long as each exits within `wait_timeout`". R-0981 says the extra goes back "once what the call was opening has closed", which isn't so here either. Only the PR body says otherwise, in choice 44.
- It happens when the server is overloaded and logins are slow, which is when the bound matters most.
- **Fix:** keep the place until the server closes that socket too, at most `wait_timeout`, as for every other connection. The socket already goes back through `Tracked` when the login is cut off; today nobody is left to receive it. Documenting it instead would be an exception to the owner's choice (a), so that would be the owner's decision.

**P49-4 (blocks): a pool reopened while the closed one's extra is kept stays small for its whole life. `pool.rs` `fit_or_wait` (R-0650, R-0981)**

- The extra now keeps the closed pool's whole share. A starting pool waits for extras only when nothing at all is left in the budget, and it doesn't know that the share is about to come back.
- **Seen on 18.6:** `max = 4`, a budget of 6. A call replaces its connection, the old process takes 300 ms to end, and the pool is closed and opened again. The new pool gets `max` 1, with the warning. Before, it got 4. With a budget of 5, less room, it waits and gets 4.
- With an exit longer than the new pool's `wait_timeout`, it gets 1 and is marked as the pool over the budget, so a further pool is refused.
- R-0981 says a pool opened meanwhile may have its `max` "one lower". Here it's three lower.
- Closing and reopening right after a schema change is when replacements happen. By reading, a cancelled statement's share (S11-8) already had the same effect.
- **Fix:** a starting pool waits, within its `wait_timeout`, for the share of a pool that has closed, whenever that share would lower it. Question 11's (a) needs the same wait, so the two belong together, but this is needed whatever the owner answers.

**P49-5 (blocks): two rules the PR adds have no test that fails without them (`rules.md`, "Tests")**

- **R-0643, one `wait_timeout` also covers "too many clients".** With the open given a second `wait_timeout` for its retries, all of `slow_exits`, `stale`, `hold`, `pool` and the unit tests pass. My test for it, which the PR's code passes: a role's `CONNECTION LIMIT` set to 0 while a call waits 1 s of its 2 s for a slot; the error comes before 2 s in all.
- **R-0981, the extra is kept at most `wait_timeout`.** With the socket task keeping it for 60 s instead, everything passes. `an_exit_longer_than_wait_timeout…` checks only that it isn't given back too early, and its helper waits up to 60 s, so the test takes 61 s and still passes. **Fix:** an upper limit, on tokio's stopped clock or well under 60 s.

## Nits

- **P49-6: a checkout that finds an idle connection costs 30 to 50 ns more**, about 515 ns before and 545 ns now, in a release build. It comes from polling `deadpool.get()` once before setting the deadline: with that taken out, the new code takes about 490 ns. There's no lock and no allocation, and a cached read over the local socket, about 16 µs, shows no difference. The PR body's "does no extra work" should say so, or the poll can go.
- **P49-7: four more faults that no test notices.** `Place::ending` not waking the waiting call; the extra's old process counted in `max`, so a pool below `max` waits before it opens another; a replacement in its slot giving up its place and queueing for a new one; a dropped pool not ending waits for a place.
- **P49-8: nothing tells a user that a pool is waiting for old processes.** `PoolBusy` says "the pool stayed at max", while `pool_stats().size` can be 0 and no counter shows the processes still ending. One sentence in the error's documentation would do, or a counter.
- **P49-9: no test covers three ways out of the pool that R-0650 now names.** A released hold, a dropped hold and an idle close each keep the bound in my own test. So does a cancelled statement.
- **P49-10 (older than this PR, on main too): a unit test fails about 3 times in 100.** `pools_on_one_server_share_the_budgets_room_for_momentary_extras` and another test in `pool.rs` both use the made-up server `0x7e57_0003`, so their shares mix when they run together: 8 failures in 300 runs of `pool::tests`. CI runs it. **Fix:** another number.

## What's right

- **The bug is fixed.** PR #48's case, four replacements and four checkouts with slow exits, stays at `max + 1` and `max` on 15 to 18. With the old library six of the seven new tests fail, as the PR says.
- **The bound under load, by my own test:** two pools of 4 sharing a budget of 9, sixteen tasks for 20 s. Calls are dropped at random moments, tasks panic or are aborted, backends are killed, connections are held, retired and replaced. Peak 9 on 17 and on 18, and 12 before the PR. Afterwards the extra was free and each pool gave all 4 connections at once, so nothing had leaked.
- **The places themselves:** a random model of `Places`, 3,000 runs on a stopped clock with waits, drops, closes and exits. The count never passed `max`, no place leaked, no wake-up was lost, and every wait ended at its own deadline. Waiting calls are served in order, except that one at its deadline takes a place that has just come free, ahead of the queue.
- **Locks:** each is held for a few lines and never across an `await`. They're always taken in the order machine, then budget, and a place's lock is never held while another is taken. I found no deadlock.
- **Shutdown:** with the runtime shut down while an old process was ending and calls were waiting, the budget was back at once.
- **A replaced connection whose process hangs** gives the extra back after `wait_timeout`. P49-1 is only about opens.
- **Deadlines:** waiting for a slot, a place and "too many clients" share one `wait_timeout`, each with the right error.
- **PgBouncer:** the new test and the other pooler tests pass on PgBouncer 1.26.1 with Postgres 17, 18 tests in all. The text about it is true.
- **Text:** the requirements and `manifest.json` agree, and no ID was added. Apart from P49-3, the README notice is plain, and it says what slow exits cost and what to do.
- **Price of the owner's choice, for information:** with 400 temporary tables in each old session, eight `SELECT 1` right after a *replace* action took about 330 ms instead of 12 ms, because no process had ended before that.

## Faults put into the new code

| Fault | Caught |
|---|---|
| The place given back as the old connection starts to close | yes |
| An ended place waking nobody | yes |
| The extra given back right after the open | yes |
| The call waiting for its old process though it opened beside it | yes |
| Each wait given its own `wait_timeout` | yes |
| No order among waiting calls | yes |
| A slow exit counted for ever | yes |
| The `wait_timeout` not started as a slot drops | yes |
| No waiting at all | yes |
| The socket task not keeping the place | yes |
| The extra given back as soon as its open is dropped | yes |
| The extra not keeping the closed pool's share | yes |
| `db.close()` not ending the waits | yes |
| "Too many clients" retried for a second `wait_timeout` | **no** (P49-5) |
| The extra kept for 60 s | **no** (P49-5) |
| The four in P49-7 | **no** |

Three more survive and don't matter: two change next to nothing, and one is only reached behind PgBouncer, where I didn't try it.

## Question 11: the facts, not graded

- **True as written.** `max = 4`, a budget of 5, four idle connections with slow exits, the pool dropped or closed with `db.close()`, and opened again: the new pool gets its full 4 at once, and the server has 8 processes for a budget of 5. Same on 17 and 18.
- The budget is passed by at most what the closed pool had, for as long as those processes take to exit, normally a few milliseconds.
- **For (a):** `db.close()` stops the socket task of every connection still busy when `shutdown_timeout` ends, so nothing sees those processes end. (a) has to keep those tasks. It also needs P49-4's wait, or a plain close and reopen would often get a small pool.
- **R-0650 already reads like (a):** a closed pool "gives its share of the budget back once its last closing connection has ended". The code does that for the extra and for cancelled statements, not for idle connections or ones retired just before. So under (b) that sentence has to change, and the README has to say it.
- **For (c):** `db.close()` would take longer, and a pool that is dropped without it would still pass the budget.

## Checks

- **CI:** green on `ce8374b2`, both runs, every job.
- **Checkers:** `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, 1,315 requirements, 348 test obligations, 0 problems; `check_step_refs.py` 0 gaps; `budget.py` 0 over the cap; `decisions_by_step.py` 0 gaps. The same on the tree merged with main and #41.
- **Merges:** no conflict with `origin/main` (`ac81a50e`) or #41 (`67b72981`). With #40, now at `2f623d95`, the conflicts are where the PR body says, in `connect.rs`, `pool.rs` and `tests/Cargo.toml`. Keeping both sides, clippy is clean and `slow_exits`, `stale` and `reads` pass on 18.
- **Runs:** `slow_exits` passes on 15, 16, 17 and 18. Under 24 busy loops on 12 cores, `slow_exits`, `stale` and `pool` 4 times each on 17 and on 18, and my load test once on each: no failure.

**Not checked:** PgBouncer versions other than 1.26.1 and the standby tests, which only CI ran; slow exits over TLS; the run counts in the PR body, apart from the runs above.
