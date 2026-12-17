# Brief: step 05, focused check 6 (fix 5)

Done: `reviews/step-05-check-6.md` at `d8a1849`, nothing blocks, S5-22 nit, S5-23 to the owner, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-05-check-6.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 05's fix 5 on PR #14 (repo `biggaloy/rust-morm`, branch `step-05-model-types`, head `f1eb18d`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 5 changed.

Scope: `git diff fc05530 origin/step-05-model-types`. Read `plans/reviews/step-05-check-4.md`, INDEX Decisions "Step 05's check 4 choice" and `plans/briefs/step-05-fix-5.md` on origin/main, step 05's R-0201 on the branch, and the PR body's "Fix round 5" section.

Check, grading every finding *blocks* or *nit*:

- A `Vec<u8>` (and `Option`, through an alias) compiles only on `bytea` or an integer array the integer rules read; every other `sql` (underscore spellings, `text`, `jsonb`, domains, quoted names) is a compile error saying what to write. Nothing that compiles fails to read on 18.6 and 17.11, and no form that read correctly before fix 3 is now refused without the message saying why.
- The fix's choices 27 to 29 are sound; R-0201 says what the code does.
- Checks: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #14 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S5-10, S5-11, S5-15, S5-18, S5-19). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-05-check-6.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S5-22`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #14 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #14 (merge commit, `--match-head-commit` with the full SHA), marks step 05 done, deletes the branch, regenerates `decisions_by_step.md`.
