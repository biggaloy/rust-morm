# Brief: step 09, focused fix 6 (check 6, the owner's answers)

Done: S9-20 and S9-21 built, head `81104d3`, push CI green (PR run queued at hand-back), R-0545 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 6 of PR #16 (`plans/reviews/step-09-check-6.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 09's focused check 6" and "Step 09's check 6 choices" (2026-12-23). Work on `step-09-validation` (head now `17d9c0a`; `git push origin HEAD:step-09-validation`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S9-20:** in `mask`, a `--` comment ends at `\n` or `\r`, as Postgres ends it. Unit and trybuild cases for the review's two defaults.
- **S9-21 (a), plan text for step 29:** R-0545 (step 29) says that each model's `default` text is written into the scratch build's DDL as `DEFAULT (` + the text + a newline + `)`, and that `makemigrations` refuses, naming the model and field, any default whose parentheses don't balance outside strings, quoted names and comments, or that leaves a string, quoted name or `/* */` comment open; with a test obligation under step 29's existing IDs if one fits (if a new ID is truly needed, stop and report). `manifest.json` and `coverage.md` in step. Check `budget.py` for step 29.
- **S9-22** is queued; don't fix it.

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
