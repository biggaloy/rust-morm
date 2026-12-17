# Step 11, review 2 (a check): PR #15 at `7308fb4`

Independent check of step 11's fix round 1 (`morm::Pool`), PR #15, branch `step-11-pool`, head `7308fb4`. Scope: `git diff e4933fa origin/step-11-pool` without what the merge of main (`51da293`) brought in. That merge touched only `plans/` files that main already had, so the scope is the six fix commits `6487ee6` to `7308fb4`. Read on the PR branch: `rules.md`, `contracts.md` (the `impl Db` block and the shared-items table), `steps/11-pool.md`. Read on `origin/main`: `plans/reviews/step-11-review-1.md`, INDEX's "Step 11 built", "Step 11's review 1", "Step 11's review 1 choices" and "Step 11's fix round 1" entries, and the PR body. I didn't read or run `plans/models/`.

## Summary

- **Blocks:** 2.
  - S11-8: closing a pool while a dropped statement's connection is still closing gives the pool's share of the budget back at once. The closing pool's idle connections also stay open until that statement ends. A pool opened next gets the whole budget, so morm holds more server connections than the budget, and nothing warns.
  - S11-9: choice 23. A role that can't run `pg_control_system()` can't open any pool. The error shown is just `db error`, and the README says nothing about it. This needs the owner's choice.
- **Nits:** 1 (S11-10, the PR body), for `plans/backlog.md`.
- **Fixed as decided or recommended:** S11-1 to S11-5, and the owner's answers on both questions. The only gap is S11-8, at the edge of S11-1.
- **Ready to merge (apart from taking main in after step 05)?** No. S11-8 needs a focused fix. S11-9 needs the owner's choice, then a fix. Then review 3 runs, as "Review cap" says.

## What holds

- **S11-1 (a), dropped requests.** On real servers (18.6 over a socket, 17.11 over TCP), the fix's test `requests_dropped_mid_statement_are_cancelled_and_never_put_the_pool_over_max` passes: never more than 2 server connections behind a pool of `max = 2`, and the cancelled `pg_sleep(30)` statements end within 5 s. `each_query_holds_only_its_own_connection` now waits for the timed-out backend to end on its own, with no `pg_terminate_backend`. My own probes (below) add:
  - A connection that is still closing shows as `busy`, and `size` counts it.
  - Another session's `pg_sleep(3)`, run while the cancel was being resent, finished normally. The cancel carries the backend's secret key, so it can't reach another session's statement.
  - Shutting down the runtime while the cancel loop runs took about 100 µs and doesn't hang. The `Closing` guard takes the connection out of the pool, and the backend ended once it could take the cancel.
  - Before a connection leaves the pool, its client has been dropped and its connection task has ended, so the pool never hands out a connection whose statement is still running.
- **S11-2 (a), the server's identity.** The budget is keyed by `system_identifier` and `pg_is_in_recovery()`, both read in the existing startup statement. On real servers, a socket pool and a `[pools.tcp]` pool share one budget (`pools_open_in_one_process_share_the_budget`). A plain login role reads both values: CI checks this on 15 to 18, and I checked it on 17.11 and 18.6 (`has_function_privilege` is `t` by default). A unit test shows that a replica, which has the same identifier but is in recovery, gets a budget of its own.
- **Question 1 (a, with a cap) and question 2 (a).** One pool per server keeps 1 connection over a used-up budget and gets its own loud warning, even when its `max` was already 1. A further pool on that server is refused with `Error::Config`, which names the pool already over. Once that pool closes, another may go over. The unit test and the integration test cover all of this, including a refusal for a pool that reaches the server another way. `SAFETY_MARGIN` stays 5. The README notice has the four parts.
- **S11-3.** `contracts.md` matches the code:
  - `__client` is `async` and returns `Result<Pooled<'_>>`.
  - `__limits`, `__raise_generation`, `recycle_when`'s signature and `ConnInfo` (`#[non_exhaustive]`, `queries: u64`, `age: Duration`) are recorded.
  - The internal query entry point's row names `Pooled`, `start()` and `finished(result)`.
  - The additions are short.
- **S11-4.** The `old-server` job runs `postgres:14`. Its test is behind the `old-server` feature and needs `MORM_TEST_OLD_SERVER`, so plain `cargo test` leaves it out, as the `pooler` job's test is left out. The job is in the `ci` gate's `needs`. On `7308fb4` its log shows `db_connect_to_a_postgres_14_server_is_server_too_old_and_opens_nothing ... ok`. The test checks `ServerTooOld`, with `version_num` equal to the server's own `server_version_num` and within 14, and checks that no connection is left open.
- **S11-5.** `.min(0)` and `.max(0)` are refused with `Error::Config` naming the call. `limits` refuses a 0 instead of turning it into 1. The unit and integration tests cover it.
- **Step 10's tests (`tests/tests/config.rs`).** The changes only add `drop(db)` before reopening and filter out the pool's new over-budget warning, as the earlier filter did for lowering warnings. Every assertion on the new `Db` stays, and no config warning a test checks is filtered. Results: 19 passed without `tls` (18.6 socket, 17.11 TCP) and 21 with it (17.11).
- **Changed IDs.** R-0629 and R-0650 keep their old text and add only the decided sentences. `manifest.json` matches the step file.
- **Choices 18 to 22 and 24** are sound and contradict no decision. Choice 23 is S11-9.

## Checks run

- `check_coverage.py --step 11 --code crates tests benches fuzz .github` and the plain form, on `7308fb4`: 1301 requirements, 337 test obligations, 0 problems, both.
- `check_step_refs.py`: 217 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap. This PR moves step 41 (rolling) from 176,773 to 176,986, still 98%, and step 14 from 170,543 to 170,936, still 95%. The comparison is against origin/main at `547e6cb`.
- `decisions_by_step.py`: 230 Decisions, 0 gaps on the PR branch. On origin/main (`547e6cb`): 233 Decisions, 0 gaps.
- CI on `7308fb4`: green in both runs (push 50015204529, pull_request 50015215573). Every job passed, including `old-server`, `pooler` and integration on 15 to 18 over TCP and a socket.
- Local runs, on throwaway servers under `~/.claude/scratch/s11r2`, offline, with the target directory in this worktree's scratch:
  - `cargo test -p morm-tests --test pool --test config`: 19 and 19 passed, on 18.6 over a socket and on 17.11 over TCP.
  - `--features tls`: 21 and 19 passed on 17.11.
- **My own probes:** a test file in the worktree, deleted before commit and never pushed. Each was run on 18.6 (socket) and 17.11 (TCP), with the same results on both. Probes E and F simulate a backend that can't take the cancel yet: I sent `SIGSTOP` to the backend during `pg_sleep(30)`, then let the timeout drop the request.
  - **E: closing a pool mid-cancel.** Budget 92. After the drop, `pool_stats` showed `busy 1, size 1`. Another session's `pg_sleep(3)` finished normally. `drop(db)` returned in 12 µs. A new pool with `min = max = 92` opened at `(92, 92)` with no warning. The app then had **94** server connections: the new pool's 92, the stuck one, and the closed pool's idle connection (S11-8). After `SIGCONT`, the stuck backend ended in under 1 ms.
  - **F: runtime shutdown mid-cancel.** Dropping the runtime took about 100 µs. After `SIGCONT`, the backend ended in about 1.3 ms.
  - **G: identity unreadable.** I ran `revoke execute on function pg_control_system() from public`, then opened a pool as a plain role. `Db::connect()` failed with `Error::Postgres`, whose `Display` is `db error`. The cause, `42501 permission denied for function pg_control_system`, appears only in `Debug` or `source()` (S11-9).

## Findings

### S11-8 · blocks · R-0629, R-0650 · `crates/morm/src/pool.rs` (`Pool`'s `Drop`, `cancel_and_close`, `Share`)

**What's wrong.** R-0629 now says a request dropped mid-statement "keeps counting against the pool's `max` and the connection budget until it has closed". That stops holding once the pool closes. The budget share is a field of `Pool`, given back by `Drop` at once, while `cancel_and_close` may still be waiting for the connection to end. The cancel task also holds a clone of the `deadpool` pool, so the closed pool's idle connections stay open until it ends. The reaper is aborted, so nothing closes them meanwhile. A pool opened in that window gets the whole budget, so the process holds more server connections than the budget and doesn't warn. When the cancel works, the window lasts milliseconds. It lasts as long as the statement doesn't end, for example when a backend is slow to take the cancel. An app that rebuilds its `Db`, or a test that closes and reopens one (as step 10's tests now do), hits it.

**Evidence.** Probe E, on 18.6 and 17.11: 94 server connections against a budget of 92, with no warning.

**Effect.** The library behaves wrongly: the budget is exceeded silently. This is narrower than S11-1. Nothing is lost.

**Fix.** Keep the share alive until the last closing connection has ended. For example, hold the `Share` in an `Arc` and give each `cancel_and_close` task a clone. When the pool closes, also close its idle connections at once: `deadpool`'s `close()` in `Pool`'s `Drop` drops the idle objects and makes returning ones drop. Test it on a real server: close a pool while a dropped statement is still running, then open one that takes the whole budget. It must be lowered (with the warning) until the old connection has closed, and the app must never hold more server connections than the budget plus the 1 that question 1 allows.

### S11-9 · blocks · owner choice · R-0650, choice 23 · `crates/morm/src/pool.rs` (`Server::read`), `README.md`

**What's wrong.** Choice 23 makes `pg_control_system()` a requirement for opening any pool: if the role can't run it, `Db::connect()` fails. A plain login role can run it by default, but an administrator can `REVOKE` it, and a hosted Postgres may restrict or remove it. Then morm can't open a pool at all, only to work out its connection budget. What the user sees is `db error`. The cause, "permission denied for function pg_control_system", is visible only through `source()` or `Debug`, in a statement the user never wrote. The README doesn't mention it. The owner chose the key (S11-2 (a)), not what happens when it can't be read. That choice changes what users are told, so it needs the owner.

**Evidence.** Probe G, on 18.6 and 17.11.

**Effect.** It misleads the user: a pool that can't open, with an error that doesn't say why morm needs the function or how to proceed. Nothing is lost.

**Options.**

- (a) Keep the refusal, but make it clear. Return `Error::Config` naming the function, the role and the fix (`GRANT EXECUTE ON FUNCTION pg_catalog.pg_control_system() TO <role>`). Add a README notice: what morm reads at login and why, when the refusal happens, what you give up, and how to proceed. The budget is never shared wrongly.
- (b) Fall back to keying by the configured host list, with a loud warning at startup that names the function and says one server reached two ways may then get two budgets, plus a README notice. Pools always open. The budget can double again in that case, which is what S11-2 was about.
- (c) Fall back to one shared "unknown server" budget for every pool whose identity can't be read, with a loud warning and a README notice. Pools always open. Unknown servers are lowered together, so the budget is never exceeded, but separate servers may be lowered for nothing. A pool whose identity was read and a pool whose identity wasn't, reaching one server, would still get two budgets.

**Recommendation.** (a). It keeps S11-2's guarantee and choice 23's behaviour, and only fixes what the user is told. Add a test that revokes the function and checks the message.

### S11-10 · nit · PR body

"Requirements covered" still says `tests/tests/pool.rs` has "16 integration tests". Since fix 1 it has 19. The S11-1 paragraph says the connection "keeps its slot in `max`, and so in the budget". That doesn't hold once the pool closes (S11-8).
