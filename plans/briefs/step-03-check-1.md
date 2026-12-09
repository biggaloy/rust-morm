# Brief: step 03, focused check 1 (fix rounds 8 and 9)

Done: `reviews/step-03-check-1.md` at `1d252cf`, nothing blocks, S3-12 nit, 2026-12-09. Started 2026-12-09 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-03-check-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix rounds 8 and 9 of PR #7 (repo `biggaloy/rust-morm`, branch `step-03-contracts-freeze`, head `e2da59f`), not doing a full review. You did not write them. Scope: only what `git diff 96518c4 origin/step-03-contracts-freeze` touched. Read `plans/reviews/step-03-review-3.md` (S3-10, S3-11), INDEX Decisions "Step 03's S3-10 (2026-12-09)" and "Step 03's question 17 (2026-12-09)" on origin/main, and the PR body's "Fix round 8" and "Fix round 9" sections and question 17.

- S3-10 fixed as recommended, read literally: the review's two failing cases (`struct W<T: Clone>(T)`, `A<const N: usize>`) register; doc examples and compile-pass tests for each form; the forms named in `contracts.md`; R-1296's wording still true.
- S3-11: the PR body's open-questions section is accurate.
- Question 17 (a) built as decided: a registered type that isn't `Clone` converts by value and is a `.set` value by value; a reference still needs `Clone` and the error helps; R-1296's "one line" is now true for every type the plan lets fit a field (probe if needed).
- The touched lines are true against the text around them; choices 71 to 76 are sound.
- CI green on the head; `check_coverage.py` (both forms), `decisions_by_step.py` (with origin/main's `INDEX.md`) and `budget.py` pass.

Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-03-check-1.md`, committed to `main` (`git checkout -B s03-check-1 origin/main`, `git push origin HEAD:main`, no force), findings numbered from `S3-12`. Report: commit, CI, findings by grade, and whether PR #7 is ready for the owner.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. PR #7 to the owner for approval. Never merge without the owner's approval.
