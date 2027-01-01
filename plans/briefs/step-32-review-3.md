# Brief: step 32, review 3 (fix round 2)

Started 2026-12-31 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-32-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 32 (proof pipeline, files and decisions), PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `5c199f64`). You did not write it. This is review 3, the last full review under "Review cap" in `plans/coordinator-briefs.md` on origin/main.

Scope: `git diff 7e08324 origin/step-32-proof-files`, confirming nothing earlier regressed. Read `plans/reviews/step-32-review-2.md`, INDEX Decisions from "Step 32's review 1 choices" to "Step 32's fix round 2" on origin/main, `plans/briefs/step-32-fix-2.md`, and the PR body's fix round 2 section (choices 40 to 48).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18):

- Each of S32-21 to S32-32 fixed as recommended. Rerun review 2's own cases; the fixer didn't run the new tests on the old code, so confirm the tests would catch each defect (by breaking the new code where the old won't compile).
- **S32-21, `snapshot.rs`:** what it leaves out of the catalog comparison is harmless; no false refusal on ordinary models; choice 40 (it runs only when the IR's comparison finds nothing) hides nothing; choice 44's named refusals are clear and say how to go on.
- **S32-22, `effect.rs`:** try to get a losing statement recorded as `none`, up and down (functions with side effects, CTEs, `DO`, `SELECT` calling a function, casts, defaults, triggers, comments and quoting that hide a statement).
- **S32-23:** `rebase-chain` stopped at each point, the finishing run too.
- **S32-24:** R-0600's text is what step 33 needs and fits step 41.
- **S32-25 to S32-27, `features.rs`:** false hits on SQL that older versions run (choices 47, 48), and misses not covered by the README's wording.
- Questions 7 (added enum label) and 8 (a hand-written `NOT VALID` constraint refused when the synthetic rows break it) are with the owner: check question 8's facts, don't grade the choices.
- Checks: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `5c199f64`, both runs; the PR body accurate; how PR #41 merges with origin/main and PR #40.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-32-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S32-33`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #41 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Anything that behaves wrongly, loses data or misleads goes to the owner: fix now with a focused check, or queue with a loud README notice.
2. Nothing blocking, and questions 7 and 8 answered and built: the coordinator merges PR #41 (merge commit, full head SHA) once it has taken main in, marks step 32 done, and starts step 33.
