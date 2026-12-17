# Step 11, focused check 4 (fix 3): PR #15 at `8da13c3`

Independent focused check of step 11's fix 3 (`morm::Pool`), PR #15, branch `step-11-pool`, head `8da13c3`. I didn't write it. Scope, under "Review cap":

- `git diff 180b4d8 origin/step-11-pool`, limited to what fix 3 changed: commits `75c3fbf` to `8da13c3`. They touch `crates/morm/src/pool.rs`, `tests/tests/pool.rs`, `README.md`, R-0650 and `manifest.json`.
- The merge of main, `63d07fa`.

What I read: on `origin/main` (`3bf638b`), `plans/reviews/step-11-review-3.md`, INDEX Decisions "Step 11's review 3 choices" and `plans/briefs/step-11-fix-3.md`; on the branch, R-0650; and the PR body's "Fix 3" section. I didn't read or run `plans/models/`.

## Summary

- **Blocks:** none.
- **Nits:** 1, S11-12 (a record in the PR body).
- **S11-11:** fixed as decided, on 18.6 and 17.11.
- **The merge of main:** keeps both sides and nothing more.
- **Ready to merge:** yes. CI is green on `8da13c3`, every check passes, and GitHub reports PR #15 as `MERGEABLE` / `CLEAN` against `origin/main`.

## S11-11, on real servers

**How the code does it.** `identity_error` still catches only `42501` and `42883`.

- `refused_function` picks the function from the server's message, among `pg_is_in_recovery`, `pg_control_system` and `current_setting`.
- If the message names one, a follow-up statement reads two things: the role, through `quote_ident(current_user())`, and `has_function_privilege(to_regprocedure(...), 'EXECUTE')` for each `current_setting` signature.
- `refusal` builds the text:
  - for an identity function, its own reason and `GRANT`;
  - for `current_setting`, the budget's reason and a `GRANT` for each signature the role isn't shown to be able to run;
  - when the message names none of the functions, the server's message alone, with no `GRANT`.
- The login statement runs exactly these functions: `current_setting` with one argument twice and with two once, `pg_control_system()` and `pg_is_in_recovery()`. So the list is complete.

**Probe K (mine).** A local test, appended to `tests/tests/pool.rs` in my worktree only, then restored and never pushed. For each case it:

1. revokes the function from `PUBLIC`;
2. opens a pool as `morm_pool_plain`;
3. runs every `GRANT` the refusal names, exactly as written;
4. tries again, until the pool opens or the refusal names no usable grant;
5. puts everything back.

It ran on 18.6 over a socket and on 17.11 over TCP, with the same results on both:

| Case | Revoked from `PUBLIC` | What the refusal named | After running its grants |
|---|---|---|---|
| A | `pg_control_system()` | only that function and its `GRANT` | opened |
| B | `pg_is_in_recovery()` | only that function and its `GRANT` | opened |
| C | `current_setting(text)` | only `(text)` and its `GRANT` | opened |
| D | `current_setting(text, boolean)` | only `(text, boolean)` and its `GRANT` | opened |
| E | `current_setting(text)` and `pg_control_system()` | `current_setting(text)` first, then `pg_control_system()` | opened after both grants |
| F | `current_setting(text)`, plus the follow-up's `has_function_privilege(oid, text)` and `quote_ident(text)` | `current_setting`, both signatures, `TO <role>` | not tried (`<role>` is a placeholder) |
| G | `USAGE` on schema `pg_catalog` | no function and no `GRANT`, only "the server said: permission denied for schema pg_catalog (42501)" | not applicable |

Every refusal ended with the server's own message and code.

**What this shows:**

- Each function the login statement runs gives a refusal that names exactly that function, with a `GRANT` that works (A to E).
- When more than one function is revoked, each refusal names the next one, and the grants in turn open the pool (E).
- If the follow-up statement fails, it doesn't hide the cause (F). The function named still comes from the first error's message. The fallback names both signatures and the placeholder `<role>`. That is as choice 29 and the unit test say, and it is still true and actionable.
- A message that names none of the functions gives no grant (G).

**The PR's own tests.**

- The unit test `the_refusal_names_the_function_the_server_refused_or_no_grant_at_all` passed, along with morm's other 58 unit tests.
- The real-server test `a_role_that_cant_read_the_budget_is_refused_naming_current_setting_not_an_identity_function` passed in `--test pool` (22 passed) on both servers. So did review 2's identity-function test.

## Choices 29 and 30, R-0650 and the README

- **Choice 29 is sound.** The server's message doesn't give the signature, so reading `has_function_privilege` is the only way to name the right one. The follow-up runs only when a function is named. It uses the simple protocol and only `pg_catalog` functions, and its failure is absorbed by `.ok()` (probe F).
- **Choice 30 is sound as a design:** the text is built by a pure function, and every case is unit-tested. But its record says a message naming none of the functions "can't be caused on a stock server". Probe G causes one. See S11-12.
- **R-0650's new sentence** says what the code does:
  - the three functions;
  - "names the function the server refused and the `GRANT EXECUTE` that fixes it";
  - the server's own message;
  - no grant when the message names none of them.

  `manifest.json`'s `text` and `block` match the step file word for word. No new IDs.
- **The README notice** stays loud, with the same four parts. It adds `current_setting(text)` and `(text, boolean)`, why morm runs them, and the no-grant case. Its "use this when" line now lists `current_setting(text)`. That line doesn't mention `(text, boolean)`, but it says "whichever it names", and the refusal always gives the exact statement, so it doesn't mislead. Its title still names only `pg_control_system()`; the body covers the rest. Neither of these is a finding.

## The merge of main (`63d07fa`)

- **Parents:** `180b4d8` (the branch) and `3a79066` (main at the time).
- **The combined diff** (`git show --cc`) has hunks only in `Cargo.lock` and `crates/morm/Cargo.toml`. Every other file takes one side unchanged.
- **Against an automatic merge:** I compared `63d07fa`'s tree with `git merge-tree --write-tree 180b4d8 3a79066`. They differ only in the conflict markers of those two files. The resolution keeps step 05's `chrono` (dependency and comment) and this step's `deadpool` (dependency and comment) side by side. Nothing else was edited in the merge.
- **The lockfile:** keeps both `"chrono"` and `"deadpool"` in morm's dependencies.
- **No regressions.** The whole `morm-tests` suite and morm's unit tests passed on `8da13c3`: 173 tests on each of 18.6 (socket) and 17.11 (TCP), 0 failed. They include step 05's `model_types`, `no_alloc` and `models` tests and step 10's `config` tests.
- **Against today's `origin/main` (`3bf638b`):** `git merge-tree` reports no conflicts, and GitHub reports `MERGEABLE` / `CLEAN`.

## Checks run

**Plan checkers, on `8da13c3`:**

- `check_coverage.py --step 11 --code crates tests benches fuzz .github` and the plain form: 1302 requirements, 338 test obligations, 0 problems, both.
- `check_step_refs.py`: 60 steps, 217 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap.
- `decisions_by_step.py`: 246 Decisions, 759 step bindings, 0 gaps.

**CI on `8da13c3`:** green, both runs, every check (38 successful). Push run 50033348230, pull_request run 50033357250.

**Local runs:** throwaway servers started by the test harness, with `TMPDIR` under `~/.claude/scratch/s11c4`. Offline build, with the target directory in this worktree's scratch. The 17.11 server came from `/opt/pgsql-17/bin`.

## Findings

### S11-12 · nit · choice 30 · PR body, "My own choices (fix 3)"

**What's wrong.** Choice 30 says a message naming none of the startup statement's functions "can't be caused on a stock server, so it's tested there only" (that is, only by the unit test). It can be caused: `REVOKE USAGE ON SCHEMA pg_catalog FROM PUBLIC` makes the login statement fail with "permission denied for schema pg_catalog (42501)".

**Evidence.** Probe G, on 18.6 and 17.11. The code does the right thing: it quotes the server and names no grant. So only the record is wrong.

**Effect.** None on behaviour. The library refuses correctly, nothing is lost, and the user isn't misled. The claim is in the PR body only.

**Fix (backlog).** Correct choice 30's wording. Optionally, add a real-server case to the `current_setting` test that revokes `USAGE` on `pg_catalog`, opens the pool, grants it back, and checks the message has no `GRANT`.
