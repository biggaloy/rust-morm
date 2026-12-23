# Brief: step 12, focused check 4 (fix 3)

Done: `reviews/step-12-check-4.md` at `7d3448d`, S12-16 blocks, S12-17 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 12's fix 3 on PR #23 (repo `biggaloy/rust-morm`, branch `step-12-hold-pooler`, head `41b2551`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 3 changed.

Scope: `git diff 2e69808 origin/step-12-hold-pooler`. Read `plans/reviews/step-12-review-3.md`, INDEX Decisions "Step 12's review 3 choice" and `plans/briefs/step-12-fix-3.md` on origin/main, R-1303 on the branch, and the PR body's "Fix round 3" section.

Check, grading every finding *blocks* or *nit*:

- S12-14 (a) as decided: on 18.6 and 17.11, whatever order the listener and other tasks hear of a loss in, and wherever a use is cut off, every other use's next call after an unreported loss returns `ConnectionLost`, a held advisory lock or session state is never lost silently, and a listener never clears a newer loss's mark. Rerun review 3's probes H and I and any other orders you can find.
- The fix's choice 22 (a hold not listening when the connection was lost: `notification()` reconnects and waits without returning `ConnectionLost`, leaving the mark for other uses) is sound and loses nothing.
- R-1303's new clause and the README line say what the code does.
- Checks: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #23 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S12-7, S12-8, S12-15). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-12-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S12-16`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #23 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #23 (merge commit, `--match-head-commit` with the full SHA), marks step 12 done and deletes the branch.
