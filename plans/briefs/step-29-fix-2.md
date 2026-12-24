# Brief: step 29, fix round 3 (review 2)

Done: head `6bf52ae`, CI green, R-0543, R-0546, R-0595 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-29-schema-ir` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of step 29's PR #32 (`plans/reviews/step-29-review-2.md`) is in on origin/main. Read it and INDEX Decisions "Step 29's review 2" and "Step 29's review 2 choices" (2026-12-24). Work on `step-29-schema-ir` (head now `06031b8`; `git push origin HEAD:step-29-schema-ir`, no force). PRs #32 (step 29) and #33 (step 56) conflict in `ci.yml` and `repo_policy.rs`; if the other has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Step 41 is at about 179,985 of 180,000: keep `budget.py` passing.

Fix, each with tests on real Postgres 15 to 18:

- **S29-14:** `read_in` (and `read`) pins, locally to its transaction, every setting that changes how Postgres prints a type or expression in the catalog (`DateStyle`, `IntervalStyle`, `standard_conforming_strings`, `TimeZone`, `extra_float_digits`, `bytea_output` and any other you find), to the values scratch uses, and restores them afterwards. Test with a role that sets each one otherwise: defaults, CHECKs, views and index predicates read equal to scratch.
- **S29-15:** the scratch cleanup is something the caller awaits (e.g. an async `finish()`), used on every path in step 29's own code; the `Drop` guard stays as a fallback. Write into step 32's text that `makemigrations` awaits it on every exit path (errors, timeout, Ctrl-C). The owner chose (b) for killed processes: a README line that a leftover `morm_scratch_<hex>` database is safe to drop, and `makemigrations` (step 32's text) drops at start this role's scratch databases that have no session and are over an hour old; build the sweep function in step 29 with a test.

Add no new IDs while step 56 might need them; if one is unavoidable, use the next free (R-1309, T-0346) only after checking origin/main's state file, or stop and report. Step text changes in the step files and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 14. Before reporting: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (focused on this round; the last review); then the coordinator merges.
