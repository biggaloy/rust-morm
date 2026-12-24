# Step 29, focused check 5 (fix 4): PR #32 at `3728c59`

This is the focused check of step 29's fix 4 on PR #32, branch `step-29-schema-ir`, head `3728c59`. Scope: what `git diff 3f8e153 origin/step-29-schema-ir` touched for fix 4 (commits `8f69686`, `bcd7b2c`, `55b2b9d`, `254215a`), and the conflict resolutions of the two merges of main (`54ee5b2`, `3728c59`, read with `git show --remerge-diff`).

**Read on `origin/main` (`54d6b56`):** `plans/reviews/step-29-check-4.md`, INDEX Decisions "Step 29's check 4 choices", `plans/briefs/step-29-fix-4.md` and "Review cap" in `plans/coordinator-briefs.md`.

**Read on the PR branch:** R-0546 and R-0595 (step files and `manifest.json`), `catalog.rs`'s `PINNED`, `read`, `read_in`, `read_pinned`, `settings`, `set` and `checked`, `scratch.rs`'s module doc and `sweep`'s doc, the two changed tests, the README lines, and the PR body's "Fix round 4" section (choices 22 to 24). `plans/models/` wasn't read or run.

## Summary

**Blocks: 0.**

**Nits: 1 (S29-24),** for `plans/backlog.md`. No test fails if choice 22's ordering is undone. The code is right, and the library doesn't behave wrongly.

- **S29-21 (a):** fixed. `client_encoding = UTF8` is pinned and put back. Under LATIN1 and LATIN9, every name and text reads right. Choice 22's ordering is right, and I proved it on Postgres 18.6. The shipped tests prove the pin and the restore, but not the ordering (S29-24).
- **S29-22:** fixed. R-0595 tells step 32 to abort the task and await its handle before `finish` on a timeout or Ctrl-C.
- **S29-23:** fixed. `sweep`'s doc and the module doc say what can leave a database, as R-0543 does.
- **The merges:** keep both steps' changes in `ci.yml`, `repo_policy.rs` and `README.md`. Each `covers:` comment stays on its own step, and nothing of step 56 is lost.

**Is PR #32 ready to merge?** Yes. Nothing blocks. CI is green on `3728c59` in both runs, every checker is at 0, and the PR merges cleanly with `origin/main`.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 29 --code crates tests benches fuzz .github` | 1308 requirements, 346 test obligations, 0 problems: on the PR head, and on the head merged with `origin/main` at `54d6b56` |
| `check_coverage.py` (plain) | 0 problems, both trees |
| `check_step_refs.py` | 0 gaps, both trees (219 pairs) |
| `decisions_by_step.py` | 0 gaps: 409 Decisions on the PR head, 410 merged (main's `54d6b56` adds one) |
| `budget.py` | 0 over the cap, both trees. Step 41 is at 177,856 merged, of 180,000. |
| CI on `3728c59` | green: push run 51617764980 and pull-request run 51617773032, 26 of 26 jobs passed in each |
| Merge with `origin/main` (`54d6b56`) | clean: `git merge-tree` gave tree `cd9e713`, and a local merge gave the same tree. GitHub says `MERGEABLE`, `CLEAN`. |
| Local tests | throwaway Postgres 18.6, `cargo test -p morm-migrate --all-features`: `--test catalog` 11 passed, `--test scratch` 9 passed. 15 to 17 weren't available locally; CI ran 15 to 18. |

## Fix 4, finding by finding

### S29-21 (a): fixed

- **The pin:** `PINNED` ends with `("client_encoding", "UTF8")`. `read_in` reads the session's `client_encoding` first and sets it to UTF8 in its own statement. It then runs `read_pinned`, which reads the other settings' values, pins them, reads, and puts them back. Last, it puts `client_encoding` back in its own statement. It does that whether or not the read failed, and returns the read's error before the restore's. `set` uses `set_config(.., true)`, so every pin is for the transaction alone. `read` calls `read_in` in a transaction of its own.
- **Choice 22's ordering is right.** The other settings' values are read while UTF8 is in force, so a non-ASCII value, such as a `search_path` naming `café` or `Ã©`, arrives as UTF-8. Those values are put back while UTF8 is still in force, so the server reads them as UTF-8. The only value read or sent in the session's own encoding is the encoding's name, which is ASCII.
- **R-0546:** names `client_encoding` in its list, in the step file and in `manifest.json`'s `text` and `block`, with the same words in each.
- **The docs:** `PINNED`'s doc, `read_in`'s doc and `checked`'s doc all describe the pin. They say the UTF-8 check is now a second guard. `read_in`'s cancel paragraph and the README's line name `client_encoding = UTF8` among the settings a cancelled read leaves in force (choice 24). That's true, since the restore runs only after the read's future completes.
- **The tests:**
  - `a_session_in_another_client_encoding_reads_every_name_right` (`covers: R-0546`) puts schemas `café` and `Ã©` in the database. Under LATIN1, `café`'s bytes aren't UTF-8, and `Ã©`'s are UTF-8 for `é`. It proves:
    - `read` and `read_in` each equal the UTF8 read under `client_encoding = LATIN1`;
    - the session shows LATIN1 after `read`;
    - the transaction shows LATIN1 after `read_in`, and the session shows it after commit.
  - `every_printing_setting_set_otherwise_reads_the_same` now sets `client_encoding = LATIN9` too (choice 23), with an `'Ã©'` default. It shows the default reads as `'é'::` without the pin, and that `read` and `read_in` still equal the UTF8 read. It checks every setting, `client_encoding` among them, is the same afterwards. It uses LATIN9 because `de_DE`'s `money` prints `€`, which LATIN1 lacks. Choice 23 is sound.
  - Both pass on 18.6.
- **Probe, on 18.6 (uncommitted, reverted):** a session set `search_path = "Ã©", "café", public` under UTF8, then `client_encoding = 'LATIN1'`. `read` and `read_in` each equalled the UTF8 read. `search_path`, shown under UTF8, was unchanged after both. That passed on the PR's code. Against a mutation that puts the pre-fix-4 single pin and restore back, with `client_encoding` last in `PINNED`, the probe failed: `read` gave `Error::Postgres` (a UTF-8 decode error from `checked`). With `"Ã©"` alone in `search_path`, the mutation lost the session's connection. The 11 shipped tests all passed against that mutation (S29-24).

### S29-22: fixed

R-0595 now says: "On a timeout or Ctrl-C it first aborts the task (`JoinHandle::abort()`) and awaits its handle, since a dropped handle doesn't stop the task, so the task's temporary databases are handed to the cleanup before it awaits `Scratch::finish()`." That is what check 4 recommended, read literally.

- It agrees with the sentence before it. That sentence's "awaits that task's handle ... then awaits `Scratch::finish()` ... on every path" still holds, since the handle of an aborted task is awaited too.
- Awaiting an aborted task's handle returns once its future is dropped. So its `ScratchDb` guards have handed their drops to the `Scratch` before `finish` runs. Check 4's probe showed 0 leftovers this way.
- `manifest.json`'s `text` and `block` for R-0595 match the step file.

### S29-23: fixed

- **`sweep`'s doc** now says leftovers are what "a killed process (SIGKILL, a power cut), a drop that failed, or a run that didn't await [`Scratch::finish`] (a panic outside the task it waits on) leaves".
- **The module doc** now says the same three causes. Both match R-0543's list.
- **The rest of `sweep`'s doc**, about the session a run holds, is unchanged and still true.

### The merges

- **`54ee5b2` (step 56's PR #33):** the remerge diff shows three conflicts, each resolved by keeping both sides.
  - **`ci.yml`:** step 56's "chrono's types inside a composite" step, with its `covers: R-1308, T-0343`, comes right after step 13's chrono step. Step 29's locale step and its "Migration suite" comment, with `covers: T-0327, R-1286`, follow it. Each `covers:` comment is directly above its own step.
  - **`repo_policy.rs`:** the expected list has step 56's `--test enum_types` line, then step 29's `MONEY_LOCALE`, in the order `ci.yml` runs them.
  - **`README.md`:** "The scratch server" and "Enums, domains and composites" are both kept, each whole, with a blank line between them.
  - **`decisions_by_step.md`:** regenerated.
- **`3728c59` (`cbc501b`):** the one conflict is in `decisions_by_step.md`. Main's side was taken, 29 Decisions and the "focused check 5 and merge" line, and `decisions_by_step.py` reports 0 gaps.
- **Nothing of step 56 lost:** `git diff origin/main origin/step-29-schema-ir` on `ci.yml`, `repo_policy.rs` and `README.md` only adds step 29's lines. The one exception is the one-line `run:` of the Migration suite, which becomes step 29's two-line form. No step 56 line is removed.

## Findings

### S29-24: nit. No test proves choice 22's ordering

- **ID:** R-0546 (choice 22)
- **File:** `crates/morm-migrate/tests/catalog.rs`
- **What's wrong:**
  - Choice 22 reads and puts back the other pinned settings while `client_encoding = UTF8` is in force. That's right in the code.
  - Every value the tests give those settings is ASCII, so the shipped tests pass whichever order is used.
  - If the ordering were undone, a session whose `search_path` names a non-ASCII schema would fail or lose its connection under LATIN1. A different byte pattern would be put back wrong.
- **Evidence:** the probe and mutation above, on Postgres 18.6. The probe passes on the PR's code and fails on the mutation. All 11 shipped `catalog` tests pass on both.
- **Effect:** none on the library as built. This is regression cover for an implementation choice. It doesn't make the library behave wrongly, lose data or mislead a user. That's why it's a nit and not blocking.
- **Fix:** add a non-ASCII `search_path` to `a_session_in_another_client_encoding_reads_every_name_right`. Set it under UTF8 before switching to LATIN1, for example `"Ã©", "café", public`. Check it's unchanged, shown under UTF8, after `read` and after `read_in`.

## Cleanup

- **The server:** throwaway Postgres 18.6, started by the test helper under `~/.claude/scratch/c295/`, because the worktree path is too long for a socket. It was stopped at the end of each test process, the directory was deleted, and no server process is left.
- **Build output:** `CARGO_TARGET_DIR` was the worktree's `.claude/scratch/target`, and it was deleted.
- **Probes:** they were uncommitted edits to `tests/catalog.rs` and, for the mutation, `src/catalog.rs`. Both were reverted with `git checkout`.
- **The PR branch:** nothing was pushed to it.
