# Brief: step 29, review 3 (fix round 2)

Done: `reviews/step-29-review-3.md` at `33d1a35`, S29-17 and S29-18 block, two nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-29-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 29 (schema IR, catalog and scratch), PR #32 (repo `biggaloy/rust-morm`, branch `step-29-schema-ir`, head `6bf52ae`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review, focused on fix round 2.

Scope: `git diff 06031b8 origin/step-29-schema-ir`. Read `plans/reviews/step-29-review-2.md`, INDEX Decisions "Step 29's review 2 choices" and `plans/briefs/step-29-fix-2.md` on origin/main, R-0543, R-0546 and R-0595 on the branch, and the PR body's fix round 2 section (choices 15 to 19).

Check, grading every finding *blocks* or *nit*, on real Postgres 15 to 18:

- S29-14: the pinned list (`catalog::PINNED`) covers every setting that changes how Postgres prints a catalog expression (check `client_encoding`, choice 15's exclusion, and anything else: `lc_numeric`, `lc_time`, `xmlbinary`, `xmloption`, `intervalstyle` variants); each is restored, including after an error; the reader reads the same whatever the role, database or session sets. The CI locale step (`localedef` in every job that runs the migration tests, pinned in `repo_policy.rs`) is sound.
- S29-15 and the owner's (b): `Scratch::finish()` leaves nothing behind on every path; the sweep (choices 16 and 17: the server clock in the name, only this role's, no FORCE, skips busy and young ones) can never drop a database that isn't a stale morm scratch database, including another live `makemigrations`'s; R-0595 tells step 32 exactly what to call.
- Choices 15 to 19 are sound; the changed IDs say what the code does or what later steps must build, and nothing more.
- Checks: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `6bf52ae` (both runs); PR #32 merges cleanly with origin/main (step 56's PR #33 conflicts with it in `ci.yml` and `repo_policy.rs`); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S29-16). Don't read or run `plans/models/`. Don't start subagents of your own (the common rules forbid it). Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-29-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S29-17`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #32 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #32 (merge commit, full head SHA) if it merges cleanly, marks step 29 done and deletes the branch. Otherwise focused fixes and focused checks only.
