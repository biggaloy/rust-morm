# Brief: PR #50, review 1 (cached reads never decode by an old type)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/pr-50-review.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below.

---

You are the independent reviewer of PR #50 (repo `biggaloy/rust-morm`, branch `fix-cached-types`, head `02288f4d`). You did not write it. This is review 1, the deep one, of everything in `git diff origin/main...origin/fix-cached-types`.

Read `plans/reviews/cached-types-design.md`, `plans/briefs/cached-types-build.md`, INDEX Decisions "Cached reads that decode by an old type, design (2027-01-02)" and "Owner answers (2027-01-02)", and the PR body (choices 52 to 59). On real Postgres 15 to 18, direct and through PgBouncer 1.20.1 and 1.26.1 (prepared statements kept and not), grading every finding *blocks* or *nit*:

- **No wrong value, ever:** rerun the design's reproductions and its stress run, and write your own shapes: model reads, `RETURNING`, streams, pages past the row limit, raw SQL, `SELECT *` with columns moved, renamed or swapped, functions, `CALL`, `FETCH`, `EXECUTE` in any spelling or behind comments, domains, composites, arrays, enums swapped; on direct connections too. No write runs twice and none is lost.
- **The wire code:** it drops a `Parse` and points a `Bind` at another statement. Fuzz it with messages split and joined at any byte; overlapping runs, holds, dropped calls and streams, errors mid-pipeline, `COPY`, cancels, a statement closed while a run is in flight, TLS; what happens when the named statement isn't on that server session (a PgBouncer that forgot it, a new session, `DEALLOCATE ALL`).
- **The keep-aside** (answer B): its 16 MB limit holds per connection and in total memory across a pool, a dropped call frees it, a cancel works during it, a lookup that fails or never answers ends; the error over the limit is clear and its loud notice true.
- **Answers A to E built as decided;** check choice 58 against D in particular, and choices 54, 56 and 59 against what steps 14 and 15 promise.
- **Cost** beside `origin/main` and plain tokio-postgres for 1, 10 and 10,000 rows, and allocations.
- **The tests** fail without each part (break the code yourself), and use the stopped clock where they depend on a window.
- Changed and new texts (R-0716, R-1309, R-1313, R-1316, R-1317, T-0350, T-0351, T-0353, `contracts.md`, the README) say what the code does; R-0716's shortening lost no rule.
- Checks: `check_coverage.py` both forms, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head, both runs (queued when this was written: wait for it at the end); merges with origin/main and PRs #41, #48 and #49.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/pr-50-review.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `P50-1`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #50 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. Fixes by the build agent, a focused check, then the owner's go-ahead to merge; delete `wip/cached-types-design`; start step 16.
