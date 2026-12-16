# Brief: step 04, review 2 (a check)

Done: `reviews/step-04-review-2.md` at `706392a`, S4-11 to S4-14 block, S4-15 nit, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-04-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 04 (`#[model]`, names and types), PR #8 (repo `biggaloy/rust-morm`, branch `step-04-model-core`, head `dc2ddc4`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff d398a2b origin/step-04-model-core`: fix rounds 1 and 2). Read `rules.md`, `contracts.md`, step 04's file and its Reads list on the PR branch, plus the parts of steps 05, 06, 13 and 17 the fixes changed; on origin/main, `plans/reviews/step-04-review-1.md` and INDEX's step 04 Decisions entries, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Review 1's blocking findings S4-1 to S4-9 fixed as recommended, S4-4, S4-5 and S4-9 as the owner decided; S4-10 is queued, don't raise it.
- The owner's answers built as decided: `flatten` (question 1), `check` moved to step 06 under R-0326's name (question 2 with S4-9), questions 3 and 4.
- The fixes' own choices 14 to 28 are sound and don't contradict the plan or a decision; IDs moved or added (R-0127, R-1297 to R-1301, T-0336, T-0337) are placed and worded right, and the steps they bind really do that work.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py` (on the branch and with origin/main's `INDEX.md`), `budget.py`; CI green on the head; the PR body accurate.

Question 5 (how `OrDefault::Default` is written as JSON) is with the owner; don't decide it. Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-04-review-2.md`, committed to `main` (`git checkout -B s04-review-2 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered from `S4-11`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #8 is ready to merge apart from question 5.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`.
2. One fix (blocking findings, question 5's answer); review 3 if review 2 found something blocking, otherwise a focused check of a wording-only fix. Then the coordinator merges.
