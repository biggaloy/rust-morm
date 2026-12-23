# Brief: step 09, focused fix 5 (check 5, the owner's answers)

Done: S9-17 and S9-18 fixed, head `17d9c0a`, CI green, no ID changes, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 5 of PR #16 (`plans/reviews/step-09-check-5.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 09's focused check 5" and "Step 09's check 5 choices" (2026-12-23). Work on `step-09-validation` (head now `f243637`; `git push origin HEAD:step-09-validation`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S9-18 (a):** before reading a default as a literal or a cast, treat SQL comments (`--` to end of line, `/* */` nested as Postgres nests them) as space and peel off parentheses that enclose the whole default. So `('5'::integer)`, `(CAST('5' AS integer))`, `CAST(..) -- five`, `/* five */ CAST(..)` and `integer '5' -- five` are checked against the rules (and refused beside `min = 10`), as are `(5)` and `5 -- five` as plain literals. trybuild cases.
- **S9-17:** `OPERATOR(` counts as an operator, so `'1'::int4 OPERATOR(pg_catalog.+) 2` compiles unchecked beside a rule. trybuild pass case.
- **S9-19** is queued; correct choice 28's note in the PR body only if you touch it.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (keep `contracts.md` unchanged unless you must), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each item was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of this fix; nothing blocking: the coordinator merges PR #16, marks step 09 done, deletes the branch, then starts step 13.
