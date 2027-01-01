# Brief: step 32, review 2 (fix round 1)

Started 2026-12-31 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-32-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 32 (proof pipeline, files and decisions), PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `7e08324`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check of fix round 1.

Scope: `git diff 16f6ecd origin/step-32-proof-files`, leaving out what merges of main brought in. Read `plans/reviews/step-32-review-1.md`, INDEX Decisions "Step 32's review 1" and "Step 32's review 1 choices" on origin/main, `plans/briefs/step-32-fix-1.md`, and the PR body's fix round 1 section (choices 29 to 39, question 7).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18):

- Each of S32-1 to S32-11 fixed as decided, with tests that fail on the old code; the nits S32-12 to S32-20 as the PR body says; nothing the fixes changed breaks an earlier step-32 requirement or another step's text.
- **S32-2 and S32-3**, the new ops (`set_sequence`, `drop_attached`, `restore_attached`, owned sequences on the table and column ops): up, down, up on tables with everything attached; what can't be restored is named, never silently lost (choices 31, 32).
- **S32-4:** the sealing of a hand-written migration can't record a wrong data effect as safe (choice 33), and nothing runs an unsealed one.
- **S32-5, S32-6:** `rebase-chain` killed at each point leaves a chain that is either unchanged or finished by the next run.
- **S32-8:** the canonical form is unambiguous (no two schemas share one) and stable; `objects` is what step 33 needs (choice 35).
- **S32-10:** the feature table against the release notes, and its tokenizer's false hits and misses (choice 38).
- Changed text in steps 31, 32 and 33 and `manifest.json` says what the code does; README notices are loud and true.
- Question 7 (an enum's added label is refused until step 51) is with the owner: check that the refusal is clear, don't grade the choice.
- Checks: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `7e08324`, both runs; the PR body accurate, its CI line included; how PR #41 merges with origin/main and step 15's PR #40.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-32-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S32-21`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #41 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #41 (merge commit, full head SHA) once it has taken main in, marks step 32 done, and starts step 33.
