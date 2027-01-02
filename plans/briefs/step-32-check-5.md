# Brief: step 32, focused check 5 (fix 4)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-32-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below.

---

You are the independent checker of step 32's fix 4 on PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `e2c60c72`). You did not write it. A focused check under "Review cap" in `plans/coordinator-briefs.md`: only `git diff 67b72981 origin/step-32-proof-files`.

Read `plans/reviews/step-32-check-4.md`, INDEX Decisions "Owner answers (2027-01-01)" and "Step 32's focused check 4 (2027-01-01)", `plans/briefs/step-32-fix-4.md`, and the PR body's fix 4 section (choices 55 to 59, questions 9 and 10). On real Postgres 15 to 18, grading every finding *blocks* or *nit*:

- **S32-42's trigger half, S32-43, S32-44 and S32-45 to S32-49** fixed: rerun check 4's own cases, and confirm the new tests catch each defect.
- **Triggers and rules off for the retry:** it can't refuse a working migration (audit triggers, `BEFORE` triggers that normalise a value, `INSTEAD OF`, foreign-key triggers, a plain role that may not disable some triggers), nor hide a fault.
- **S32-43's `objects`:** built from the parent's list and what the up changed: renames, drops, a recreated object, a rebased chain, a hand-written migration. The gate still sees a real hand-made change to a managed object.
- **S32-46's printed effects** are true, and `--json`'s `effects` agrees.
- Changed texts (R-0593, R-0595, R-0949, R-0600, R-0601) say what the code does and fit steps 33 and 34.
- Questions 9 (S32-42's backfill half) and 10 (revoked default privileges) are with the owner: check their facts, don't grade the choices.
- Checks: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head, both runs; the PR body accurate; merges with origin/main and PRs #40, #47, #48 and #49.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-32-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S32-50`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #41 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Blocking findings, with the owner's answers to questions 9 and 10, go into one last small fix, checked on those lines.
2. Nothing left: merge PR #41 (the owner's go-ahead while the permission system refuses merges), mark step 32 done, start step 33.
