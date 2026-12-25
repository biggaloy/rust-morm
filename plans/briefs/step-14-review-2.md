# Brief: step 14, review 2

Done: `reviews/step-14-review-2.md` at `aa586bc`, S14-16 to S14-18 block, three nits, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-14-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 14 (statement caches and fragments), PR #35 (repo `biggaloy/rust-morm`, branch `step-14-statements`, head `fbb27ed`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff c3285eb origin/step-14-statements`). Read `rules.md`, `contracts.md` (or the sections step 14's Reads list names), step 14's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-14-review-1.md`, INDEX Decisions from "Step 14's review 1" to "Step 14's fix 1 question", `plans/briefs/step-14-fix-1.md`, and the PR body.

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18, PgBouncer and the standby job where a case says):

- Review 1's S14-1 to S14-9 and the owner's answers (S14-2 (a); Q10 (a)) fixed as decided. Above all: the scanner never hides or invents a `$n` in any string mode or continuation; `standard_conforming_strings=on` reaches every session, and a session that reports it off (including behind each supported PgBouncer, with and without `options` passed through) is refused before any statement runs; the stale-session machine's fixes (S14-3, S14-4, S14-7) can't leave an action undone, a slot alive past its expiry, or the budget exceeded; a FATAL error is never retried on a dead connection; the loom model's bound-3 completeness argument (`loom.rs`) is sound.
- The deterministic S14-9 test still proves what T-0306 asks, and its hidden hooks (`take_extra`, `give_extra`, `pause_second_checkout`) can't affect a user build.
- The fix round's choices 21 to 29 are sound (choice 22: `\v` and `\f` as whitespace, check against Postgres 15 to 18); the changed R-1221, T-0281, T-0318, R-0670 and R-1205 say what the code does.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #35 merges cleanly with origin/main and beside step 30's PR #34; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S14-10 to S14-15). Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-14-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S14-16`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #35 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking, then review 3 only if needed; then the coordinator merges (step 14 isn't one the owner approves).
