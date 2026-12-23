# Brief: step 13, review 3 (fix round 2)

Done: `reviews/step-13-review-3.md` at `8782452`, nothing blocks, S13-18 and S13-19, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-13-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 13 (numbers and special types), PR #24 (repo `biggaloy/rust-morm`, branch `step-13-types`, head `3618b32`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review, focused on fix round 2.

Scope: `git diff 168e64a origin/step-13-types`. Read `plans/reviews/step-13-review-2.md`, INDEX Decisions "Step 13's review 2" and "Step 13's review 2 choice", `plans/briefs/step-13-fix-2.md` on origin/main, R-1208 on the branch, and the PR body's "Fix round 2" section.

Check, grading every finding *blocks* or *nit*:

- S13-15 as decided: one built-in list in morm-core serves both step 13's unknown-type check and step 09's array reading; an underscore name of any built-in reads as that element's array and is refused or accepted exactly as the array is; every system catalog row type is refused. Look for anything that still slips through as "unknown" while being a Postgres built-in on 15 to 18 (schema-qualified `pg_catalog.` names, quoted names, case, `_` names of row types, `citext` and its array, domains over built-ins), and for any valid user type now wrongly refused (a user type or enum whose name starts with `_` or matches a catalog row name in another schema).
- Choice 18 is sound: a fixed `CATALOG_ROW` list taken from 17.11 and 18.6, with CI checking 15 and 16 against it; say whether a future Postgres adding a catalog can make it silently stale, and whether the test would catch that.
- Step 09's behaviour on arrays is unchanged apart from the wider list.
- Checks: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `3618b32` (both runs); PR #24 merges cleanly with origin/main (step 06's PR #17 may merge first; then it will conflict, and a fix takes main in); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S13-12 to S13-14, S13-16). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-13-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S13-18`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #24 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #24 (merge commit, `--match-head-commit` with the full SHA) if it merges cleanly, marks step 13 done and deletes the branch. If PR #17 merged first, a fix takes main in, then a focused check of the merge, then the merge.
