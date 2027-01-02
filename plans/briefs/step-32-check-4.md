# Brief: step 32, focused check 4 (fix round 3)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-32-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below.

---

You are the independent checker of step 32's fix round 3 on PR #41 (repo `biggaloy/rust-morm`, branch `step-32-proof-files`, head `67b72981`). You did not write it. A focused check under "Review cap" in `plans/coordinator-briefs.md`: only `git diff 5c199f64 origin/step-32-proof-files`, leaving out what the merge of main brought in, but look hard at the new code.

Read `plans/reviews/step-32-review-3.md`, INDEX Decisions "Step 32's review 3" and "Owner answers (2027-01-01)", `plans/briefs/step-32-fix-3.md`, and the PR body's fix round 3 section (choices 49 to 54). On real Postgres 15 to 18, grading every finding *blocks* or *nit*:

- **S32-33 to S32-41** fixed: rerun review 3's own cases, and confirm the new tests catch each defect.
- **`rows.rs` (S32-36, Q8):** leaving rows out can't hide a real fault: a broken trigger, the up's own bad row, a chain's old constraint, a wrong backfill. Try constraints that refuse every row, several constraints at once, foreign keys between tables that lose rows, partitions, and a large model set (time and termination). The `NOT PROVEN:` lines and `left_out` name everything left out, and the README says so.
- **S32-34:** the widened comparison refuses nothing ordinary, as superuser and as a plain `CREATEDB` role.
- **S32-35:** R-0600's text works for the first migration and every later one.
- **S32-37, S32-38:** no ordinary hand-written migration is now needlessly `lossy` without the developer being told why.
- R-0576's new text (step 38) fits that step.
- `cargo doc -D warnings` is said to fail on `crates/morm-admin/src/cli/mgr/lint.rs:162`: say whether this PR or main brings it in.
- Checks: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head, both runs; the PR body accurate; how it merges with origin/main and PRs #40, #47 and #48.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-32-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S32-42`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #41 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`; anything that behaves wrongly, loses data or misleads goes to the owner.
2. Nothing blocking: merge PR #41 (the owner's go-ahead while the permission system refuses merges), mark step 32 done, start step 33.
