# Brief: step 14, fix round 2 (review 2 and the owner's answer)

Done head `63f320b`, CI failing in three integration jobs, R-0981, T-0311, T-0300, R-1238 changed, 2026-12-26. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of step 14's PR #35 (`plans/reviews/step-14-review-2.md`) is in on origin/main. Read it and INDEX Decisions "Step 14's review 2" and "Step 14's review 2 choices" (2026-12-25). Work on `step-14-statements` (head now `fbb27ed`; `git push origin HEAD:step-14-statements`, no force). First merge `origin/main` in (step 30's PR #34 has merged; never rebase), keeping both sides and regenerating `decisions_by_step.md`. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Fix, each with tests on real servers:

- **S14-16:** a guard gives back the pool's extra flag and the shared extras count whenever a call is dropped while its replacement opens the extra (timeout, cancel, panic); a test that drops a call at that point and then shows the pool opens an extra again and every pool on the server has its full room.
- **S14-17 (a):** `fit` counts extras open at that moment as used, so a pool started during another pool's replacement gets a `max` one lower, with the existing warning; a test.
- **S14-18:** extend T-0300 and add a database line to PgBouncer 1.26.1's existing drops-timezone instance (keeping R-1238's list of instances the same), so CI runs `standard_conforming_strings` through it: a role set to off still gets on where `options` pass, and the pool is refused where PgBouncer drops the setting.
- **Nits S14-19 to S14-21 (cheap):** correct choice 22's record (`\v` from Postgres 17), the two over-broad claims in `loom.rs`'s notes, and the PR body's merged step 41 figure.

No new IDs (step 31, beside you, holds the next free range). Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at about 173,469 merged).

Keep the PR body short: a section for this round, your own choices continuing from 29. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, the merge, how each finding was fixed, changed IDs, step 41's figure, your own choices, open questions, leftovers.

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
