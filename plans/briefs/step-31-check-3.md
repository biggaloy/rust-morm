# Brief: step 31, focused check 3 (fix round 2)

Done: `reviews/step-31-check-3.md` at `6bcd3b5`, nothing blocks, three nits, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-31-check-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 31's fix round 2 on PR #39 (repo `biggaloy/rust-morm`, branch `step-31-lint`, head `75e0755`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: only what fix round 2 changed.

Scope: `git diff 6c92e92 origin/step-31-lint`. Read `plans/reviews/step-31-review-2.md`, INDEX Decisions "Step 31's review 2 choices" and "Step 31's fix round 2" on origin/main, `plans/briefs/step-31-fix-2.md`, and the PR body's fix round 2 section (choices 25 to 30).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18):

- S31-15 to S31-20 fixed as decided, with tests that fail on the old code.
- S31-17: the `[migrations] dir` rule in `contracts.md` and `cli::migrations_dir` agree with steps 10, 32 and 33 (production hosts with no toolchain; `MORM_CONFIG`; the owner's member-folder answer (a)), and nothing in the plan still names `cargo locate-project` or `workspace_root`.
- Choices 25 to 30 are sound.
- Checks: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain (only the contiguity problem from PR #35 is expected, unless main is in), `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head (both runs); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-31-check-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S31-21`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #39 is ready apart from the contiguity check.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: once PR #35 merges, one agent takes main into `step-31-lint` (keeping both sides, regenerating `decisions_by_step.md`) and gets CI fully green; then the coordinator merges PR #39.
