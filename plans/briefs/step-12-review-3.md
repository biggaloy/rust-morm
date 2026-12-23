# Brief: step 12, review 3 (a check)

Done: `reviews/step-12-review-3.md` at `c41dcdc`, S12-14 blocks, S12-15 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 12 (`db.hold()`, jobs and PgBouncer), PR #23 (repo `biggaloy/rust-morm`, branch `step-12-hold-pooler`, head `2e69808`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review; after it, only focused checks.

Scope: the changes since review 2's head (`git diff 255fe02 origin/step-12-hold-pooler`). Read `rules.md`, step 12's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-12-review-2.md`, INDEX's "Step 12's review 2" and "Step 12's review 2 choices" entries, and the PR body.

Check, grading every finding *blocks* or *nit*:

- S12-9 as decided: on 18.6 and 17.11, a lost connection is reported exactly once whatever point a `notification()` or a query is cut off at; no use ever reconnects silently past an unreported loss; a held advisory lock is never lost without an error. Try the cut-off points the review used and any others you can find.
- S12-10, S12-11 (notices logged at `info`; `log` as a direct dependency, justified), S12-12, the unbounded queue's README line and S12-13 (step 11's test) as decided.
- The fix's choices 19 to 21 are sound. Look hard at choice 20: if the listener hears of a loss first, a query from another task then reconnects without an error. Say whether that can lose a held advisory lock or session state without anyone being told, and what the clean fix is, for the owner.
- R-1303's change says what the code does.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #23 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S12-7, S12-8). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-12-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S12-14`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #23 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #23 (merge commit, `--match-head-commit` with the full SHA), marks step 12 done and deletes the branch. Something blocking: a focused fix with a focused check; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
