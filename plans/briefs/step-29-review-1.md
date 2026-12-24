# Brief: step 29, review 1 (deep)

Done: `reviews/step-29-review-1.md` at `d259fa0`, S29-1 to S29-9 block, nits S29-10, S29-11, S29-13, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-29-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 29 (schema IR, catalog and scratch), PR #32 (repo `biggaloy/rust-morm`, branch `step-29-schema-ir`, head `7515bfa`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-29-schema-ir`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 29's Reads list names), step 29's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 29 built (2026-12-24)", the step 09 entries on R-0545 ("Step 09's check 6 choices" to "Step 09's focused check 8 and merge"), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 29's IDs: built as written, with tests that prove it on real servers (15 to 18). Above all: the catalog reader never misses or doubles an object a migration diff would then drop or create (inherited and partitioned objects, extension-owned objects, `_morm`, objects in schemas with odd names, quoted names, every object kind R-0528 lists); two schemas that differ in anything a migration must change never read equal; the scratch databases are always dropped, even on error or cancellation, and can't touch a user's real database; R-0545's refusal and wrapping hold for every default (strings, E-strings, U& strings, dollar quotes, nested comments, `standard_conforming_strings` off).
- **CI:** green on both runs of the head (the report names only the push run; check the pull-request run); the new workflow steps (migration suite with both feature sets, `cargo tree`, nightly and release) and the changed `repo_policy.rs` and `ALLOWED_DEPS` are right.
- **The agent's own choices 1 to 8** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 2 (column order not in the IR: say whether any later step needs it), choice 3 (grants and ownership), choice 4 (extension versions), choice 5 (reading `morm-migrations/` left to a later step: say which step's text owns it, and whether it says so) and choice 8 (no fingerprint hash: say whether step 33's text owns it).
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 179,964 of 180,000), `decisions_by_step.py`; the PR body accurate; whether the PR merges cleanly with origin/main (steps 07, 08 and 28 have merged; step 56's PR #33 is in review beside it).

Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-29-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S29-1, S29-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #32 is ready.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers (merging main in first if needed, keeping `budget.py` passing; no new IDs while step 56 might need them, else from R-1308, T-0343); then review 2, review 3 only if needed; then the coordinator merges (step 29 isn't one the owner approves).
