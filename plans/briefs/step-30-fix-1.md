# Brief: step 30, fix round 1 (review 1 and the owner's answers)

Done: head `84f70d8`, CI green, IDs changed in steps 30, 32, 33, 34, 39, one question, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-30-schema-diff` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 30's PR #34 (`plans/reviews/step-30-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 30 built", "Step 30's questions", "Step 30's review 1" and "Step 30's review 1 choices" (2026-12-25). Work on `step-30-schema-diff` (head now `ca66051`; `git push origin HEAD:step-30-schema-diff`, no force). If step 14's PR merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Fix, each with tests on real Postgres 15 to 18:

- **Q3 (a) and S30-7:** on Postgres 15 and 16, R-1199's op and `add_identity` on a partitioned table are refused with exit code 2 and a clear message; R-1199 (and the requirement for `add_identity`) and T-0274 say so for those versions.
- **Q1, Q2:** step 39's text gains that the reader treats a partition default equal to its parent's as the parent's, and that preflight refuses dropping a partitioned or inherited table (step file and `manifest.json`).
- **S30-1:** a column that stops being generated uses `ALTER ... DROP EXPRESSION` (values kept); a changed generated expression keeps the column's privileges (and comments, and anything else drop-and-add would lose), or declares exactly what it loses.
- **S30-2:** a table's column ops are ordered by dependency (a generated column after the columns it reads when adding, before them when dropping, around a type change of a column it reads), with tests for the three failing diffs.
- **S30-3:** `drop_extension` runs after the type and default changes that stop using it; tests with `citext` and `uuid_generate_v4()`.
- **S30-4:** a type change on a foreign key's column declares the other table's `ACCESS EXCLUSIVE` lock and the step takes it first, in name order.
- **S30-5:** dropping an identity column, or a table with one, gets the R-1200 preflight (exit code 2 before the first step).
- **S30-6:** `drop_identity` declares data loss (its down reuses deleted keys).
- **S30-8:** the T-0119 test with rows compares every row's values, not only counts.
- **S30-9:** loud README notices for R-0547's name clash, R-1200's refusal and the Q3/S30-7 refusal, with what to do.
- **S30-10:** steps 32, 33 and 34's text each say that `makemigrations`, `migrate` and `rollback` run step 30's preflight checks for the ops they apply (and how `migrate` finds them from the migration files), with a test obligation in each covering T-0274's command-level part.
- **Nits S30-11 to S30-16 (cheap):** fix them in the same round.

Step 14, beside you, holds the next free IDs: write S30-10's test obligations into existing T- obligations' text where they fit; if a new ID is unavoidable, stop at a clean commit and report it. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at about 177,856 of 180,000).

Keep the PR body short: a section for this round, your own choices continuing from 12. Before reporting: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 30 isn't one the owner approves).
