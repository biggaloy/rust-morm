# Brief: step 15, fix round 1 (review 1 and the owner's answers)

Done: head `907a53a`, CI green, R-0392 and R-1232 changed, S15-11 raised (answered (b), built by the same agent), 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-15-reads` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 15's PR #40 (`plans/reviews/step-15-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 15's review 1" and "Step 15's review 1 choices" (2026-12-27). Work on `step-15-reads` (head now `13d75cc`; `git push origin HEAD:step-15-reads`, no force). If main moves (step 32's PR #41 or the flaky-test fix may merge), take `origin/main` in (merge, never rebase). If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Fix, each with tests on real Postgres 15 to 18 (and behind both PgBouncers where it matters) that fail on the old code:

- **S15-1:** `filter_cols` reads (`fetch`, `fetch_val` and the rest) follow the column's real type as `.filter()` does (R-1309), so an `integer` to `bigint` widening doesn't break them.
- **S15-2:** `count` and `exists` respect `.limit(n)` (including 0); `fetch_one` and `fetch_opt` send `LIMIT 1`.
- **S15-3 (owner: refuse):** a `None` key value given to `.by`, `get_by` or `get_all_by` returns an error naming the column before anything is sent; the README says to use `.q("col IS NULL", &[])` for NULLs.
- **S15-4:** the text map keeps the most recently used shapes (LRU or equivalent) instead of clearing at 1024, and keeps long keys; a test with more shapes than the cap shows repeats of the hot set don't rebuild.
- **S15-5:** `contracts.md` says `ModelRead<M>` and `__decoders` serve SELECT-order reads only, and gives step 16's `raw::<M>` (`SELECT *`, by name) a by-name decoder choice it can rely on: build it here if it's small, otherwise say exactly what step 16 must build; keep `budget.py` passing (step 41 at about 174,600).
- **S15-6 (owner: tuple, field names):** reword R-0392 to the tuple form `order_by_allowed((F.name, F.age))`, and say a request names the Rust field names, mapped to columns; build and test that.
- **S15-7:** T-0304's test asserts it checked `pg_prepared_statements` on all three server sessions.
- **R-1232 (step 45):** reword to Q2's form, `.q("email = $1", &[&email])`.
- **Nits:** S15-9 (a negative limit is refused before sending), S15-10 (the PR body), S15-11 and S15-12 if cheap. S15-8 (JSON endpoints include secret columns) is step 26's R-0259 and T-0067; leave it.

New IDs, if any, start at R-1316 and T-0349. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 18. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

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
