# Brief: step 10, focused check 3 (fix round 5)

Started 2026-12-16 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-10-check-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix round 5 of PR #9 (step 10, repo `biggaloy/rust-morm`, branch `step-10-config`, head `28e635a`), not doing a full review. You did not write it. Scope: what `git diff 24c49df origin/step-10-config` touched, leaving out what the merge of main (`9a3beb0`) brought in, but checking the merge's conflict resolution in `crates/morm/Cargo.toml`, `tests/Cargo.toml`, `tests/tests/workspace.rs` and `Cargo.lock` kept both sides. Read `plans/reviews/step-10-check-2.md` (S10-27, S10-28), INDEX Decisions "S10-27 and S10-28" and "Step 10's fix round 5 landed" on origin/main, and the PR body's fix round 5 section.

- S10-27 (a) written in as decided, read literally; probe the EUC_JP `¦` case on a real server; R-1234's claims true.
- S10-28: the skip list and `budget.py`'s check can't let a step silently miss a `contracts.md` section; try a broken copy or two yourself.
- The touched lines are true against the text around them; choices 39 to 41 are sound.
- CI green on the head; `check_coverage.py` (both forms), `check_step_refs.py`, `budget.py` and `decisions_by_step.py` pass, with origin/main's `INDEX.md` too.

Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-10-check-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S10-33`. Report: commit, CI, findings by grade, and whether PR #9 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 10 done and deletes the branch.
