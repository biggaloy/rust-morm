# Brief: step 09, focused fix 4 (check 4, the owner's answers)

Done: S9-15 and S9-16 fixed, head `f243637`, CI green, no ID changes, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 4 of PR #16 (`plans/reviews/step-09-check-4.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 09's focused check 4" and "Step 09's check 4 choices" (2026-12-23). Work on `step-09-validation` (`git checkout -B fix origin/step-09-validation`, `git push origin HEAD:step-09-validation`, no force; head now `1874312`). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a focused fix.

- **S9-15:** a default counts as a cast only when the cast is the whole expression; a default that merely contains a cast (`nextval('seq'::regclass)`, `'a'::text || 'b'`) is left unchecked beside a rule, as before fix 3, and the README line says so. Chains and a top-level cast of a non-literal stay refused. trybuild pass cases.
- **S9-16:** `_<builtin>` (`_text`, `_int4`, …) is read as a list of that built-in type when matching a cast to the column's type. trybuild pass case for `'{}'::_text` on a `Vec<String>`.
- No plan text change expected; no new IDs; `contracts.md` unchanged.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (step 41 is at about 99%: keep `contracts.md` additions to the fewest words; if a step would go over, stop at a clean commit and report), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes.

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
