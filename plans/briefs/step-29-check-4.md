# Brief: step 29, focused check 4 (fix 3)

Done: `reviews/step-29-check-4.md` at `e021f70`, S29-21 and S29-22 block, S29-23 nit, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-29-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 29's fix 3 on PR #32 (repo `biggaloy/rust-morm`, branch `step-29-schema-ir`, head `3f8e153`). You did not write it. This is a short focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 3 changed.

Scope: `git diff 6bf52ae origin/step-29-schema-ir`. Read `plans/reviews/step-29-review-3.md`, INDEX Decisions "Step 29's review 3 choice" and `plans/briefs/step-29-fix-3.md` on origin/main, R-0543 and R-0595 on the branch, and the PR body's "Fix round 3" section (choices 20, 21).

Check, grading every finding *blocks* or *nit*:

- S29-17: R-0595 tells step 32 exactly what to call and when (one `Scratch` per run, `sweep()` at start, the work in a spawned task, `finish()` on every exit path including a panic and Ctrl-C); R-0543 is accurate; the README line matches.
- S29-18: `read_in`'s doc, its "use this when" line and the README say plainly to roll back after a cancel.
- S29-19 (choice 20): the UTF-8 check in the reader's query path returns an error rather than panicking for every text value it reads, without refusing a valid all-ASCII read in another encoding; the new test proves it.
- S29-20: the doc line.
- Checks: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `3f8e153` (both runs); PR #32 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-29-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S29-21`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #32 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #32 (merge commit, full head SHA), marks step 29 done and deletes the branch.
