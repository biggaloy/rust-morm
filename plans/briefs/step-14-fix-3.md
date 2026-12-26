# Brief: step 14, focused fix 3 (review 3's S14-22 to S14-24)

Done: head `c9da537`, CI green, R-0981, R-1270, T-0311 changed, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-14-review-3.md` and INDEX Decisions "Step 14's review 3" and "Step 14's review 3 choices" (2026-12-26) on origin/main. Work on `step-14-statements` (PR #35, head now `c96e170`; `git push origin HEAD:step-14-statements`, no force). If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. This is a focused fix.

- **S14-22:** when a replacement can't use the extra connection, it drops the old connection, waits for the server to close the old socket (bounded by `wait_timeout`), then opens the new one, so the process never holds a connection over its budget and a connection limit never refuses the open; R-0981's wording changes to say so; tests like review 3's two probes (old server processes slow to exit) on Postgres 15 to 18, and T-0311's five-attempts and budget-full order tests made independent of the race.
- **S14-23 (b):** a pool started while another pool's extra is open, with no other room in the budget, waits for the open extras to be given back (at most one connection-open), then is sized as normal, so no pool is marked over budget for life and no later pool is refused wrongly; a unit test and an integration test.
- **S14-24:** correct the comment on `drop_database` and the PR body: Postgres's `55006` gives only a count of remaining sessions, and the drop ends the sessions of any non-superuser role whose privileges the scratch role has.

No new IDs. Step text changes in the step file and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 33. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 3; nothing blocking: the coordinator merges PR #35 (merge commit, full head SHA), marks step 14 done and starts step 15.
