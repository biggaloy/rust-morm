# Brief: step 12, focused fix 4 (check 4, the owner's answer)

Done: S12-16 (a) built, head `cac4497`, CI green, R-1303 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-12-hold-pooler` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 4 of PR #23 (`plans/reviews/step-12-check-4.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 12's focused check 4" and "Step 12's check 4 choice" (2026-12-23). Work on `step-12-hold-pooler` (head now `41b2551`; `git push origin HEAD:step-12-hold-pooler`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S12-16 (a):** `listen()` never reports or clears the other uses' loss mark: it reconnects (re-subscribing every channel) without returning `ConnectionLost`, so a listener following the README's order never takes a worker's report. The extra `ConnectionLost` a listen-only hold got from `listen()` goes away; the README and doc comments say so. A real-server test for the check's probe J (a worker holding an advisory lock, the listener hears first and reconnects with `listen()`; the worker's next use returns `ConnectionLost`), on 18.6 and 17.11. Update the tests that expected the extra `ConnectionLost`.
- **S12-15 and S12-17** are queued; fix the PR body's choice 22 record if you touch it.
- **Plan text:** R-1303 wording only as far as this requires; no new IDs.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (keep `contracts.md` unchanged unless you must), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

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
2. A focused check of this fix; nothing blocking: the coordinator merges PR #23, marks step 12 done and deletes the branch.
