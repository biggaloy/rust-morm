# Brief: step 04, review 3 (the last full review)

Done: `reviews/step-04-review-3.md` at `953c591`, S4-16 to S4-19 block, S4-20 nit, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-04-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 04 (`#[model]`, names and types), PR #8 (repo `biggaloy/rust-morm`, branch `step-04-model-core`, head `dfb1e05`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last full review.

Scope: the changes since review 2's head (`git diff dc2ddc4 origin/step-04-model-core`, leaving out what the merge of main brought in), and anything blocking that remains in the PR. Read `rules.md`, `contracts.md`, step 04's file and its Reads list on the PR branch, plus the parts of steps 13 and 17 the fixes touch; on origin/main, `plans/reviews/step-04-review-2.md`, INDEX's step 04 Decisions entries, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Review 2's blocking findings S4-11 to S4-14 fixed as recommended, S4-12 (a) and S4-14 (b) as the owner decided; question 5 (b) built as decided. S4-15 is queued; don't raise it. Probe the SQL-type reader and the default checks hard, on real servers: any spelling or literal where the model's default would differ from what Postgres stores.
- The fix's own choices 29 to 38 are sound and don't contradict the plan or a decision.
- Nothing earlier regressed; anything blocking that remains.
- Checks: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`; `decisions_by_step.py`'s gaps are all step 10's (from PR #9); CI green on the head; the PR body accurate.

Question 6 (a literal of the other kind on these columns) is with the owner; don't decide it. Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-04-review-3.md`, committed to `main` (`git checkout -B s04-review-3 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered from `S4-16`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #8 is ready to merge apart from question 6.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits and anything left to `plans/backlog.md`, except a finding that would make the library behave wrongly, lose data or mislead a user: that goes to the owner (fix now with a focused check, or queue with a loud README notice).
2. Question 6's answer and any such fix in one round, then a focused check. Then the coordinator merges.
