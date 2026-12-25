# Brief: step 30, focused fix 4 (the identity sequence's grants)

Done: head `562ae49`, CI green, R-1132 and T-0274 changed, one question (answered (b), the same agent finishing it), 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-30-schema-diff` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 30's focused fix 3" and "Step 30's fix 3 question" (2026-12-25) on origin/main. Work on `step-30-schema-diff` (PR #34, head now `2fbd0e0`; `git push origin HEAD:step-30-schema-diff`, no force). If step 14's PR #35 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. This is a small, focused fix.

- **Q4 (a):** `drop_identity` carries the identity sequence's privileges (`relacl`) and comment through the same transaction-local setting as its next value, as R-1199's op does, and the inverse restores them; a test on Postgres 15 to 18 where a role holds `SELECT` and `UPDATE` on the sequence, the identity is dropped and the down runs, and the role still holds both (and the comment is back). R-1132 and T-0274 say so.

No new IDs. Step text changes in the step file and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at 179,517 of 180,000: add nothing step 41 reads unless you must).

Keep the PR body short: a section for this round, your own choices continuing from 31, and mark the question answered. Before reporting: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of fix rounds 1 to 4), review 3 only if needed; then the coordinator merges.
