# Brief: step 06, focused fix 4 (check 4, the owner's answer)

Done: S6-17 built and S6-18 fixed, head `c172982`, CI green, R-0367 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 4 of PR #17 (`plans/reviews/step-06-check-4.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 06's focused check 4" and "Step 06's check 4 choice" (2026-12-23). Work on `step-06-bases-indexes` (head now `95cd43f`; `git push origin HEAD:step-06-bases-indexes`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S6-17 (a):** an integer default written in hex, octal or binary (`0x`, `0o`, `0b`, any case) or with `_` separators is refused at compile time on every field, with a message saying to write it in decimal (Postgres 15, which morm supports, doesn't read these). trybuild cases for `0x186A0` on `Option<i16>`, `100_000`, `0o17` and `0b101`, on an `Option` field and a plain one.
- R-0367's "any form Postgres reads as an integer" is narrowed to say what the code does. **S6-18** (the "which rounds it" wording) may be fixed in the same sentence if you touch it; otherwise leave it queued.
- Step 09 (PR #16) may merge first; take main in if it does, keeping both sides.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (keep `contracts.md` unchanged unless you must), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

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
2. A focused check of this fix; nothing blocking: the coordinator merges PR #17, marks step 06 done and deletes the branch.
