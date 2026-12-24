# Brief: step 07, focused check 5 (fix 4)

Done: `reviews/step-07-check-5.md` at `0758d16`, nothing blocks, S7-13 nit, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-07-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 07's fix 4 on PR #30 (repo `biggaloy/rust-morm`, branch `step-07-views`, head `6fe5b27`). You did not write it. This is a short focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 4 changed (plan text only).

Scope: `git diff 6afd174 origin/step-07-views`. Read `plans/reviews/step-07-check-4.md` (S7-12), INDEX Decisions "Step 07's check 4 choice", and R-1301 and T-0337 in step 17's file on the branch.

Check, grading every finding *blocks* or *nit*:

- R-1301 now makes `OrDefault<T>` strict whenever `T` is, in an `input` view, a model's `Deserialize` and a column set's, through the same path PR #30 built (`Body`/`ExactShape`); it's clear enough for step 17 to build and consistent with PR #30's code and its guard.
- T-0337 tests both shapes in all three places, including the round trip; `manifest.json`'s `text` and `block` match the step file.
- No code changed.
- Checks: `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `6fe5b27` (both runs); PR #30 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-07-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S7-13`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #30 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #30 (merge commit, full head SHA), marks step 07 done and deletes the branch. If PR #29 merged first, a fix takes main in first.
