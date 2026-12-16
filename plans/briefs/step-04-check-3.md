# Brief: step 04, focused check 3 (fix round 6)

Started 2026-12-16 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-04-check-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix round 6 of PR #8 (step 04, repo `biggaloy/rust-morm`, branch `step-04-model-core`, head `a65e154`), not doing a full review. You did not write it. Scope: only what `git diff 8b28c80 origin/step-04-model-core` touched. Read `plans/reviews/step-04-check-2.md` (S4-25), INDEX Decisions "Step 04's S4-25" and "Step 04's fix round 6 landed" on origin/main, and the PR body's fix round 6 section.

- S4-25 (a) built as decided, read literally: a user type with its own `SqlType` on a float column compiles as an `Option` with `not_null` and as `db_set`; the refusals S4-22 added still hold for morm's own types; on a real server, the model's default still equals what Postgres stores for each case.
- The touched lines are true against the text around them; choice 52 is sound.
- CI green on the head; `check_coverage.py` (both forms) and `budget.py` pass.

Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-04-check-3.md`, committed to `main` (`git checkout -B s04-check-3 origin/main`, `git push origin HEAD:main`, no force), findings numbered from `S4-27`. Report: commit, CI, findings by grade, and whether PR #8 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing, as the owner decides for step 14's cap), marks step 04 done and deletes the branch.
