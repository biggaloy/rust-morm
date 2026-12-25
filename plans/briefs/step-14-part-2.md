# Brief: step 14, build part 2 (finish the step and the owner's answers)

Done: head `020fbfd`, CI green, new R-1309 to R-1312 and T-0347, four questions, parts left, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are finishing step 14 (statement caches and fragments) of the rust-morm build. Repo `biggaloy/rust-morm`. An earlier agent built most of it in PR #35 (branch `step-14-statements`, head `6b8345c`, CI green) but left parts unbuilt. Read `plans/plan-approved/rules.md`, `contracts.md` (or the sections step 14's Reads list names), `steps/14-statements.md` and what its Reads list names; on origin/main, INDEX Decisions "Step 14 built in part" and "Step 14's questions" (2026-12-25); and the PR body, which lists what's left. Work on `step-14-statements` (`git push origin HEAD:step-14-statements`, no force). If step 30's PR #34 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Owner's answers to the PR's questions:

- **Q1:** R-1104's per-statement decoder choice (and T-0222's `from_row`/`from_row_as` part) moves to the step that builds row reading (find which of steps 17 to 19 owns `from_row`; write it into that step's text with its test obligation, and narrow step 14's R-1104 and T-0222 to what step 14 builds).
- **Q2:** the in-transaction clauses of T-0151, T-0153 and T-0311 (`.retry(1).transaction`, `SchemaChanged` inside a transaction, savepoints) move to step 20's T-0312 (step 20's text), and step 14's text narrows to match.
- **Q3:** `#[model]` emits a hidden constant listing its unique indexes (fields per index), available without `morm_mgr`; step 14 maps a unique violation to `Unique { field }` through it, with a test; steps 17 to 19's text says their writes pass it in.
- **Q4:** the rewritten step 11 and 12 tests stand.

Then build and test everything the PR body lists as left, each on real Postgres 15 to 18 (and PgBouncer and the standby job where the case says): T-0311's remaining cases, T-0152's, T-0306's, T-0314's, T-0318's step-pausing hook and moved-`<n>` cases, and a test for `TransactionTimeout`. If a case can't be built as written, stop and report it with options; don't drop it.

New IDs, if any, start at R-1309 and T-0347 (step 30, beside you, adds none). Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at about 177,856 of 180,000).

Keep the PR body short: a section for this round, your own choices continuing from 7, and mark the questions answered. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, what you built and tested (against the PR's list of what was left), changed and new IDs, step 41's budget figure, your own choices, open questions, anything still left.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), then the review cap; then the coordinator merges (step 14 isn't one the owner approves).
