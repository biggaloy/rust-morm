# Brief: step 32, build part 2 (the owner's answers)

Done: head `d40d8da`, CI green, R-0587 and R-0619 changed, Q5 raised (answered (a)); part 3 sent to the same agent, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-32-proof-files` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Step 32 (proof pipeline, files and decisions) is built in part: PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `4d61ef9`). Read `plans/plan-approved/rules.md`, `contracts.md`, `steps/32-proof-files.md` and what its Reads list names, the PR body, and INDEX Decisions "Step 32 built" and "Step 32's questions" (2026-12-27) on origin/main. Work on `step-32-proof-files` (`git push origin HEAD:step-32-proof-files`, no force). Step 15 is being finished beside you and holds the next free IDs, so add none; if you need one, stop at a clean commit and report it. When step 15's PR #40 merges, take `origin/main` in (merge, never rebase). If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Build the owner's answers:

- **Q1:** `phase` stays `null` until step 41 (as built); say so in the step text if it doesn't.
- **Q2:** a down's lossy changes aren't asked at `makemigrations`; `rollback` refuses a lossy down unless `--accept-data-loss` (step 33's text must say this; if it doesn't, say so in the report rather than editing step 33).
- **Q3:** rename evidence for rows and sizes is left to `migrate`'s preflight (step 33); "not known on scratch" stays.
- **Q4:** a table rename also renames the table's key, constraint, index and sequence names that follow morm's naming from the old table name, in the up, with the down renaming them back; names a user wrote by hand are left alone. Proof and tests on Postgres 15 to 18 (with an identity column, a serial, a foreign key pointing at the table, and a hand-named constraint), and remove choice 14's README notice.
- Also record in the step 31 text the R-0619 reword you made (already in the PR); the coordinator records it in INDEX.

Keep the PR body short: a "Part 2" section, questions 1 to 4 marked answered, your own choices continuing from 18. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each answer was built, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), graded, under "Review cap"; fix, review 2, review 3 only if needed; then the coordinator merges.
