# Brief: step 15, focused check 3 (fix 2)

Started 2026-12-28 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-15-check-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 15's fix 2 on PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `ffb7e93`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: only what fix 2 changed, but look hard, because S15-14's fix adds a new run path (`crates/morm/src/lookup.rs`) to step 14's code.

Scope: `git diff c9d7256 origin/step-15-reads`, leaving out what merges of main brought in. Read `plans/reviews/step-15-review-2.md`, INDEX Decisions from "Step 15's review 2 choices" to "Step 15's fix 2 question" on origin/main, `plans/briefs/step-15-fix-2.md`, and the PR body's fix 2 section (choices 28 to 37).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18, PgBouncer 1.20.1 and 1.26.1 with caches on and off):

- **S15-13:** `least(count(*), $n)` keeps the uncapped plan and agrees with `fetch`.
- **S15-14, the lookup path:** no unnamed run can still hit tokio-postgres's mid-result lookup (try a raw read of a never-seen enum, domain over an enum, array of an enum, composite, range, and a `.custom_plan()` read, over 200 rows, straight and behind both poolers); the describe (`PREPARE` plus `pg_prepared_statements.result_types` on 16+, the driver's prepare on 15) can't run user SQL twice, can't break a user's transaction or a pooler session, leaves no statement behind, and costs what choice 31 says; the caches-off refusal (owner: at first read) fires before anything is sent. Compare R-0716 and R-1314's new text with what the code does.
- **The step 14 fix** (`Hand::has_slot` in `exec::run`): sound, and no other path has the same panic.
- **Choices 28 to 37**, especially 29 (a failed lookup at open fails nothing), 30, 33 and 35.
- **The new T-0349** and its test.
- Checks: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 14 at 177,038, step 41 at 174,984), `decisions_by_step.py`; CI green on `ffb7e93` (both runs); the PR body accurate; PR #40 merges cleanly with origin/main and with step 32's PR #41.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't download anything (PgBouncer runs in CI; if you need it locally, use only a build already verified by `start_pgbouncer.sh`'s pinned hash, or rely on CI). If the permission system refuses something, don't rephrase the command to get past it; report it. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-15-check-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S15-19`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #40 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #40 (merge commit, full head SHA), marks step 15 done, deletes the branch, tells step 32 to take main in, and starts steps 16 and 17 (one at a time adding IDs).
