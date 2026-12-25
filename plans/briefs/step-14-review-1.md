# Brief: step 14, review 1 (deep)

Done: `reviews/step-14-review-1.md` at `d72d26f`, S14-1 to S14-9 block, six nits, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-14-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 14 (statement caches and fragments), PR #35 (repo `biggaloy/rust-morm`, branch `step-14-statements`, head `c3285eb`). You did not write it. It was built by three agents in turn. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-14-statements`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 14's Reads list names), step 14's file and everything its Reads list names, on the PR branch; on origin/main, INDEX Decisions from "Step 14 built in part" to "Step 14's part 3 question" (2026-12-25), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 14's IDs, on real servers (Postgres 15 to 18, PgBouncer and the standby job where the requirement says). Above all: the fragment scanner can never hide or invent a `$n` (every quoting form, comment, dollar quote, `U&`, operators); no statement ever runs against a stale plan or a stale session and returns wrong rows; every SQLSTATE maps to the right typed error, every statement path maps through `pg_error`; the caches are bounded and can't grow without limit; the stale-session machine's ordering is sound (the loom tests: say whether they cover every interleaving the step text asks); a replacement connection never exceeds the connection budget except as the plan allows.
- **Changes to earlier steps' code and tests** (`Db::__client` removed, step 11 and 12 tests rewritten to one statement per checkout per the owner's Q4, a fatal server error discarding its connection, choice 8; R-0697's change; `__UNIQUES` on every model; the hidden `Db::__runs` and `Db::__opens` hooks) keep those steps' requirements and tests whole: say for each rewritten test whether it still proves its requirement.
- **Plan text moved to other steps** (R-1309 and T-0347, R-1314 and T-0348 to step 15; R-1310 to R-1312 to steps 17 to 19; R-1313 to step 17; the in-transaction clauses to step 20's T-0312): each is clear enough for that step to build and nothing step 14 owned was dropped.
- **The agents' own choices 1 to 20** are sound. Look hard at choice 3 (32-bit shape fingerprints), choice 8 and choice 9.
- **A flaky test:** part 3 reports `a_stale_trigger_and_a_0a000_whose_unnamed_run_meets_a_stale_function_are_answered_in_another_session` failed once in CI on PgBouncer 1.26.1, because `server_round_robin` doesn't guarantee another server session; say how to make it deterministic without weakening what it proves.
- **CI and new workflow pieces** (the locale script, the loom step, `MORM_TEST_LOG`, the standby job's changes, the wrapped cluster scripts, `repo_policy.rs`) are right.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 178,129 here, about 179,885 with step 30's PR #34), `decisions_by_step.py`; CI green on the head (both runs); the PR body accurate; whether the PR merges cleanly with origin/main and beside PR #34.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-14-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S14-1, S14-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #35 is ready.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings (merging main in first if needed, keeping `budget.py` passing); then review 2, review 3 only if needed; then the coordinator merges (step 14 isn't one the owner approves).
