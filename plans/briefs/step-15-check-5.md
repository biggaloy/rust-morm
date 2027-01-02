# Brief: step 15, focused check 5 (fix 4)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-15-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below.

---

You are the independent checker of step 15's fix 4 on PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `b834826c`). You did not write it. A focused check under "Review cap" in `plans/coordinator-briefs.md`: only `git diff 2f623d95 origin/step-15-reads`, leaving out what the merge of main brought in. Look hardest at `crates/morm/src/wire.rs`, which now rewrites the driver's messages on every connection behind a pooler.

Read `plans/reviews/step-15-check-4.md`, INDEX Decisions "Owner answers (2027-01-01)" and "Step 15's focused check 4 (2027-01-02)", `plans/briefs/step-15-fix-4.md`, and the PR body's fix 4 section (choices 46 to 51, the open questions). On real Postgres 15 to 18 and both PgBouncers (prepared statements kept and not), grading every finding *blocks* or *nit*:

- **S15-28 to S15-35** fixed: rerun check 4's own cases, and confirm the new tests catch each defect.
- **The wire rewriting:** right for messages split or joined at any byte, large ones, `COPY` in both directions, cancels, errors mid-pipeline, several calls on one connection (holds, streams dropped early, a statement's late close), and TLS; no user data or SQL can be taken for a message or a name; lengths stay right; what a driver update would break, and whether a test would notice. Fuzz it or write a property test in scratch.
- **The unnamed statement:** nothing else on the connection can replace it between the prepare and the run; its cost beside `2f623d95` and beside plain tokio-postgres, measured, for raw SQL and for an ordinary cached read behind a pooler.
- **Choice 48:** a never-met type that becomes an error: how likely in ordinary use (first use of an enum behind a pooler with the caches on?), and is the message clear?
- **The no-rerun rule** (S15-31, choice 49): complete, and it breaks no recovery that step 14 promises.
- The README's round trips and notices are true; new and changed texts (R-0393, R-0677, R-0707, R-0716, R-0718, R-0983, R-1253, R-1309, R-1314, R-1316, T-0350 to T-0352) say what the code does.
- The open questions (step 45's T5; joined queries in step 20) are with the owner: check their facts, don't grade the choices. S15-36 has its own design pass: don't raise it.
- Checks: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 14 at 178,181), `decisions_by_step.py`; CI green on the head, both runs; the PR body accurate; merges with origin/main and PRs #41, #47, #48 and #49: resolve #48's and #49's conflicts in scratch and run the stale, pool, pooler, reads, unnamed and slow-exit tests on the result.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-15-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S15-37`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #40 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: merge PR #40 (the owner's go-ahead while the permission system refuses merges), unless the owner wants S15-36 first; mark step 15 done, delete `wip/pooler-c2-panic`, start step 16.
