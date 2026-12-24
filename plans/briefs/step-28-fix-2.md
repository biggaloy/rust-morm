# Brief: step 28, focused fix 2 (queries in binary crates)

Done: head `16529c4`, CI green, R-0046 and R-0431 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 28's fix round 1" and "Step 28's fix 1 questions" (2026-12-24) on origin/main. Work on `step-28-manifest` (PR #29, head now `efc1df3`; `git push origin HEAD:step-28-manifest`, no force). If the other PR beside you (#29 or #30) has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides, and keep `budget.py` passing: step 41 is within 49 tokens of its cap. This is a small, focused fix.

- **Queries in binary crates (a):** an `sql!` query in a binary crate is a compile error under `cfg(morm_mgr)` with a message to move it into a library, as for models (choice 15's `CARGO_BIN_NAME` check). `sql!` itself is step 45's, so write this into step 45's text (the requirement on `sql!` registration) with a test obligation there, and into R-0046 if it names what registers; if step 28's own registration macro is where the check lives, build it now with a test using a hand-written `QueryMeta` as the fixture does.

Add no new IDs (step 07 holds the next free range); if one is unavoidable, stop at a clean commit and report it. Step text changes in the step files and `manifest.json` (`text` and `block`), and `coverage.md` if needed.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed and new IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of fix rounds 1 and 2), review 3 only if needed; then the coordinator merges.
