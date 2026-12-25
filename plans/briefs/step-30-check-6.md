# Brief: step 30, focused check 6 (the reworded S30-30 route)

Done: `reviews/step-30-check-6.md` at `c1ac3a0`, nothing blocks, S30-33 and S30-34 nits, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-30-check-6.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for the reworded S30-30 route on step 30's PR #34 (repo `biggaloy/rust-morm`, branch `step-30-schema-diff`, head `f867c79`). You did not write it. This is a short focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: text only.

Scope: `git diff 7324634 origin/step-30-schema-diff`. Read `plans/reviews/step-30-check-5.md` (S30-31, S30-32) and INDEX Decisions "Step 30's check 5 choice" on origin/main.

Check, grading every finding *blocks* or *nit*:

- The README notice's route through `migrate` really works and leaves nothing stuck: on Postgres 18, drop and re-create a column outside morm, drop a role the old record names, then follow the route (create the role again, run `migrate`, revoke, `COMMENT ... IS NULL`, drop the role again) and check the migration is applied, the sequence has only the wanted grants and no comment, and no later `migrate` refuses; and say whether the replacing events it names (a later `drop_identity`, an op that drops or makes the table or column) really replace the record.
- The changed README sentence and R-1132's clause say what the code does; `manifest.json` matches.
- No code changed.
- Checks: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `f867c79` (both runs); PR #34 merges cleanly with origin/main.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Don't start subagents of your own. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-30-check-6.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S30-33`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #34 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #34 (merge commit, full head SHA), marks step 30 done and deletes the branch.
