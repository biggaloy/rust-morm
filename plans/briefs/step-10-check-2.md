# Brief: step 10, focused check 2 (fix round 4)

Done: `reviews/step-10-check-2.md` at `6966dd2`, S10-27 and S10-28 block, S10-29 to S10-32 nits, 2026-12-16. Started 2026-12-16 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-10-check-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are checking fix round 4 of PR #9 (step 10, repo `biggaloy/rust-morm`, branch `step-10-config`, head `24c49df`), not doing a full review. You did not write it. Scope: only what `git diff 6126860 origin/step-10-config` touched. Read `plans/reviews/step-10-check-1.md` (S10-24), INDEX Decisions "S10-24 and step 14's budget" and "Step 10's fix round 4 landed" on origin/main, and the PR body's fix round 4 section.

- S10-24 (a) written in as decided, read literally: R-1234 and T-0297 close the folding and two-encodings cases, on real servers (one-byte locale that folds `À`; EUC_JP); the claims in R-1234, R-1237 and the parser's doc are true.
- Step 14's narrowed reads: nothing step 14's text relies on dropped out of what it reads (check its text against its Reads list yourself, including the `contracts.md` sections it now skips); the tool changes (`budget.py`, `write_reads.py`, `decisions_by_step.py`) and `rules.md`'s new rule are correct and can't let a step silently miss a section it needs.
- The touched lines are true against the text around them; choices 34 to 38 are sound.
- CI green on the head; `check_coverage.py` (both forms), `check_step_refs.py` and `budget.py` pass, also on a copy with PR #8's `contracts.md` and step files (`step-04-model-core`).

Grade anything you find *blocks* or *nit* (see "Review process" in `plans/coordinator-briefs.md`), and say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't re-litigate owner decisions. Don't read or run `plans/models/`.

Read-only on the PR branch. The only output is `plans/reviews/step-10-check-2.md`, committed to `main` (`git checkout -B s10-check-2 origin/main`, `git push origin HEAD:main`, no force), findings numbered from `S10-27`. Report: commit, CI, findings by grade, and whether PR #9 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner.
2. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 10 done and deletes the branch.
