# Step 15 focused check 6 (fix 5): PR #40, head `8243e3fc`

Independent checker; I didn't write the step or the fix. Scope: fix 5's own commits, `git diff 290d8ba3 8243e3fc`, without what the merge of `main` (`290d8ba3`) brought in. Read against `plans/reviews/step-15-check-5.md`, INDEX "Step 15's fix 5 (2027-01-02)" and the PR body's fix 5 section. `plans/models/` was not read or run.

**Verdict: PR #40 is ready to merge.** S15-37 to S15-40 are fixed, no rule was lost from step 14, and nothing blocks. One nit, in a unit test (S15-41).

It can't merge as it stands: merge `main` in first, which conflicts only in a generated file. See "Merging".

## Findings

### Blocking

None.

### Nits

- **S15-41: nit, tests only, `a_failed_describe_is_forgotten` (`lookup.rs`).** `Wire::forget` is right, but two parts of it can be undone with the test still passing:
  - **Only a statement that was sent has its name dropped.** With `forget` always dropping the newest name, a describe the driver never sent (a text holding a zero byte) drops the name of an earlier statement whose rows are still held.
  - **The names stay in order.** With `swap_remove` back in place of `remove`, a close during a failing describe makes `forget` drop another statement's name.
  - **Effect if either came back:** that earlier statement's close would go out under the driver's own name, where nothing of ours has that name. I found no wrong row it could cause.
  - **Fix, if the file is touched again:** describe the zero-byte text once more while `second` is held and assert that one name is left. The order needs a close between the `Parse` and its error.

## S15-37 to S15-40

Servers: throwaway Postgres 15.20, 16.16, 17.11 and 18.6, each direct and behind PgBouncer 1.20.1, 1.26.1, and 1.26.1 with `max_prepared_statements = 0`.

- **S15-37 is fixed.** I ran R-1316's order by hand through morm's own `wire.rs` on all 16 of those: describe inside a savepoint, `RELEASE`, then a watched `query_typed`.
  - **Right everywhere:** 20,000 rows of an enum, twice; a composite and an array of an enum; `pg_export_snapshot()`; an `INSERT .. RETURNING`, which ran once; commit and rollback; and a wrong statement's own error.
  - **Lookup statements:** a type first met after they were gone had them put back, and the run answered. Behind the 1.26.1 that keeps prepared statements, nothing needed putting back. After `DEALLOCATE ALL` in a function, both writes were committed. Nothing of the driver's was left on the session.
  - **The text's two reasons hold:** the table's lock was still held after the `RELEASE`, and no run met an unknown type.
  - **The old order** still fails with `26000` (18.6, all four ways).
- **S15-38 is fixed.** With the listed-names condition taken out of `remove`, both tests fail on 15.20, 16.16, 17.11 and 18.6, each with `26000`, and both pass with it back.
- **S15-39 is fixed.** With `forget` taken out, the unit test fails.
  - **Every describe behind a pooler goes through it,** in both caches modes and on each pass of the retry loop. A call dropped during its describe has its connection closed, as the PR says.
  - **Cost** (18.6, release build): after 20,000 failed describes a raw call takes 169 µs against 174 before them with the caches on, and 511 against 525 with them off.
  - **It drops no name still in use:** 36 random runs of the driver on 15.20 and 18.6, with failed describes among `COPY`, cancels, late closes and pipelined calls, were right and ended with no name left. The 60,000-stream property test from check 5 passes too.
- **S15-40 is fixed.** `Connector::watching`'s comment and R-1253's new exception say what the code does.

## Step 14's shorter text

I compared old and new sentence by sentence. **No rule is lost.** What was taken out is a reason, a history note, or stated elsewhere in the step:

| Taken out of | What | Still stated in |
|---|---|---|
| R-0716 | The four round trips' names; "the lookup's answer is never read" | The count stays; the rest was explanation |
| R-1245 | The second row is known by SQLSTATE and routine field | R-1245's opening |
| R-0718, cost | Later attempts parse and plan each statement | R-0718, "`.retry(n)`'s later attempts run unnamed" |
| R-0718, cost | The list of what PR #3 approved | The rules themselves, each in place |
| R-0982 | Which step takes an action | R-1270, "one step" and `finish_take` |
| R-0983 | "whatever its error" | "none is ever run again" has no exception |
| R-1246 | A request never reads `<n>` | R-1270 and R-0982, and a test |
| R-1246 | Runs are unnamed while an entry exists | R-1270's pending array and R-0718 |
| R-1246 | Never opens or discards a client connection | R-1246, "A stale session is never acted on pool-wide" |
| R-1262 | Defaults were the simulated values; why the old key is refused | A reason; the key's error is kept whole |
| R-1289 | Not changed at run time | R-1270's `servers` bit |

R-0716 gained a clause, that morm removes only the statements the session lists. That is S15-38's rule, now in the text. The reading list's shorter reasons mean the same. `manifest.json` matches the steps.

## Checks run

- **CI:** green on `8243e3fc`, 26 of 26 jobs on each of the two runs, push 53227651261 and pull_request 53227657244.
- **Suites, 15.20 to 18.6:** `pooler_reads` 8 of 8 behind 1.26.1 and behind 1.20.1; `unnamed` 12 of 12 direct; morm's unit tests 190 of 190.
- **Plan checkers:** `check_coverage.py` plain, with `--code`, and for step 15: 0 problems. `check_step_refs.py` and `decisions_by_step.py`: 0 gaps. `budget.py`: 0 over the cap.
- **The merge of `main` into the branch** (`290d8ba3`) differs from git's own only in the generated `decisions_by_step.md`.
- **The PR body** is accurate: the IDs it names, the 426 tokens, 179,958 with PR #49, and the CI runs.

## Merging

Tried in a scratch clone, against `main` at `8e31adb3`, PR #41 at `4aa6bf83` and PR #49 at `f904b976`.

- **`main`:** one conflict, `decisions_by_step.md`. Run `decisions_by_step.py` again.
- **PR #41:** clean.
- **PR #49:** `connect.rs`, `pool.rs` and `tests/Cargo.toml` conflict, as in check 5. Keep both sides: `drive` takes the place and the wire; after a caught lookup the socket is shut down before `drain(sock, limit, place)`. `tests/Cargo.toml` takes #49's line, which holds both feature lists.
- **PR #47:** clean. **PR #48** conflicts only in `tests/Cargo.toml`. I tried each of these two alone with PR #40, and ran no tests on them.
- **All of `main`, #41 and #49 together:** clippy has no warning, step 14 is at 179,958 of 180,000 and the plan checkers pass. On 15.20 to 18.6 every suite I ran passes: the pooler job's, behind 1.26.1 and 1.20.1, and `unnamed`, `pool`, `statements` and #49's `slow_exits` direct. `a_login_cut_off_counts_until_its_process_has_ended`, which failed in check 5 at #49's older head, passes now.
- **42 tokens are left in step 14** after that, so the next change to it has to shorten something.
