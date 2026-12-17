# Brief: step 11, fix round 1 (review 1, the owner's answers)

Done: S11-1 to S11-5 and both questions fixed as decided, head `7308fb4`, CI green, no new IDs, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-11-pool` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #15 (step 11, `morm::Pool`, branch `step-11-pool`, head `e4933fa`) is in: `plans/reviews/step-11-review-1.md` on origin/main. The owner answered the PR's two questions and the review's two choices: read INDEX Decisions "Step 11 built", "Step 11's review 1" and "Step 11's review 1 choices" (2026-12-17) on origin/main, and PR #15's body. Work on `step-11-pool` (`git checkout -B s11-fix1 origin/step-11-pool`, `git push origin HEAD:step-11-pool`, no force). Read what step 11 reads, plus the parts of other steps and `contracts.md` the fix touches.

- **Merge main in first:** take `origin/main` in, keeping both sides (regenerate `decisions_by_step.md` with its script). Step 05's PR #14 is in its last fix beside you; if it merges before you finish, take main in again before reporting.
- **S11-1 (a):** a request dropped mid-statement sends a cancel request for its statement, and its connection keeps counting against the pool's `max` and the connection budget until its connection task has ended. A real-server test: a pool with a small `max` and requests timed out inside `pg_sleep` never has more server connections than `max` (count them in `pg_stat_activity`), and the cancelled statements end.
- **S11-2 (a):** the connection budget is keyed by the server's `pg_control_system().system_identifier` plus `pg_is_in_recovery()`, read at login, not by the configured host list; one server reached two ways (socket and TCP) shares one budget. Check a plain login role can read it on 15 and 16 as well as 17 and 18; if one can't, say so as an open question rather than choosing a fallback. A real-server test for the socket-and-TCP case.
- **Question 1 (a, with a cap):** a pool opened when this process's other pools on that server have used the whole budget keeps 1 connection over it with a loud warning; at most one pool per server may go over, and any further one is refused with `Error::Config` saying why. Tests for both.
- **Question 2 (a):** the safety margin stays a fixed 5.
- **S11-3:** bring `contracts.md` up to date: the async pooled `__client()`, `ConnInfo`, `recycle_when`'s signature, the hidden `__limits` and `__raise_generation`, and `__private::Pooled` with `start` and `finished`. `contracts.md` is read by every step and step 41 is at 98% of the cap: keep the additions short, and run `budget.py`.
- **S11-4:** a `postgres:14` CI service with a test that `Db::connect` returns `ServerTooOld`.
- **S11-5:** `Db::options().min(0)` and `.max(0)` are refused with `Error::Config`, as `morm.toml` and the environment refuse them.
- **S11-6 and S11-7** are queued; don't fix them, apart from keeping the PR body true.
- **Plan text:** change wording only as far as these require (the README's notices and "use this when" lines included); list changed IDs by step; `manifest.json` and `coverage.md` in step. **Add no new IDs** (step 05 holds the next ones): fit new tests under step 11's existing test obligations, and if a new ID is truly needed, say so as an open question.
- **Checks:** `decisions_by_step.py` 0 gaps; `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 18, open questions. Before reporting: `check_coverage.py --step 11 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed IDs).
2. Review 2 (a check under "Review cap", scope `e4933fa`..head, leaving out what merges of main brought in); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then the coordinator merges (taking main in after step 05 if needed), marks step 11 done and deletes the branch.
