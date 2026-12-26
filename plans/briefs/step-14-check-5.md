# Brief: step 14, focused check 5 (fix 4)

Done: `reviews/step-14-check-5.md` at `2d5fcf2`, nothing blocks, three nits; PR #35 merged as `af4a655`, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-14-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 14's fix 4 on PR #35 (repo `biggaloy/rust-morm`, branch `step-14-statements`, head `af9b155`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: only what fix 4 changed (the connect path).

Scope: `git diff c9da537 origin/step-14-statements`. Read `plans/reviews/step-14-check-4.md`, INDEX Decisions "Step 14's focused check 4 choice" and "Step 14's focused fix 4" on origin/main, `plans/briefs/step-14-fix-4.md`, and the PR body's fix round 4 section (choices 38 and 39).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18, TLS with the feature on and off, PgBouncer where it matters):

- S14-25: per-address socket, login and `target_session_attrs` check as the driver's connect did; `connect_timeout` bounds the host as before; the new tests prove it and skip only where they say.
- **Choice 38 (the error when several addresses fail):** compare it with tokio-postgres 0.7.19, which returns only the last address's error. Say whether the "too many clients" SQLSTATE the pool's retry reads is always kept, whether any requirement or README text the error must match is broken, and whether it misleads a user. If it should be exactly the driver's behaviour, say so as a finding with a recommendation.
- Choice 39 and S14-28: the error texts read as before fix 3, with the driver error kept inside.
- S14-26 and S14-27 as asked.
- Checks: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `af9b155` (both runs); PR #35 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-14-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S14-29`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #35 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #35 (merge commit, full head SHA), marks step 14 done, deletes the branch, starts step 31's main-in agent and step 15.
