# Brief: step 29, review 2

Done: `reviews/step-29-review-2.md` at `5c28fbb`, S29-14 and S29-15 block, S29-16 nit, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-29-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 29 (schema IR, catalog and scratch), PR #32 (repo `biggaloy/rust-morm`, branch `step-29-schema-ir`, head `06031b8`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 7515bfa origin/step-29-schema-ir`). Read `rules.md`, `contracts.md` (or the sections step 29's Reads list names), step 29's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-29-review-1.md`, INDEX's step 29 Decisions entries (from "Step 29 built" to "Step 29's review 1 choices"), `plans/briefs/step-29-fix-1.md`, and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's S29-1 to S29-13 and the owner's answers fixed as decided, on real servers (15 to 18). Above all: the reader never misses, doubles or confuses an object a diff would then drop or create (the newly found partitioned-table grants bug: check every other object kind for the same filter mistake); the string-continuation rule matches Postgres's lexer in every mode; scratch databases are never left behind.
- **Choice 13:** step 41's Reads list now names only step 29's "Managed enums" part. Read step 41's text and say whether it relies on anything else in step 29 (the IR, the reader, scratch, R-0528, R-1174, R-1183) that it no longer reads; if so, that's a blocking gap (step 41 is at about 177,641 of 180,000 now, so say what it could read instead within the cap).
- The fix round's choices 9 to 14 are sound; the changed R-0595 (step 32 reads and replays the chain; fingerprints in meta.json), R-1064 (step 39) and R-1174 say what later steps must build and nothing more; step 32's new Reads entries are right.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #32 merges cleanly with origin/main (step 56's PR #33 conflicts with it in `ci.yml` and `repo_policy.rs`; the second to merge takes main in); the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-29-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S29-14`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #32 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking, then review 3 only if needed; then the coordinator merges (step 29 isn't one the owner approves).
