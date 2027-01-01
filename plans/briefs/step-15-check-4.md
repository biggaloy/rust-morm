# Brief: step 15, focused check 4 (fix 3)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-15-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below.

---

You are the independent checker of step 15's fix 3 on PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `2f623d9572ad79011f67df9bd8b05a0506073abc`). You did not write it. A focused check under "Review cap" in `plans/coordinator-briefs.md`: only `git diff ffb7e930 origin/step-15-reads`, leaving out what merges of main brought in, but look hard: it replaces a run path in step 14's code and adds a wire watcher (`crates/morm/src/wire.rs`).

Read `plans/reviews/step-15-check-3.md`, INDEX Decisions "Step 15's focused check 3" and "Owner answers (2027-01-01)", `plans/briefs/step-15-fix-3.md`, and the PR body's fix 3 section (choices 38 to 45, the open question). On real Postgres 15 to 18 and both PgBouncers where you can, grading every finding *blocks* or *nit*:

- **S15-19 to S15-27** fixed: rerun check 3's own cases in every mode, under and over 200 rows, with TLS and without. No read can hang any more; try to find one that does (nested arrays, domains, ranges, composites of unseen types, `RETURNING`, streams, pipelined or cancelled calls, a type changed between the prepare and the run).
- **`wire.rs`:** it parses the driver's messages rightly when they're split, joined or large; it can't mistake a user's SQL or data for the lookup, nor miss it after a driver update (is there a test that would notice?); its cost on every run, in the modes that use it and those that don't; the connection really closes and its slot and budget come back.
- **Choice 40:** a unique comment on each pooled run's text adds a statement to PgBouncer's cache and the server each time. Measure what that does over many runs: server memory, `max_prepared_statements` eviction pushing out the app's own cached statements, PgBouncer's memory, `pg_stat_statements`. Say if it blocks, and what else would work.
- **Choices 39, 41, 42, 43 and 45:** sound, and told to the user where they can notice them. Caches off: raw SQL in one transaction can't break statements that refuse a transaction block, or leave one open.
- **S15-22's cost table** is true in every mode, by counting.
- **The C2 panic's test** fails without `has_slot`.
- New and changed text (R-0716, R-1242, R-1243, R-1314, R-1316, T-0349 to T-0351) says what the code does, and R-1316 is what step 20 needs.
- The open question (step 45's T5) is with the owner: check its facts, don't grade the choice.
- Checks: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head, both runs; the PR body accurate; how it merges with origin/main and PRs #41, #47, #48 and #49. For #48 and #49 resolve the conflicts in scratch, keeping both sides, and run the stale, pool, reads, unnamed and slow-exit tests on the result.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-15-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S15-28`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #40 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`; anything that behaves wrongly, loses data or misleads goes to the owner.
2. Nothing blocking: merge PR #40 (the owner's go-ahead while the permission system refuses merges), mark step 15 done, delete `wip/pooler-c2-panic`, start step 16.
