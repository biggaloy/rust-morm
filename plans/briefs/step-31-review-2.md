# Brief: step 31, review 2 (fix round 1)

Done: `reviews/step-31-review-2.md` at `d9dbe36`, S31-15 to S31-17 block, three nits, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-31-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 31 (`lint`), PR #39 (repo `biggaloy/rust-morm`, branch `step-31-lint`, head `6c92e92`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check of fix round 1.

Scope: `git diff d597519 origin/step-31-lint`. Read `plans/reviews/step-31-review-1.md`, INDEX Decisions "Step 31's review 1", "Step 31's review 1 choices" and "Step 31's fix round 1" on origin/main, `plans/briefs/step-31-fix-1.md`, and the PR body's fix round 1 section (choices 19 to 24).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18):

- Each of S31-1 to S31-14 is fixed as decided, with tests that fail on the old code; nothing the fixes changed breaks an earlier step-31 requirement, or steps 10, 28 or 32's text.
- **S31-2's row estimate (choice 19):** compare it with what Postgres itself estimates on 15 to 18 for analyzed, unanalyzed, TOAST-heavy and partitioned tables (including a foreign-table or empty partition), and say whether a big table can still be judged small.
- **S31-6 (choice 21):** say whether `max_tokens` being quiet (plurals don't match) is right against the owner's (c) "whole words", or whether plurals like `tokens` or `passwords` holding text should fire; that's an owner question if unclear, with a recommendation.
- **S31-7:** `cargo locate-project --workspace` as the workspace root: say whether it works for an installed `morm-admin` run outside a cargo workspace, without cargo on PATH, or in a non-workspace project, and that Q6 (a)'s refusal can't be bypassed.
- **S31-11 and choice 23:** `--help` beside a broken `morm.toml` at every level.
- Checks: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain (only the contiguity problem from PR #35's R-1309 to R-1314 is expected, unless #35 has merged and main is in), `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head (both runs); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-31-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S31-15`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #39 is ready apart from the contiguity check.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Then (after PR #35 merges) one agent takes main in and fixes anything review 2 found; a focused check if needed; then the coordinator merges.
