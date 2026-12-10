# Brief: step 10, focused check 1 (fix round 3)

Done: `reviews/step-10-check-1.md` at `8dd335f`, S10-24 blocks, S10-25 and S10-26 nits, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-10-check-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix round 3 of PR #9 (step 10, repo `biggaloy/rust-morm`, branch `step-10-config`, head `6126860`), not doing a full review. You did not write it. Scope: only what `git diff 208853e origin/step-10-config` touched. Read `plans/reviews/step-10-review-3.md` (S10-18 to S10-21), INDEX Decisions "Steps 04 and 10, review 3 choices (2026-12-10)" on origin/main, and the PR body's fix round 3 section.

- S10-18 to S10-21 fixed as recommended, read literally; S10-19 above all: on a non-UTF8 database, no two different names compare equal.
- Questions 2 and 3 (a) and S4-18 (a) built as decided: the quoting advice in R-1234 and R-1237; `nightly.yml` and `release.yml` with the full test setup; step 41's `SQL_ASCII` refusal and its test obligation.
- Choice 31's shortened text in R-0109 and R-1234 still says everything it said before, apart from what a decision changed; nothing a later step must follow was lost.
- The touched lines are true against the text around them; choices 30 to 33 are sound.
- CI green on the head; `check_coverage.py` (both forms) and `budget.py` pass.

Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-10-check-1.md`, committed to `main` (`git checkout -B s10-check-1 origin/main`, `git push origin HEAD:main`, no force), findings numbered from `S10-24`. Report: commit, CI, findings by grade, and whether PR #9 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 10 done and deletes the branch.
