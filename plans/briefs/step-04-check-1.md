# Brief: step 04, focused check 1 (fix round 4)

Done: `reviews/step-04-check-1.md` at `cdbbbff`, S4-21 to S4-23 block (S4-21 closed by question 7), S4-24 nit, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-04-check-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix round 4 of PR #8 (step 04, repo `biggaloy/rust-morm`, branch `step-04-model-core`, head `7d7861a`), not doing a full review. You did not write it. Scope: only what `git diff dfb1e05 origin/step-04-model-core` touched. Read `plans/reviews/step-04-review-3.md` (S4-16 to S4-19), INDEX Decisions "Steps 04 and 10, review 3 choices (2026-12-10)" on origin/main, and the PR body's fix round 4 section.

- Question 6 (b), S4-16 (a), S4-17 and S4-19 fixed as decided or recommended, read literally; probe on real servers that for every column type and literal the macro accepts, the model's default equals what Postgres stores.
- S4-18's part here: R-0775's `SQL_ASCII` sentence agrees with step 41's refusal (on PR #9's branch, `step-10-config`).
- The touched lines are true against the text around them; choices 39 to 45 are sound.
- CI green on the head; `check_coverage.py` (both forms) and `budget.py` pass.

Question 7 (`serde_json::Value` and a quoted default) is with the owner; don't decide it. Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-04-check-1.md`, committed to `main` (`git checkout -B s04-check-1 origin/main`, `git push origin HEAD:main`, no force), findings numbered from `S4-21`. Report: commit, CI, findings by grade, and whether PR #8 is ready to merge apart from question 7.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. Question 7's answer, if it needs a change, in one small round with a focused check. Then the coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 04 done and deletes the branch.
