# Brief: step 07, review 1 (deep)

Done: `reviews/step-07-review-1.md` at `e40bfd1`, S7-1 to S7-6 block, four nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-07-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 07 (views, input, patch and secret), PR #30 (repo `biggaloy/rust-morm`, branch `step-07-views`, head `5b028a1`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-07-views`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 07's Reads list names), step 07's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 07 built (2026-12-24)" and "Step 07's questions (2026-12-24)", and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 07's IDs: built as written, with tests that prove it on real servers. Above all: a `secret` field never leaks (not in `Debug`, `Serialize`, error messages, panics, a view's `From<Model>`, a patch view's output, or any `Deserialize` error that echoes input); a field hidden from input can never be set from a request body, by any JSON shape (unknown keys, repeated keys, nested objects, sequences, case changes, aliases); a patch view's `Missing`, `Set(v)` and `Set(None)` reach the database exactly; nothing silently drops or changes a value.
- **The macro-written `Deserialize`** (choice 8): it handles every field type step 07 allows, refuses what it must with serde's normal errors, and can't be bypassed by a derive or hand-written impl the macro can't see (choice 9's const probe: say whether it holds on the MSRV and with generics).
- **Changes to earlier steps' code** (Debug and Serialize moved out of `model_core`, `WriteOnly`'s representation, `Deserialize` for `Timestamp`, `Range` and `Numeric`, choice 10) keep those steps' requirements and tests whole.
- **The agent's own choices 1 to 12** are sound and don't contradict the plan, `contracts.md` or a decision. On choice 12 (R-0243's `version` check can't be tested until a later step adds `#[col(version)]`) and the note that an `input` view with an `OrDefault` field won't compile until step 17: say which step's text owns each, and whether that text already says so.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); the PR body accurate; whether the PR merges cleanly with origin/main (step 28's PR #29 is in review beside it).

The owner has answered the PR's two open questions (1 (b): `#[morm::columns]` sets get a macro-written `Deserialize` that refuses unknown fields, parsed as a nested object, whole in `input` and as `Patch<Set>` in `patch`; 2: the step that first writes a JSON schema leaves `secret` fields out with a test, or R-0175's schema clause is narrowed if no step writes schemas). The fix round builds them; don't re-decide them. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-07-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S7-1, S7-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #30 is ready apart from the owner's answers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers (merging main in first if needed, keeping `budget.py` passing; new IDs from R-1307, T-0341); then review 2, review 3 only if needed; then the coordinator merges (step 07 isn't one the owner approves).
