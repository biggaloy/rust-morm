# Brief: step 11, review 3 (a check)

Done: `reviews/step-11-review-3.md` at `1e779a7`, S11-11 blocks, no nits, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-11-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 11 (`morm::Pool`), PR #15 (repo `biggaloy/rust-morm`, branch `step-11-pool`, head `180b4d8`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review; after it, only focused checks.

Scope: the changes since review 2's head (`git diff 7308fb4 origin/step-11-pool`). Read `rules.md`, step 11's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-11-review-2.md`, INDEX's "Step 11's review 2" and "Step 11's review 2 choices" entries, and the PR body.

Check, grading every finding *blocks* or *nit*:

- S11-8 fixed as decided: on real servers, a pool closed while a dropped statement's connection is still closing keeps its budget share until that connection has ended, closes its idle connections at once, and the app never holds more than the budget plus the decided one-over; no connection or share leaks when tasks are stopped or the runtime shuts down.
- S11-9 fixed as decided: a role that can't run either identity function gets `Error::Config` naming the function, the role and the `GRANT`, with the server's message; the README notice is loud and has its "use this when" line. S11-10 is queued, don't raise it.
- The fix's own choices 25 to 28 are sound; the open question (where the server's message goes) is the owner's, but note anything that bears on it.
- The changed IDs (R-0629, R-0650) still say what they said apart from these answers.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 11 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; the PR body accurate. Step 05 has merged into main: say whether PR #15 merges with origin/main and what a trial merge (not pushed) gives on the checkers.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-11-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S11-11`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #15 is ready to merge apart from taking main in and the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking and the open question answered: the coordinator takes main into the branch (scratch worktree, regenerate `decisions_by_step.md`, `budget.py` passing, CI green), merges PR #15 (merge commit, `--match-head-commit` with the full SHA), marks step 11 done and deletes the branch. Something blocking: a focused fix with a focused check; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
