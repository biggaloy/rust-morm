# Brief: step 32, fix round 1 (review 1 and the owner's answers)

Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-32-proof-files` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-32-review-1.md` and INDEX Decisions "Step 32's review 1" and "Step 32's review 1 choices" (2026-12-27) on origin/main. Work on `step-32-proof-files` (PR #41, head `16f6ecd`; `git push origin HEAD:step-32-proof-files`, no force). Step 15 holds the next free IDs: add none; if you need one, stop at a clean commit and report it. When step 15's PR #40 merges, take `origin/main` in (merge, never rebase).

Fix, each with tests on real Postgres 15 to 18 that fail on the old code:

- **S32-1:** a column rename carries only names morm derived from that column; a user's check whose name merely matches is left alone.
- **S32-2:** "up reaches the models exactly" compares everything the models declare: sequences (type, bounds), enum labels, defaults, and the rest R-0590 names; `serial` to `bigserial` and an added enum label are written and proven.
- **S32-3 (owner: down restores them):** the down recreates a dropped table's triggers and grants (and comments, policies and other per-table objects the catalog holds) from the catalog; any object it still can't restore is named in the refusal with how to proceed.
- **S32-4 (a):** `makemigrations` proves and re-checksums an edited `--empty` migration, recording its real data effects (up and down); a loud README notice says what's proven.
- **S32-5:** the same change on two branches is reported as `diverged` with the way forward (`rebase-chain`), and `rebase-chain` handles it.
- **S32-6:** `rebase-chain` renumbers default-named folders without collisions, and a failure leaves the chain unchanged (no half rebase, no stale fingerprints).
- **S32-7:** the writer's `.writing` staging folders are never read as migrations; a crash leftover is cleaned or named.
- **S32-8 (owner: stable form plus object list):** the fingerprint is the SHA-256 of a defined, versioned canonical form (not `Debug`), and `meta.json` records the objects the chain manages so step 33's live read covers only those; R-0595 and step 33's text (and `manifest.json`) say this.
- **S32-9:** `mgr lint` plans the diff with the renames `was` answers, so a rename isn't linted as drop plus add.
- **S32-10 (owner: fuller table):** `min_postgres` knows the functions and syntax from Postgres 16 to 18 that models can use (every one review 1 lists, and others from the release notes), with a test per entry.
- **S32-11:** rule and statistics objects are built for R-1095; tests for a decision open in both directions recorded for both, and the trigger, index, constraint and partition-key kinds.
- **Nits S32-12 to S32-20:** fix the cheap ones in the same round (at least S32-12, S32-14, S32-15, S32-17, S32-19, S32-20); say which you left and why.

Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges.
