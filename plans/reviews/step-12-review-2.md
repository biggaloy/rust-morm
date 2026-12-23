# Step 12, review 2 (a check): PR #23 at `255fe02`

A check under "Review cap", not a second deep review. Scope: the fix round's own changes since review 1's head, `git diff 52c0827 origin/step-12-hold-pooler` without what the merges of main brought (commits `0694d50`, `0ff69cc`, `e2cf003`, `2b9e471`). Read on the PR branch: `rules.md`, `contracts.md` (the `Db`, `HoldOptions`, `Held` and `Error` parts the fix touched), `steps/12-hold-pooler.md`; on `origin/main`: `reviews/step-12-review-1.md`, INDEX's "Step 12 built", "Step 12's review 1", "Step 12's review 1 choices" and "Step 12's fix round 1", and the PR body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 4 (S12-9 to S12-12). S12-9 and S12-10 are the serious ones, both on R-1303's promise that a listener learns when it may have missed notifications: a `notification()` call cut off at the wrong await swallows the loss, so the listener carries on, on a new session, never told (reproduced on 18.6 and 17.11); and the README's own recovery order, reload and then call `notification()` again, loses every notification sent between the reload and the new session's `LISTEN`. S12-11: dropping server notices (choice 16) removes, for every connection, the `WARNING`s and `NOTICE`s step 11's connections logged, and no later step reports them; a design question for the owner. S12-12: one line of `Held::open` marks a connection idle when `on_connect` left a statement running, so releasing it frees its slot while the session still runs (3 backends on a pool of `max = 2`).
- **Nits:** 1 (S12-13), for `plans/backlog.md`: step 11's flaky test is an earlier race in the test, not this PR.
- **Review 1's findings:** S12-1 to S12-6 are fixed as decided, and both questions are built as the owner answered; the details are below. S12-7 and S12-8 are queued, as the brief says.
- **Ready to merge apart from the open question?** No: S12-9, S12-10 and S12-12 need a focused fix and S12-11 the owner's answer; then review 3, as "Review cap" says. S12-9 and S12-10 would lose notifications and mislead a user, S12-11 would mislead one, and S12-12 makes the pool briefly exceed `max`; each finding says so.

## Review 1's findings and questions

- **S12-1 (R-0699): fixed.** `Held::open` now runs the server `SET`s, `on_connect` and every channel's `LISTEN` on a connection a `Taken` guard owns, and stores it in the hold only after `watch.adopt()`; any error or a dropped future leaves the hold with none, and the next use opens again. The connection `on_connect` runs on is a `Held` with `id: None`, whose `reopen` returns `ConnectionLost` instead of opening another, and a connection it lost is caught by `taken.object.is_none()`. A `LISTEN` that fails without ending the session is `Error::Postgres` and the connection is closed (`setup_error`, `Taken::drop`). The two tests (`a_reconnect_cut_off_part_way_never_leaves_a_half_set_up_session`, 49 delays and 13 with a second use beside it; `a_listen_that_fails_during_a_reconnect_leaves_the_hold_lost_and_the_next_use_retries`) check exactly that; both pass locally on 18.6 and 17.11.
- **S12-2 (R-0698): fixed.** From `take()` to the store, the connection is a `Taken`, whose drop calls `close()`: `Object::take` at once, or `cancel_and_close` with a statement in flight; never back to the pool. There's no await between `take()` returning and the guard being built. `a_connection_taken_for_a_hold_never_goes_back_to_the_pool` is review 1's probes B and C as a test, over TCP and a socket, and passes on both servers. (S12-12 is one wrong flag in the same function, not a pool leak.)
- **S12-3 (R-0696): fixed.** `driver_config` sets `tcp_user_timeout(60 s)` on every connection, unit-tested; a hold over TCP adds `SET tcp_user_timeout = 60000`, read back by the TCP hold test. That's the setting review 1's probe D showed clears the session in 56 to 66 s with a notification outstanding (`sc`); the PR body's own run of the same case (62 s, against over 400 s without it) agrees. Probe D wasn't rerun here.
- **S12-4 (R-1238): fixed** in the review's words; no code change, and `repo_policy.rs` still pins the 1.20.1 config without the key.
- **S12-5: fixed.** `contracts.md` gains `Db::release`, `HoldOptions::on_connect` with choice 1's signature, `Held`'s `listen`, `notification` and `release`, `Notification` and `Error::PoolClosed`; each matches the code (`conn.rs` line 527, `hold.rs`, `error.rs`).
- **S12-6 (R-0450): fixed.** `PoolBusy`'s doc comment and message name both causes; the message is unit-tested.
- **Question (a), owner's (a): built,** apart from S12-9 and S12-10. Every socket task drives the connection with `poll_message` and sends each notification to the hold that took it; `held.notification().await` returns them, in order (the test sends four and reads three, skipping the channel not listened on), and a query runs on the hold while a read waits, since `notification()` lets go of the hold's lock before it waits. `db.close()` ends a waiting listener: the stopped task's `Ending` sends `Closed`, the read returns `ConnectionLost`, and the next `PoolClosed`, tested.
- **Question (b), owner's (a): built.** `Error::PoolClosed` from a checkout (`take`, `pool_error`'s `PoolError::Closed`), `db.hold()` (`start_hold`) and a hold's reconnect (through `take`); the README says it never clears.

## The socket task's message loop

- **It can't stall queries.** The loop's only work per message is an `UnboundedSender::send`, which never waits; `poll_message` is what `Connection`'s own `Future` impl loops over, so requests and responses are driven exactly as before.
- **Memory:** a pooled connection's `notify` is never set, so a notification there is dropped; only a hold's connections queue, into the hold's one unbounded queue, the decided choice 15. Once the hold drops, its receiver goes and `send` fails silently, so nothing builds up after. One thing the README line doesn't cover: a hold that calls `listen` but never `notification()` (a session that `LISTEN`s for a reason of its own, or code written before R-1303) used to drop what arrived and now keeps all of it, without limit. That bears on the open question below.
- **What it drops:** `AsyncMessage` has two variants, `Notice` and `Notification`, so only notices are dropped. Whether that loses anything a user needs: S12-11.

## The fix's choices 15 to 18, the IDs and the contract

- **15 (unbounded queue):** sound as the recommended answer to the open question; S12-9's fix shouldn't change it.
- **16 (dropping notices):** not sound as a choice the fix can make alone: S12-11.
- **17 (the `Watch`):** sound. One `Arc` per connection as before, the notify sender set once before anything is sent, `adopt` and `ended` racing correctly on one atomic (a connection that closed during setup is never adopted and is `ConnectionLost` at once; one adopted always sends `Closed`, also when `db.close()` or the runtime stops its task, through `Ending`'s drop).
- **18:** the wording is for the owner, through INDEX.
- **R-0696, R-0698 and R-1238** say what the code does and nothing more. **R-0699** too. **R-1303** says the code returns `ConnectionLost` once on every loss "even if another use has reconnected", which the code doesn't do when a read is cut off (S12-9), and its "the next call reconnects" is what makes the README's order lose notifications (S12-10). **R-1304** says what's built (a hold's reconnect returning `PoolClosed` goes through the same checkout).
- **`contracts.md`:** accurate and short, about 120 tokens; step 41 at 99% (177,755 of 180,000).

## The flaky step 11 test

`a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends` counting 3 backends where 2 are expected is an earlier race, in the test, not this PR: S12-13.

## Checks run

- On `255fe02`: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and the plain form: 1304 requirements, 338 test obligations, 0 problems, both. `check_step_refs.py`: 217 pairs, 0 gaps. `budget.py`: 60 steps, 0 over the cap; step 41 at 99%, step 12 at 20%. `decisions_by_step.py`: 264 Decisions, 794 bindings, 0 gaps.
- **CI on `255fe02`:** push run 50212552282 and pull request run 50212560697, 26 jobs each, all green; no check run has an annotation, so no PgBouncer version was skipped.
- **Merging:** `git merge-tree` of `origin/main` (`5872a32`, five plan-only commits ahead) and the PR head is clean.
- **The PR body** is accurate, apart from what S12-9 to S12-12 change: its R-1303 row and question (a) bullet claim `ConnectionLost` once on every loss.
- **Local, offline, on throwaway servers under `~/.claude/scratch/s12r2`** (the test harness's own, started from `initdb`): `cargo test -p morm-tests --test hold --test pool`, on 18.6 and on 17.11: `hold` 18 passed and `pool` 22 passed on each (with my three probes in the same binary, 21).
- **My probes**, added to a copy of `tests/tests/hold.rs` in a scratch checkout of the PR head, never committed and since deleted:
  - **E: a read cut off around a loss.** A hold listening on `ch`; a read started under `timeout(50 ms + d)`, `d` swept from 0 to 10 ms in 25 µs steps; at 50 ms its backend terminated, and another use of the hold runs `SELECT 1` until one succeeds (the first gets `ConnectionLost`, the next reconnects). Whenever the read was cut off, a `NOTIFY ch, 'after'`, then a read. The read should return `ConnectionLost` (the loss not yet reported); it returned the notification, the loss never reported, at 154 of the 219 cut-off delays on 18.6 (64 of 168 in a first run) and 132 of 200 on 17.11, from 225 µs up.
  - **F: the README's order.** A listener gets `ConnectionLost`; it reloads through the pool; a `NOTIFY ch` is sent; it calls `notification()` again: nothing within 2 s, on both servers. The notification sent after the reload is lost.
  - **G: `on_connect` leaving a statement running.** `max = 2`, `max_holds = 1`; `on_connect` cuts `SELECT pg_sleep(3)` off after 50 ms with `timeout` and returns `Ok`; `held.release()`; two pooled checkouts at once; the app then has 3 backends on the server, one still in `pg_sleep(3)`, on both servers.

## Findings

### S12-9 · blocks · R-1303, R-0697 · `crates/morm/src/hold.rs` (`Held::notification`, `Held::lost`)

**What's wrong.** R-1303 and the README promise that a lost connection makes `notification()` return `ConnectionLost` once, "even if another use has reconnected", so a listener always learns it may have missed notifications. But the loss is consumed before the error is returned, with an await between them, so a `notification()` future dropped there (a `select!` with a shutdown or tick branch, a `timeout`, a cancelled task: the usual shape of a listener loop) loses the report, and the next call reads on the new session as if nothing happened. Two places:
- reading `Event::Closed` takes it off the queue, then `self.inner.lock().await` waits for the hold's lock, which another use holds while it reconnects or runs a query; cut off there, the `Closed` event is gone;
- finding the connection closed, it pushes the id onto `reported` (so the later `Closed` is skipped) and calls `lost()`, which takes the connection out of the hold and then awaits the socket task for up to 1 s; cut off there, the hold has no connection, the event will be skipped, and nothing reports the loss.
`ready()`'s `lost()` has the second window for every other use, from step 12's first build: a query cut off while `lost()` waits leaves the next use to reconnect silently, so a hold's session advisory lock or temp table is gone without the `ConnectionLost` R-0697 promises. The same fix closes both.

**Would it** lose data: yes, silently; a listener fanning notifications out (R-0688) misses those sent between the loss and the new session's `LISTEN` and never resynchronises. It misleads the user too, since the README says it can't happen.

**Evidence.** Probe E: the read returned the next notification instead of `ConnectionLost` at 154 of 219 cut-off delays on 18.6 and 132 of 200 on 17.11.

**Fix.** Make reporting a loss cancel-safe: when a loss is found (the `Closed` event read, or the connection found closed), record it in the hold under its lock, synchronously, before any await (for instance `Inner::unreported: Option<bool>` holding `recovery_conflict`), and clear it only in the same poll that returns `ConnectionLost`; while it's set, a use returns that `ConnectionLost` before anything else. In `lost()`, take the connection and set the mark before the wait for the socket task. Test: probe E as a test, asserting that after any cut the next read is `ConnectionLost` and only then notifications; and a query use cut off at swept delays while it finds a lost connection, the next use `ConnectionLost`.

### S12-10 · blocks · R-1303 · README ("Shutdown and held connections"), `Held::notification`'s doc comment

**What's wrong.** The README tells a listener that gets `ConnectionLost`: "reload what the listener serves, then call it again". But nothing listens until the call after reconnects and `LISTEN`s, so every notification sent between the reload and that `LISTEN` is lost, and the listener has no way to know: it reloaded, and the next notification looks like the stream resuming. A listener must subscribe first and reload after.

**Would it** lose data and mislead the user: an app that follows the README misses changes after every reconnect.

**Evidence.** Probe F: `ConnectionLost`, a reload through the pool, a `NOTIFY ch`, then `notification()`: nothing within 2 s.

**Fix.** Reword the README line and the doc comment to the safe order, and give the way to do it: after `ConnectionLost`, first make the hold reconnect with any use of it (a statement on `held`, such as `held.listen(channel)` again, re-subscribes every channel), then reload, then call `notification()`; notifications that arrive between are kept and may repeat what the reload read. R-1303's "the next call reconnects as R-0699 says and waits again" gets the same order. Test: the notification test's lost case does it in that order and asserts a `NOTIFY` sent right after the reconnecting use, before the reload, is read.

### S12-11 · blocks · owner · choice 16 · `crates/morm/src/connect.rs` (`drive`)

**What's wrong.** Until this fix, every connection's socket task awaited tokio-postgres's `Connection` future, which logs each server notice through the `log` crate at `info`. The new loop drops them, for pooled connections too, not just holds. So an app with a `log` logger (or `tracing`'s `log` bridge) no longer sees `RAISE WARNING` and `RAISE NOTICE` from its own functions and triggers, or the server's warnings (`there is no transaction in progress`, deprecations). Choice 16 says morm reports nothing before step 47, but step 47 (telemetry) has no rule for server notices either, so nothing in the plan brings them back. That's a gap for the owner, not a choice the fix can make, since it changes what step 11 shipped.

**Would it** mislead a user: warnings their own code raises vanish without a word. No data is lost.

**Options.**
- (A) Log notices at `info` through `log`, as before. `log` is already in the build through tokio-postgres, so no new crate, only a direct dependency, with its reason in the PR (`rules.md`).
- (B) Pass `WARNING` and above to morm's warning sink (`morm_core::warn`, which step 47 moves onto `tracing`), and drop the rest.
- (C) Drop them, with a README line saying morm never shows server notices, and step 47 gains nothing.

**Recommendation:** (A), which keeps step 11's behaviour and needs no plan change beyond the choice; (B) can come with step 47.

### S12-12 · blocks · R-0698, R-0629 · `crates/morm/src/hold.rs` (`Held::open`)

**What's wrong.** `open()` copies the setup hold's `in_flight` into `taken.in_flight`, then ends with `inner.in_flight = false;` when it stores the connection. When `on_connect` cut one of its own statements off and returned `Ok`, and the hold listens on no channel (a `LISTEN` would queue behind the statement and clear the flag truthfully), the hold holds a connection still running that statement, marked idle. Releasing or dropping the hold then takes it out of the pool at once instead of through `cancel_and_close`, so its slot is free while the session runs on, and the pool can open past `max` and the budget, which step 11's R-0629 rules out.

**Would it** make the library behave wrongly: briefly, past `max`, only in this case; no data lost.

**Evidence.** Probe G: 3 backends on a pool of `max = 2`, one still in `pg_sleep(3)`.

**Fix.** `inner.in_flight = taken.in_flight;`. Test: probe G as a test, asserting the app never has more than `max` backends and the statement is cancelled.

### S12-13 · nit · `tests/tests/pool.rs` (`a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends`)

**What's wrong.** The count that once saw 3 backends where 2 are expected comes right after `Db::options().min(1).max(4).connect()` is refused with `Error::Config`. `Pool::start` opens its first connection before `fit()` refuses, and on the refusal that connection is dropped back into a pool that is then dropped: it closes in the background, and its backend leaves `pg_stat_activity` only once the server has read the `Terminate` and exited, so an immediate count can still see it. That code is step 11's (`pool.rs` `start`, `fit`), and this PR changes nothing in how a connection closes (`poll_message` is what `Connection`'s own future loops over, and `Ending` only sends to a hold), so it's an earlier race, which a loaded machine shows.

**Fix.** Poll the count until it's 2, with a deadline, as the test already does for the old pool's idle connection above it. Queue it for the backlog, or fold it into this PR's next fix round since one runs anyway.

## Bearing on the owner's open question (c), the queue's bound

- A hold that `listen`s but never reads now keeps every notification; before R-1303 they were dropped. (A) needs its README line to say so, not just "one that stops reading".
- (B), dropping the newest when full and returning `ConnectionLost` next, fits the loss reporting that's there, but only once S12-9's fix makes that reporting cancel-safe; the overflow would set the same mark.
- (C) stalls the socket task, and with it every statement on that hold and the replies to them, so a slow listener blocks its own queries; it also hides the overflow from the listener.
- Nothing found argues against the recommendation, (A), with S12-9's and S12-10's fixes and the README line widened as above.
