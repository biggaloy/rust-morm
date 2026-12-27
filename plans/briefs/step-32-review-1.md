# Brief: step 32, review 1 (deep)

Done: `reviews/step-32-review-1.md` at `b83f4cd`, S32-1 to S32-11 block, nine nits, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-32-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 32 (proof pipeline, files and decisions), PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `16f6ecd`). You did not write it. It was built in four parts. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-32-proof-files`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 32's Reads list names), step 32's file and everything its Reads list names, on the PR branch; on origin/main, INDEX Decisions from "Step 32 built" to "Step 32's part 3 question" (2026-12-27), and the PR body.

Check, grading every finding *blocks* or *nit*, as "Review process" says:

- **Requirement by requirement** for step 32's IDs, on real servers (Postgres 15 to 18): the proof can't pass a migration whose up or down is wrong (try to fool it: a down that leaves a stray object, data the down can't restore, a trigger or default that differs, a function body change, privileges); the chain's files, checksums and ids are deterministic and can't be edited without detection; decisions are stable and their IDs safe to type in a shell.
- **The guard** (`guarded`, `Scratch::finish()`): no scratch database is left on error, timeout, panic or Ctrl-C.
- **Renames (Q4, Q5)**: names morm derived are carried, hand-written ones are left, and nothing else is renamed by accident (look hard at choices 20, 26, 27 and truncated 63-byte names); step 30's `_pkey` and not-null name fixes are right.
- **`down_data_effect` (Q6)** is right for every op kind, and R-0951 (step 34) and R-0595 say what the code does.
- **The agents' own choices 1 to 28.** Look hard at choice 2 (the id ignores answers, so one change on two branches gets one id the chain refuses), choice 6 (what "up reaches the models exactly" compares), choice 7 (lint keys needed for type changes) and choice 12 (rebase-chain).
- **`mgr lint` now reading the chain**, with Q6 (a)'s refusal removed, and R-0619's reword.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head (both runs); the PR body accurate; how PR #41 merges with step 15's PR #40 beside it.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-32-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S32-1, S32-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #41 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings (taking main in after PR #40 merges); then review 2, review 3 only if needed; then the coordinator merges (step 32 isn't one the owner approves).
