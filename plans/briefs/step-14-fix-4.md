# Brief: step 14, focused fix 4 (check 4's S14-25 to S14-28)

Done: head `af9b155`, CI green, no IDs changed, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-14-check-4.md` and INDEX Decisions "Step 14's focused check 4" (2026-12-26) on origin/main. Work on `step-14-statements` (PR #35, head now `c9da537`; `git push origin HEAD:step-14-statements`, no force). If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. This is a focused fix.

- **S14-25 (owner: per address, as before):** for a host name with several addresses, run the socket open, the login and the `target_session_attrs` check per address, moving to the next address on any of those failing, as the driver's connect did before fix 3; the error after the last address says what each failed with, as the driver's did. Test with local listeners on `[::1]` and `127.0.0.1` (a read-only or rejecting server on one): it fails on `c9da537` and passes after; skip cleanly only where the runner has no IPv6 loopback, and say so in the test.
- **Nits, cheap, in the same round:** S14-26 (the close wait follows `wait_timeout` instead of a 60 s cap, or say why not), S14-27 (cancel sockets use the connection's keepalives), S14-28 (a `target_session_attrs` refusal reads as it did before fix 3).

No new IDs. If R-1277's text changes, change it in the step file and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 37. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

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
2. A focused check of fix 4 (connect path only); nothing blocking: the coordinator merges PR #35 and starts step 15.
