# Brief: step 06, focused check 4 (fix 3)

Done: `reviews/step-06-check-4.md` at `c48fb51`, S6-17 blocks, S6-18 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-06-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 06's fix 3 on PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `95cd43f`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 3 changed.

Scope: `git diff 738a059 origin/step-06-bases-indexes`. Read `plans/reviews/step-06-review-3.md`, INDEX Decisions "Step 06's review 3 choice" and `plans/briefs/step-06-fix-3.md` on origin/main, R-0367 on the branch, and the PR body's section for this round.

Check, grading every finding *blocks* or *nit*:

- The open question (a), widened, as decided: on 18.6 and 17.11, every integer literal default on an `Option`, `OrDefault` or `db_set` field that compiles inserts without an out-of-range or range-CHECK error, and every one that would fail is refused at compile time, in every integer form Postgres reads (plain, signed, exponent, huge); fractions are left to Postgres; each type's bounds compile.
- The fix's choices 27 to 29 are sound.
- R-0367's new sentence says what the code does.
- Checks: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #17 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S6-10, S6-14, S6-16). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-06-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S6-17`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #17 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator takes main in if needed (step 09's PR #16 conflicts beside it in four files, each a side-by-side addition), merges PR #17 (merge commit, `--match-head-commit` with the full SHA), marks step 06 done and deletes the branch.
