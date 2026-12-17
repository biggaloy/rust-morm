# Step 11, review 3 (a check): PR #15 at `180b4d8`

Independent check of step 11's fix round 2 (`morm::Pool`), PR #15, branch `step-11-pool`, head `180b4d8`. This is the last review under "Review cap". Scope: `git diff 7308fb4 origin/step-11-pool`, which is the four fix commits `5b439d9` to `180b4d8`. They touch `crates/morm/src/pool.rs`, `tests/tests/pool.rs`, `README.md`, step 11's R-0629 and R-0650, and `manifest.json`.

What I read:

- On the PR branch: `rules.md` and `steps/11-pool.md`. I also read `deadpool` 0.13.1's `close()` and `resize()`.
- On `origin/main` (`9296f72`): `plans/reviews/step-11-review-2.md`, INDEX's "Step 11's review 2" and "Step 11's review 2 choices" entries, and the PR body.

I didn't read or run `plans/models/`.

## Summary

- **Blocks:** 1.
  - S11-11: the S11-9 refusal names `pg_control_system()` and its `GRANT` whenever the startup statement fails with `42501` or `42883`, even when the server refused a different function. The statement also runs `current_setting`. If that is revoked, the error tells the user to grant `pg_control_system()`. Granting it changes nothing, and the user gets the same error again. This misleads a user. Nothing is lost, and the budget is not affected.
- **Nits:** none.
- **Fixed as decided:**
  - S11-8, in full, including when tasks are stopped and the runtime shuts down.
  - S11-9 (a), for the two identity functions it was decided for. S11-11 is a gap at its edge.
- **Ready to merge, apart from taking main in and the open question?** No. S11-11 needs a focused fix with a focused check. It changes what users are told, and it would mislead a user, so under "Review cap" item 5 it goes to the owner: fix it now, or queue it with a loud README notice.

## What holds

### S11-8, on real servers

All runs were on 18.6 over a socket and 17.11 over TCP, with the same results on both.

**How the code does it.**

- `Pool.share` is now an `Arc<Share>`, and each `cancel_and_close` task holds a clone. Inside the task, `_share` is declared before the `Closing` guard, so the guard drops first. The connection leaves the pool first, and only then does the share go back. This holds both when the task ends and when the task is dropped.
- `Pool`'s `Drop` aborts the reaper and calls `deadpool`'s `close()`. That is `resize(0)`, which drops every idle slot, followed by closing the semaphore.
- After `close()`, the cancel task still uses `pool.manager()` and `Object::take`. Both work on a closed pool.
- A `Pooled` borrows its `Pool`, so a pool can't close while a checkout is held.

**The PR's own test.** `a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends` passed, along with the rest of `--test pool --test config` (21 and 19 passed). It stands in for a stuck backend with a PL/pgSQL loop that ignores cancels until an advisory lock is free. That is sound: catching `query_canceled` keeps the backend alive through every cancel, and the outer loop catches a cancel that lands between the inner blocks.

**My own probe H, closing a pool mid-cancel.** This is review 2's probe E repeated on the fix. It is a test file in the worktree, deleted before this commit and never pushed. Budget 92. To make the backend unable to take the cancel, I sent `SIGSTOP` to it during `pg_sleep(30)`, then let the timeout drop the request.

1. `drop(old)` returned in about 45 µs. 300 ms later, the only backend left was the stuck one. The idle connection had closed at once.
2. A new pool with `min = max = 92` opened at `(1, 1)` with the lowering warnings and the loud over-budget warning. Before the fix it opened at `(92, 92)`.
3. A third pool was refused with `Error::Config` naming "a pool with no name".
4. The app held 2 server connections, against a budget of 92. Two seconds later it still held 2.
5. After `SIGCONT`, the backend ended in about 0.5 ms. Once the next pool closed, a pool got the whole budget back within 4 ms.

Before the fix, this probe showed 94 connections against a budget of 92.

**My own probe I, runtime shutdown after the pool closed.** Same setup, but in a runtime of its own. With the backend stopped, the dropped request's task still running and the pool closed, I dropped the runtime.

- Dropping the runtime took 107 to 148 µs and didn't hang.
- A pool opened afterwards got the whole budget, `(1, 92)`, so the share was given back and nothing leaked.
- The stopped backend still showed in `pg_stat_activity` until `SIGCONT`, then ended in under 1 ms.
- The runtime's shutdown dropped the connection's task, so the app's socket had already closed. The app no longer holds that connection; the backend just hasn't exited yet. Fix 1 has the same behaviour on shutdown (review 2's probe F), and the decision doesn't ask for more.

**Shares are never leaked.** A failed warm start or a refused identity read drops the `Pool`, which closes it. I checked this for the refusal: after it, the role had 0 backends (probe J).

### S11-9 (a), for the two identity functions

- When `pg_control_system()` or `pg_is_in_recovery()` is revoked, the error is `Error::Config`. Its message:
  - says why morm runs the function;
  - names the function, and the role quoted by `quote_ident`;
  - gives the exact `GRANT`;
  - ends with the server's message and code.

  `Display` shows all of this, after `configuration:`. The PR's test checks it for each function. My probe J revoked both at once: the error names `pg_control_system`, the one the server refused first. After both were granted back, the pool opened.
- The README notice is loud. It is a block quote like its neighbours, with a bold title and the four parts: what it does, when it's right, what you give up, and how to proceed. Its "use this when" line gives the grant for either function.

### The fix's choices

- **25:** sound for the two identity functions. `42883` is treated like `42501`. The function is picked by its name in the server's message, and an identifier isn't translated, so this still works under a non-English `lc_messages`. But for any other function in the statement, the rule falls back to `pg_control_system`: S11-11.
- **26:** consistent with `contracts.md`, where `Config { message: Cow<'static, str> }` has no source field.
- **27:** sound. `quote_ident(current_user)` gives the role the way the `GRANT` needs it, with `<role>` if that read fails too. The follow-up statement runs over the simple protocol, so it also works behind PgBouncer in transaction mode.
- **28:** sound, as described under S11-8.

### The open question

This is the owner's question; these points bear on it.

- `Error::Postgres` displays as just `db error`, as review 2 showed. So the message text is the only place a plain `{}` or log line shows the server's reason. (a) keeps that. (b) would also need the text to include it.
- What (a) gives up: code can't match the `SqlState` through `source()`. The only code that can be returned is one of the two the refusal itself catches, and the text carries it.
- S11-11's fix works under either answer.

### Changed IDs

- R-0629 adds only "even if the pool closes first".
- R-0650 adds only the two decided sentences: a closing pool's idle connections and share, and the refusal naming the grant.
- Everything earlier in both is unchanged, word for word. `manifest.json` matches the step file.
- R-0650's new sentence says "names the function", which S11-11 shows doesn't hold for every function the statement runs.

### Earlier work

- **No regressions.** The whole `morm-tests` suite passed on 18.6 (socket) and 17.11 (TCP), including step 10's `config` tests.
- **Shutdown path.** The comment on `pool_error` changed, but `PoolError::Closed` still can't reach a user: nothing checks out of a dropped pool.

## Checks run

**On `180b4d8`:**

- `check_coverage.py --step 11 --code crates tests benches fuzz .github` and the plain form: 1301 requirements, 337 test obligations, 0 problems, both.
- `check_step_refs.py`: 217 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap.
- `decisions_by_step.py`: 230 Decisions, 0 gaps.

**CI on `180b4d8`:** green in both runs, every job:

- push 50023308590, on attempt 2 (the PR body explains the `msrv` rerun);
- pull_request 50023318810;
- jobs: fmt, clippy, msrv, doc, unit, features, coverage, trybuild, `old-server`, `pooler`, and integration on 15 to 18 over TCP and a socket.

**Local runs:** on throwaway servers started by the test harness under `~/.claude/scratch/s11r3`, offline, with the target directory in this worktree's scratch.

- `--test pool --test config`: 21 and 19 passed on 18.6 (socket) and on 17.11 (TCP).
- The whole `morm-tests` suite passed on both.

**Merging with main.** GitHub reports PR #15 as `CONFLICTING`. I tried the merge locally on a scratch branch, not pushed and since deleted.

- The only conflicts are in `crates/morm/Cargo.toml` and `Cargo.lock`: step 05's `chrono` and this PR's `deadpool` were added at the same place. Keeping both resolves them, and `cargo metadata --locked` accepts the lockfile.
- Everything else merged cleanly, including `contracts.md`, `manifest.json`, `lib.rs` and `tests/Cargo.toml`.
- Checkers on the trial merge:
  - `check_coverage.py`, both forms: 1302 requirements, 338 test obligations, 0 problems.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 0 over the cap. 14-statements is at 171,223 (95%) and 41-rolling at 177,164 (98%).
  - `decisions_by_step.py`: 241 Decisions, 752 bindings, 0 gaps. Its regenerated `decisions_by_step.md` was identical to main's.
- The whole `morm-tests` suite also passed on the trial merge, on 18.6 (socket) and on 17.11 (TCP). That includes step 05's new tests and this step's `pool` (21) and `config` (19).

**PR body:** accurate for fix 2, except that choice 25 says "the server's message says which function, and the error names that one". That holds only for the two identity functions (S11-11).

## Findings

### S11-11 · blocks · R-0650, S11-9 (a), choice 25 · `crates/morm/src/pool.rs` (`identity_error`)

**What's wrong.** The startup statement runs three functions: `current_setting` (twice for one argument, once for two), `pg_control_system()` and `pg_is_in_recovery()`. `identity_error` turns any `42501` or `42883` from that statement into the identity refusal. It names `pg_is_in_recovery` if the server's message contains that name, and `pg_control_system` otherwise. So when an administrator has revoked `current_setting(text)`, which they can do just as they can revoke the identity functions, the user is told:

- "this role can't run pg_catalog.pg_control_system()";
- to run `GRANT EXECUTE ON FUNCTION pg_catalog.pg_control_system() TO …`, which the role already has.

Making that grant changes nothing, and the next attempt fails with the same text. Only the trailing "(the server said: permission denied for function current_setting (42501))" shows the real cause, and it contradicts the sentence before it. R-0650 says the error "names the function", and choice 25 says it names the one the server refused. Neither holds here.

**Evidence.** Probe J, on 18.6 and 17.11, ran `revoke execute on function pg_catalog.current_setting(text) from public`, then `Db::connect_as("plain")`. The result was:

`Config { message: "this role can't run pg_catalog.pg_control_system(), … GRANT EXECUTE ON FUNCTION pg_catalog.pg_control_system() TO morm_pool_plain; (the server said: permission denied for function current_setting (42501))" }`

**Effect.** It misleads the user: the error names the wrong function and a fix that does nothing. The library still refuses correctly, so it doesn't behave wrongly otherwise, the budget is unaffected, and nothing is lost. This is narrow: it needs `current_setting` revoked, which is rarer than revoking the identity functions.

**Fix.** Name the function the server actually refused, from the functions the startup statement runs. For example, match the server's message against each of `current_setting`, `pg_control_system` and `pg_is_in_recovery`, with the `GRANT` for that function. For `current_setting`, use the signature or signatures that were revoked. If the message names none of them, say plainly that the startup statement was refused and quote the server, without naming a function or a grant. The reason given ("to tell which server a pool reaches") fits only the identity functions; for `current_setting` it is reading `max_connections` and the reserved slots for the budget. Extend `a_role_that_cant_read_the_servers_identity_is_refused_naming_the_grant`, or add a test, so that it revokes `current_setting(text)` and checks the message names it. Then correct choice 25's wording in the PR body. The README notice can stay about the identity functions, or say that the same holds for `current_setting`.
