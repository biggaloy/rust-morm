# Brief: step 14, review 3 (fix rounds 2 and 2b)

Done: `reviews/step-14-review-3.md` at `9220cfc`, S14-22 and S14-23 block, S14-24 nit, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-14-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 14 (statement caches and fragments), PR #35 (repo `biggaloy/rust-morm`, branch `step-14-statements`, head `c96e170`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review, focused on fix rounds 2 and 2b.

Scope: `git diff fbb27ed origin/step-14-statements`, leaving out what the merge of main brought in. Read `plans/reviews/step-14-review-2.md`, INDEX Decisions from "Step 14's review 2" to "Step 14's fix round 2b" on origin/main, `plans/briefs/step-14-fix-2.md` and `-fix-2b.md`, and the PR body's round 2 and 2b sections (choices 30 to 33).

Check, grading every finding *blocks* or *nit*, on real servers (Postgres 15 to 18, PgBouncer where a case says):

- S14-16 (the extra given back on a dropped call), S14-17 (a) (open extras counted when sizing a pool) and S14-18 (standard_conforming_strings through PgBouncer 1.26.1 in CI) as decided; the guard can't double-return or leak under any drop point, and the shared count can't go negative or wrong across pools.
- **Round 2b's library fix in step 29's code** (`crates/morm-migrate/src/scratch.rs` `drop_database`): when `DROP DATABASE ... WITH (FORCE)` is refused with 42501 (an autovacuum worker the role can't signal), it ends the sessions it may end and drops without FORCE. Say whether it can ever end a session that isn't on a morm scratch database or that belongs to another live run, whether the 5 s wait and the error that names a remaining session are right, and whether the new test proves it on 15 to 18. R-0543's text: does it need to say this?
- The role-limit test's wider epoch (2 s to 5 s, in `63f320b`): say whether it still proves what T-0311 asks, or hides a timing bug in the library.
- Choices 30 to 33 are sound; the changed R-0981, T-0311, T-0300 and R-1238 say what the code does.
- Checks: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `c96e170` (both runs); PR #35 merges cleanly with origin/main (step 31's PR #39 is being finished beside it); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-14-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S14-22`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #35 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #35 (merge commit, full head SHA), marks step 14 done, deletes the branch, and starts step 15. Otherwise focused fixes and focused checks only.
