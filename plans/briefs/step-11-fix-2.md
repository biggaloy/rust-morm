# Brief: step 11, focused fix 2 (review 2, the owner's answers)

Done: S11-8 and S11-9 fixed as decided, head `180b4d8`, CI green, no new IDs; one open question, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-11-pool` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #15 (step 11, `morm::Pool`, branch `step-11-pool`, head `7308fb4`) is in: `plans/reviews/step-11-review-2.md` on origin/main. The owner took both recommendations: read INDEX Decisions "Step 11's review 2" and "Step 11's review 2 choices" (2026-12-17). Work on `step-11-pool` (`git checkout -B s11-fix2 origin/step-11-pool`, `git push origin HEAD:step-11-pool`, no force). This is a focused fix.

- **S11-8 (fix now):** a closing pool keeps its budget share until its last closing connection has ended (hold the `Share` in an `Arc` each cancel task also holds, as the review recommends), and its idle connections close at once (`deadpool.close()` in `Pool`'s `Drop`). A real-server test: a pool closed while a dropped statement's backend is held (SIGSTOP or a held lock, as the review did) doesn't free its share, a pool opened next gets the warning or refusal the cap decides, and the app never holds more than the budget.
- **S11-9 (a):** when the server-identity function can't be run, opening refuses with `Error::Config` naming `pg_control_system()` and the `GRANT EXECUTE` that fixes it (keep the server's own message as the cause); a loud README notice with a "use this when" line for the grant. A real-server test with the function revoked.
- **S11-10** is queued; don't fix it, apart from keeping the PR body true.
- **Plan text:** change R-0629/R-0650 wording only as far as these require; changed IDs listed; `manifest.json` and `coverage.md` in step; **no new IDs** (step 05 still holds them). Don't take main in unless the PR stops merging cleanly; step 05 lands first and the coordinator takes main in before merging.

Keep the PR body short: a section for this round, own choices continuing from 25. Before reporting: `check_coverage.py --step 11 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (a check, scope `7308fb4`..head); after that, focused checks only. Then, once step 05 has merged, the coordinator takes main in, merges PR #15, marks step 11 done and deletes the branch.
