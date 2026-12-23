# Brief: step 12, focused fix 2 (review 2, the owner's answers)

Done: S12-9 to S12-13 and the queue answer fixed, head `2e69808`, CI green, R-1303 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-12-hold-pooler` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #23 (`plans/reviews/step-12-review-2.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 12's review 2" and "Step 12's review 2 choices" (2026-12-23). Work on `step-12-hold-pooler` (`git checkout -B fix origin/step-12-hold-pooler`, `git push origin HEAD:step-12-hold-pooler`, no force; head now `255fe02`). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a focused fix.

- **S12-9:** an unreported loss is recorded under the hold's lock before any await, and cleared only when `ConnectionLost` has been returned to the caller; the same for `ready()`, so an ordinary query cut off there never reconnects silently (a held advisory lock is never lost without an error). Real-server tests for a cut-off `notification()` and a cut-off query.
- **S12-10:** the README's recovery steps say: reconnect first with any use of the hold, then reload, then read. A test that no notification sent after the reconnect is missed.
- **S12-11 (a):** server notices go to `log` at `info`, as step 11's connections did (no new crate: `log` is already in the build).
- **S12-12:** `Held::open` copies `taken.in_flight`; a real-server test that a hold whose `on_connect` abandons a statement never puts the pool over `max`.
- **The queue question (a):** the notification queue stays unbounded; the README says a hold that listens but never reads keeps every notification until it reads or is released.
- **S12-13:** step 11's flaky test polls the backend count until it reaches 2, with a deadline.
- **Plan text:** wording only as far as these require; changed IDs listed; no new IDs beyond R-1303 and R-1304.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (step 41 is at about 99%: keep `contracts.md` additions to the fewest words; if a step would go over, stop at a clean commit and report), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes.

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
2. Review 3 (a check, scope `255fe02`..head); after that, focused checks only. Then the coordinator merges PR #23, marks step 12 done and deletes the branch.
