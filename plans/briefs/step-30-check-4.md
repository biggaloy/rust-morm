# Brief: step 30, focused check 4 (fix 7)

Done: `reviews/step-30-check-4.md` at `14ec0c0`, S30-30 blocks (owner chose a notice), no nits, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-30-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 30's fix 7 on PR #34 (repo `biggaloy/rust-morm`, branch `step-30-schema-diff`, head `18207fa`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 7 changed.

Scope: `git diff 09a9041 origin/step-30-schema-diff`. Read `plans/reviews/step-30-review-3.md`, INDEX Decisions "Step 30's review 3 choices" and "Step 30's fix 7 question" on origin/main, `plans/briefs/step-30-fix-7.md`, and the PR body's "Fix round 7" section (choices 42 to 45).

Check, grading every finding *blocks* or *nit*, on real Postgres:

- S30-28 (a): every op that drops or creates a table or column ends its settings (choice 44: say whether any other op kind should, e.g. a table rename, a column rename, a type change that rebuilds, a partition attach or detach); a new object of the same name never gets an old record's keys, grants or comment; choices 42 and 43 are sound; the owner's Q7 (a) (an undo given the empty value runs as from nothing) is built and tested.
- S30-25, S30-26, S30-27 as decided; R-0989's added clause is needed and right.
- Checks: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 173,181), `decisions_by_step.py`; CI green on `18207fa` (both runs); PR #34 merges cleanly with origin/main and beside PR #35.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-30-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S30-30`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #34 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #34 (merge commit, full head SHA), marks step 30 done and deletes the branch.
