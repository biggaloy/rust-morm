# Brief: step 11, review 2 (a check)

Done: `reviews/step-11-review-2.md` at `729c163`, S11-8 and S11-9 block, S11-10 nit, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-11-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 11 (`morm::Pool`), PR #15 (repo `biggaloy/rust-morm`, branch `step-11-pool`, head `7308fb4`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff e4933fa origin/step-11-pool`, leaving out what the merge of main brought in). Read `rules.md`, `contracts.md` (or the sections step 11's Reads list names), step 11's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-11-review-1.md`, INDEX's step 11 Decisions entries ("Step 11 built", "Step 11's review 1", "Step 11's review 1 choices"), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Review 1's blocking findings S11-1 to S11-5 fixed as recommended, S11-1 and S11-2 as the owner decided, and the owner's answers on the two questions (1 over a used-up budget with a warning, at most one such pool per server, further ones refused; a fixed margin of 5); S11-6 and S11-7 are queued, don't raise them. On real servers: requests dropped mid-statement (timeouts, task aborts, runtime shutdown) never put the pool's server connections over `max` or the budget, their statements end, and no connection leaks; one server reached two ways shares one budget, a replica keeps its own; the cap and refusal behave as decided.
- The cancel path can't hand a connection back while its statement still runs, can't hang a shutdown, and can't cancel another session's statement.
- The changes to step 10's tests (`tests/tests/config.rs`) keep their requirements whole; the new `old-server` CI job and test feature are sound and in the `ci` gate.
- The fix's own choices 18 to 24 are sound and don't contradict the plan or a decision.
- The changed IDs (R-0629, R-0650) still say what they said apart from these answers; `contracts.md`'s additions are accurate and short.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 11 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 98%: note whether this PR moved it), `decisions_by_step.py`; CI green on the head; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-11-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S11-8`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #15 is ready to merge (apart from taking main in after step 05).

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: once step 05 has merged, the coordinator takes main into the branch (scratch worktree, regenerate `decisions_by_step.md`, `budget.py` passing, CI green), merges PR #15 (merge commit, `--match-head-commit` with the full SHA), marks step 11 done and deletes the branch. Something blocking: a focused fix, then review 3, as "Review cap" says; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
