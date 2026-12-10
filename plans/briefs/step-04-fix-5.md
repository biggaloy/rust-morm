# Brief: step 04, fix round 5 (question 7, the focused check)

Started 2026-12-10, done 2026-12-10 at `8b28c80` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #8 (step 04, branch `step-04-model-core`, head `7d7861a`) had its focused check: `plans/reviews/step-04-check-1.md` on origin/main. The owner chose question 7 (a): read INDEX Decisions "Step 04's question 7" and "Step 04's focused check" (2026-12-10) on origin/main, and PR #8's body. Work on `step-04-model-core` (`git checkout -B s04-fix5 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force). Read what step 04 reads, as far as the fix needs.

- **Question 7 (a), closing S4-21 too:** a quoted default goes through a hidden trait that only morm's text types implement (not `serde_json::Value`, not `Vec<u8>`); with no `sql`, a compile-time check requires the inferred column type to be on S4-16's list; compile-fail cases for `Value` and `Vec<u8>` (the review's `'\x41'`); R-0775 or R-0367 as needed.
- **S4-22:** the `f32`/`f64` rounding check runs on every field with a literal default, as the scale and length checks do.
- **S4-23:** question 6's message gives the right reason on `json` (Postgres refuses the default at `CREATE TABLE`).
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1302 and T-0338 only if truly needed; step 10 adds none.
- **Checks:** `decisions_by_step.py` with no step 04 gaps on the branch and with origin/main's `INDEX.md`; `budget.py` passing; step 14 is at 179,998 of 180,000, so don't grow what it reads (`contracts.md` and the parts of steps it reads); if you must, shorten nearby text so it stays under.

Don't merge PR #9 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. S4-15, S4-20 and S4-24 are queued; don't fix them. Keep the PR body short: a section for this round, your own choices continuing from 46, open questions. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each item was fixed, changed IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of `7d7861a`..head against question 7, S4-21 to S4-23; output `plans/reviews/step-04-check-2.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 04 done and deletes the branch.
