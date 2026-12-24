# Step 29, focused check 4 (fix 3): PR #32 at `3f8e153`

This is the focused check of step 29's fix 3 on PR #32, branch `step-29-schema-ir`, head `3f8e153`. Scope: only what `git diff 6bf52ae origin/step-29-schema-ir` touched.

**Read on `origin/main` (`4bc2ce5`):** `plans/reviews/step-29-review-3.md`, INDEX Decisions "Step 29's review 3" and "Step 29's review 3 choice", and `plans/briefs/step-29-fix-3.md`.

**Read on the PR branch:** R-0543 and R-0595 (step files and `manifest.json`), the changed code, test, README and test-helper lines, the `Scratch` API they name, and the PR body's "Fix round 3" section (choices 20 and 21). `plans/models/` wasn't read or run.

## Summary

**Blocks: 2 (S29-21, S29-22).** Both are narrow and cheap to fix.

- **S29-21 behaves wrongly, narrowly.** Choice 20's check turns the panic into an error only where the bytes aren't UTF-8. Where a non-ASCII name's bytes in the session's encoding happen to be valid UTF-8, the reader returns the wrong name with no error. I reproduced it on 18.6: a schema `Ã©` read as `é` under `client_encoding = LATIN1`. Pinning `client_encoding` reads it right. This needs a choice (see the finding).
- **S29-22 behaves wrongly, narrowly; wording only.** R-0595's new wording runs the work in a spawned task, but it doesn't say to abort that task on a timeout or Ctrl-C before `finish`. Dropping or leaving a `JoinHandle` doesn't cancel the task. Built the natural way, a Ctrl-C leaves a temporary database. I reproduced it on 18.6. Nothing is lost: the sweep drops it an hour later.

**Nits: 1 (S29-23),** for `plans/backlog.md`.

**Everything else in fix 3 is sound:**

- **S29-17:** fixed apart from S29-22. R-0595 names `Scratch::sweep()` and `Scratch::finish()`, one `Scratch` per run, the spawned task and a panic. R-0543 is accurate. The README line matches. `manifest.json`'s `text` and `block` match the step files for both IDs.
- **S29-18:** fixed. `read_in`'s doc, its "use this when" line and the README all say a cancel leaves the pinned settings in force until the transaction ends, so roll it back.
- **S29-19:** fixed as worded. Every `Reader` query goes through `rows()`, and `settings()` checks its row too. All-ASCII reads in LATIN1 work. The new test proves the error. S29-21 is the case it leaves.
- **S29-20:** fixed.

**Is PR #32 ready to merge?** Not yet. S29-22 needs a wording fix in R-0595. S29-21 needs the owner's choice, then a short fix. After that, a focused check on those lines.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 29 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems: on the PR head, and on the head merged with `origin/main` at `4bc2ce5` |
| `check_coverage.py` (plain) | 0 problems, both trees |
| `check_step_refs.py` | 0 gaps, both trees |
| `decisions_by_step.py` | 0 gaps: 378 Decisions on the PR head, 405 merged. The PR body's "404 merged" was before `4bc2ce5`. |
| `budget.py` | 0 over the cap, both trees. Step 41 is at 177,763 merged, of 180,000. |
| CI on `3f8e153` | green: push run 51610528689 and pull-request run 51610541640, 26 of 26 jobs passed in each |
| Merge with `origin/main` (`4bc2ce5`) | clean (`git merge-tree`, and a local merge) |
| Local tests | throwaway Postgres 18.6, `cargo test -p morm-migrate --all-features --test catalog`: 11 passed, the new test among them. 17 wasn't available locally; CI ran 15 to 18. |

## Fix 3, finding by finding

### S29-17: fixed, apart from S29-22

- **R-0595 (step 32):** says one `Scratch` for the whole run, and gives the reason (`finish` waits only for its own `Scratch`'s drops). It calls `Scratch::sweep()` at start, runs the work in a spawned task and awaits its handle, which catches a panic. It then awaits `Scratch::finish()` on every path: an error, a timeout, a panic and Ctrl-C through a handler. Both calls exist with these names in `scratch.rs`. Missing: aborting the task on a timeout or Ctrl-C, which is S29-22.
- **R-0543 (step 29):** "which only a killed process leaves" is gone. The new list says what can leave one: a kill, a failed drop, or a panic outside the awaited task. It's accurate against `scratch.rs`: `finish` returns `Error::ScratchLeft` for a refused drop, and a guard dropped as the runtime shuts down is cancelled.
- **`manifest.json`:** `text` and `block` match the step files for R-0543 and R-0595.
- **README:** the scratch line now names a panic and a refused drop, which matches R-0543. Choice 21 is sound.

### S29-18: fixed

- **`read_in`'s doc:** says a dropped future leaves `PINNED`, `TimeZone = UTC` and an empty `search_path` among them, in force in `tx` until it ends. It says a caller that cancels rolls `tx` back. This matches the code: the restore runs only after the read's future has been polled to the end.
- **README:** a line under "The scratch server" says the same, and adds that timestamps read and written in that transaction would be in UTC. The "use this when" line for `catalog::read_in(&tx)` says to roll `tx` back after a cancel, and points to `catalog::read` otherwise.

### S29-19 (choice 20): fixed as worded, but see S29-21

- **Coverage:** every `Reader` query goes through `rows()`, which now calls `checked`. `settings()` checks its one row too. `set()` reads no values. No other `row.get` in `catalog.rs` reads a row from anywhere else.
- **What `Utf8` checks:** it accepts every type and returns `Ok` for `NULL`. It decodes, as `&str`, every type that `&str` accepts (`text`, `varchar`, `bpchar`, `name`, `unknown`, and `citext` and the `ltree` types by name). It decodes arrays of those as `Vec<Option<&str>>`. Those are exactly the types the reader's `String` and `Vec<String>` gets decode. So a `row.get` that would have panicked on bad UTF-8 is now `Error::Postgres` before any get runs.
- **A failed check doesn't abort the transaction:** it's a client-side decode error, so `read_in`'s restore still runs, and `read`'s transaction is rolled back when dropped.
- **ASCII is still read:** a probe read a schema with ASCII names, a `text` default and a `text[]` column under `client_encoding = LATIN1`. The result was equal to the UTF8 read.
- **The new test** (`a_session_that_sets_its_own_client_encoding_gets_an_error_not_a_panic`, `covers: R-0546`) passes on 18.6. It proves the `café` case gives `Error::Postgres` and the session reads again afterwards. It doesn't cover names whose bytes in that encoding are valid UTF-8 (S29-21).
- **The doc** ("Text the server sends that isn't UTF-8 ... is `Error::Postgres`, never a panic") is true as written.

### S29-20: fixed

The test helper's module doc names the `de_DE.UTF-8` locale, the test that needs it (catalog's `lc_monetary` case, `catalog.rs:1117`), and the `localedef` command. That command is the one the test's failure message and all four workflow steps use. The doc also says a throwaway server needs the locale on the host.

## Findings

### S29-21: blocks (behaves wrongly, narrowly; needs a choice). A session in another `client_encoding` can read a wrong name with no error

- **ID:** R-0546 (choice 20)
- **File:** `crates/morm-migrate/src/catalog.rs` (`checked`, `PINNED`)
- **What's wrong:**
  - Choice 20 checks that the bytes are UTF-8. That catches a name whose bytes in the session's encoding aren't valid UTF-8.
  - It can't catch a name whose bytes in that encoding happen to be valid UTF-8 for other text.
  - Under `client_encoding = LATIN1`, a schema named `Ã©` is sent as `C3 A9`, which is UTF-8 for `é`. The reader returns a schema named `é`, with no error.
  - The same holds for any non-ASCII name, default, comment or definition text whose encoded bytes form valid UTF-8, and in other single-byte encodings too.
  - A fingerprint or diff read through `catalog::read` or `read_in` on such a session is then quietly wrong.
- **Evidence:** throwaway Postgres 18.6, in an uncommitted probe test in `tests/catalog.rs`:
  - `CREATE SCHEMA "Ã©"` read under UTF8 gave `["public", "Ã©"]`.
  - After `SET client_encoding = 'LATIN1'`, `catalog::read` returned `Ok` with schemas `["public", "é"]`.
  - With `("client_encoding", "UTF8")` added to `PINNED` locally, the same read returned `["public", "Ã©"]`, and the `café` read returned `Ok` with `café`. The server sends UTF-8 from the next statement on, and `read_in`'s restore puts the session's encoding back.
  - The only other test that changed was `every_printing_setting_set_otherwise_reads_the_same`, which checks it tests every pinned setting.
- **Effect:** narrow. It needs a session that changed `client_encoding` away from the UTF8 the driver sets, plus a name or text whose encoded bytes form valid UTF-8. The user's own text queries on that session decode the same wrong way, as the review-3 reviewer noted. But the reader is what feeds fingerprints and diffs, and the error-or-wrong outcome turns on byte patterns.
- **Fix (owner's choice):**
  - **(a) Recommended:** add `("client_encoding", "UTF8")` to `PINNED`, so the reader always reads UTF-8 and restores the session's value. Keep the `checked` call as a second guard. Add it to R-0546's pinned list, `PINNED`'s doc, the `every_printing_setting...` test's list and `read_in`'s doc. Change the new test so a `café` read under LATIN1 reads `café` (and an `Ã©` read reads `Ã©`). R-0546's text changes, which is why this is a choice and not just a fix.
  - **(b):** keep choice 20. `read_in`'s doc and the README say loudly that a session whose `client_encoding` isn't UTF8 can get wrong names, not only an error, and must be set back to UTF8 before a read.

### S29-22: blocks (behaves wrongly, narrowly; wording only). R-0595 doesn't say to abort the spawned task on a timeout or Ctrl-C

- **ID:** R-0595 (step 32)
- **File:** `plans/plan-approved/steps/32-proof-files.md`, `tools/manifest.json`
- **What's wrong:**
  - Before fix 3, R-0595 had the work run in `main`'s own future. A timeout or Ctrl-C `select!` there dropped the work, so its `ScratchDb` guards dropped and left their drops for `finish`.
  - Fix 3 moved the work into a spawned task. Dropping or leaving a `JoinHandle` doesn't cancel that task.
  - So the natural build leaves the guards alive while `finish` runs: `select!` over the handle and `ctrl_c()`, then `scratch.finish().await`. `finish` finds nothing to wait for and returns. `main` returns and the runtime shuts down, which cancels both the task and the drop its guard then spawns.
  - Read literally ("awaits that task's handle ... on every path"), the text instead waits for the work to end, so Ctrl-C wouldn't stop the run.
  - Either way, the text doesn't tell step 32 to abort the task (`JoinHandle::abort()`) and await its handle before `finish`. Only that drops the task's guards in time.
- **Evidence:** throwaway Postgres 18.6, an uncommitted probe in `tests/scratch.rs`, run as `a_run_that_times_out` runs it:
  - **The setup:** a current-thread runtime spawns `chain_schema(&slow_chain())` (a 3 s `pg_sleep`) in a task. It `select!`s that handle against a 500 ms sleep that stands in for Ctrl-C, then awaits `scratch.finish()` (`Ok`) and drops the runtime.
  - **Without an abort:** 4 s later, `pg_database` held 1 `morm_scratch_*` database of the probe's role.
  - **With `handle.abort()` and the handle awaited before `finish`:** it held 0.
  - The probe's leftover was dropped, and the server was deleted with it.
- **Effect:** a `makemigrations` that a user times out or Ctrl-Cs mid-run leaves a temporary database until a later run's sweep, an hour or more later. This is the same kind of effect as S29-17. Nothing is lost, but it contradicts R-0543.
- **Fix (wording):** in R-0595, say that on a timeout or Ctrl-C, `makemigrations` aborts the task (`JoinHandle::abort()`) and awaits its handle, so the task's temporary databases are handed to the cleanup, before it awaits `Scratch::finish()`. Alternatively, keep the timeout inside the task. Update `manifest.json`'s `text` and `block`.

### S29-23: nit. `Scratch::sweep`'s doc still says only a killed process leaves a database

- **ID:** R-0543
- **File:** `crates/morm-migrate/src/scratch.rs` (`sweep`'s doc, "They're what a process killed where no destructor runs ... leaves")
- **What's wrong:** S29-17 corrected the same claim in R-0543's text: a refused drop or a panic outside the awaited task leaves one too. The rustdoc wasn't touched by fix 3 and still gives the old reason.
- **Fix:** say "what a killed process, a drop that failed, or a run that didn't await `finish` leaves", as R-0543 now does.

## Cleanup

- **The server:** throwaway Postgres 18.6, started by the test helper under `~/.claude/scratch/c294/` (worktree paths are too long for its socket). It was stopped and deleted at the end of each test process, and the directory was removed.
- **Build output:** `CARGO_TARGET_DIR` was in the worktree's `.claude/scratch/` and was deleted.
- **Probes:** they lived in uncommitted edits to `tests/catalog.rs`, `tests/scratch.rs` and, for S29-21's pin, `src/catalog.rs`. All were reverted with `git checkout`.
- **The PR branch:** nothing was pushed to it.
