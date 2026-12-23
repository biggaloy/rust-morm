# Brief: step 12, focused fix 3 (review 3, the owner's answer)

Done: S12-14 (a) built, head `41b2551`, CI green, R-1303 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-12-hold-pooler` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #23 (`plans/reviews/step-12-review-3.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 12's review 3" and "Step 12's review 3 choice" (2026-12-23). Work on `step-12-hold-pooler` (head now `2e69808`; `git push origin HEAD:step-12-hold-pooler`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S12-14 (a):** the listener and the hold's other uses are each told of a loss once. `notification()` returning `ConnectionLost` clears only the listener's mark; the next other use still returns `ConnectionLost`; a listener reporting an older loss never clears the mark of a newer one. The README says a hold used only to listen gets one extra `ConnectionLost` from the `listen()` call that reconnects it. Real-server tests for the review's probes H and I (an advisory lock held by a worker task while the listener hears first; the worker's next use returns `ConnectionLost`, never runs silently on a new backend), on 18.6 and 17.11.
- **S12-15** is queued; fix the README's log-target line only if you touch it.
- **Plan text:** R-1303 and R-0697 wording only as far as this requires; no new IDs.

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
