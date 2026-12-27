# Brief: step 15, review 2 (fix round 1)

Done: `reviews/step-15-review-2.md` at `c40a6f0`, S15-13 and S15-14 block, four nits, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-15-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 15 (reads), PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `c9d7256`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check of fix round 1.

Scope: `git diff 13d75cc origin/step-15-reads`, leaving out what the merges of main brought in. Read `plans/reviews/step-15-review-1.md`, INDEX Decisions from "Step 15's review 1" to "Step 15's fix round 1 question" on origin/main, `plans/briefs/step-15-fix-1.md`, and the PR body's fix round 1 section (choices 19 to 27).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18, both PgBouncers where it matters):

- Each of S15-1 to S15-7, S15-9, S15-11 (b) and R-1232 fixed as decided, with tests that fail on the old code; nothing the fixes changed breaks an earlier step-15 requirement or another step's text.
- **S15-2's limited subquery** for `count` and `exists`: plans stay sane (no full scan where an index served before), and results agree with `fetch` for every limit, including with `order` and filters.
- **S15-4's text map** (4,096, least-recently-used eighth evicted): measure that repeats of a hot set still allocate nothing beside raw tokio-postgres, as review 1 did, and that eviction is bounded.
- **S15-5's by-name reader** (`Model::__decoders_named`, `ModelReadNamed`, choice 23's fallback): it reads `SELECT *` rows right with columns reordered, extra or missing, and follows widened types; `contracts.md` says what step 16 may rely on and nothing more; step 41's budget (174,854 of 180,000).
- **S15-6:** field names map to columns, including flattened paths (choice 24); a column's own name is refused.
- **`Error::InvalidQuery`:** the frozen `Error` change in `contracts.md` is consistent with every step that matches on `Error`.
- Checks: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; **CI on `c9d7256`, both runs** (they were queued when the fixer handed back: wait for them, and check `pooler_reads` ran in both PgBouncer steps on 15 to 18); the PR body accurate (its CI line must be updated: say so if it isn't); how PR #40 merges with step 32's PR #41.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-15-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S15-13`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #40 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #40 (merge commit, full head SHA), marks step 15 done, deletes the branch, tells step 32 to take main in, and starts steps 16 and 17 (one at a time adding IDs). Otherwise focused fixes and focused checks only.
