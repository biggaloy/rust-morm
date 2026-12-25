# Brief: step 30, review 1 (deep)

Done: `reviews/step-30-review-1.md` at `0539e20`, S30-1 to S30-10 block, six nits, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-30-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 30 (diff and typed ops), PR #34 (repo `biggaloy/rust-morm`, branch `step-30-schema-diff`, head `ca66051`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-30-schema-diff`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 30's Reads list names), step 30's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 30 built (2026-12-25)" and "Step 30's questions (2026-12-25)", and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 30's IDs: built as written, with tests that prove it on real servers (15 to 18). Above all: no op ever loses data it doesn't declare as lossy; every op's declared locks, rewrite and scan match what Postgres does on every supported version; every op's inverse restores exactly what was there (rows, defaults, identity values, constraints, indexes, comments, grants); the plan's ordering can never fail or deadlock on a valid diff; a precondition never passes when the op hasn't run; the diff never misses a difference the schema IR records, or invents one.
- **CI:** green on both runs of the head (the report names one run; check the pull-request run too); the new CI step (`model_checks` under `--cfg morm_mgr`), the `Migration suite` guard (T-0135) and the changed `repo_policy.rs` are right.
- **The agent's own choices 1 to 12** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 2 (which type changes count as widening), choice 4 (a changed generated expression drops and re-adds the column: say whether that loses data the op doesn't declare) and choice 7 (preflights built here and called later: say whether steps 32 to 34's text says so).
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at about 177,856 of 180,000), `decisions_by_step.py`; the PR body accurate; whether the PR merges cleanly with origin/main (step 14 is being built beside it).

The owner has answered the PR's three questions (Q3 (a): on Postgres 15 and 16, R-1199's op on a partitioned table is refused with exit code 2, and R-1199 and T-0274 get wording for those versions; Q1 and Q2: step 39's text gains that the reader treats a partition default equal to its parent's as the parent's, and that preflight refuses dropping a partitioned or inherited table). The fix round writes them; don't re-decide them. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-30-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S30-1, S30-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #34 is ready apart from the owner's answers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers (merging main in first if needed, keeping `budget.py` passing; no new IDs while step 14 holds the range); then review 2, review 3 only if needed; then the coordinator merges (step 30 isn't one the owner approves).
