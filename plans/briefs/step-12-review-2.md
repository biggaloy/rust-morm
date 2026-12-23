# Brief: step 12, review 2 (a check)

Done: `reviews/step-12-review-2.md` at `5b330f9`, S12-9 to S12-12 block, S12-13 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 12 (`db.hold()`, jobs and PgBouncer), PR #23 (repo `biggaloy/rust-morm`, branch `step-12-hold-pooler`, head `255fe02`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 52c0827 origin/step-12-hold-pooler`, leaving out what merges of main brought in). Read `rules.md`, `contracts.md` (or the sections step 12's Reads list names), step 12's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-12-review-1.md`, INDEX's step 12 Decisions entries ("Step 12 built", "Step 12's review 1", "Step 12's review 1 choices", "Step 12's fix round 1"), and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's blocking findings S12-1 to S12-6 fixed as decided, and both questions (notifications forwarded and read with `held.notification().await`; `Error::PoolClosed` after `db.close()`); S12-7 and S12-8 are queued, don't raise them. On real servers and PgBouncers: a cancelled or failed reconnect never leaves a half-set-up hold in use; no connection a hold touched ever goes back to the pool; notifications arrive in order, none lost across a reconnect beyond what the README says, and a waiting listener ends on `db.close()`; the user timeout clears a dead client.
- The socket task's new message loop (`poll_message`) can't stall queries, leak memory beyond the decided unbounded queue, or drop anything but server notices (choice 16: say whether dropping notices loses anything a user would need).
- The fix's own choices 15 to 18 are sound; the new IDs R-1303 and R-1304 and the changed R-0696, R-0698, R-0699 and R-1238 say what the code does and nothing more; `contracts.md`'s additions are accurate and short (step 41 is at 99%).
- The open question (how big the notification queue may grow) is the owner's; note anything that bears on it.
- The flaky step 11 test the agent saw once (`a_pool_closed_while_a_dropped_statement_is_closing_keeps_its_share_until_it_ends`, 3 backends where 2 were expected): say whether this PR's changes can cause it or whether it is an earlier race, and how to fix it.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #23 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-12-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S12-9`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #23 is ready to merge apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking and the open question answered: the coordinator merges PR #23 (merge commit, `--match-head-commit` with the full SHA), marks step 12 done and deletes the branch. Something blocking: a focused fix, then review 3, as "Review cap" says; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
