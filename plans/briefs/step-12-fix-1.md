# Brief: step 12, fix round 1 (review 1, the owner's answers)

Done: S12-1 to S12-6 and both questions fixed, head `255fe02`, CI green, R-1303 and R-1304 added, one open question, 2026-12-18. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-12-hold-pooler` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #23 (step 12, `db.hold()`, jobs and PgBouncer, branch `step-12-hold-pooler`, head `52c0827`) is in: `plans/reviews/step-12-review-1.md` on origin/main. The owner answered the PR's two questions and the review's four choices: read INDEX Decisions "Step 12 built", "Step 12's review 1" and "Step 12's review 1 choices" (2026-12-18) on origin/main, and PR #23's body. Work on `step-12-hold-pooler` (`git checkout -B s12-fix1 origin/step-12-hold-pooler`, `git push origin HEAD:step-12-hold-pooler`, no force). Read what step 12 reads, plus the parts of other steps and `contracts.md` the fix touches.

- **Merge main in first** if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script).
- **S12-1:** reconnecting a lost hold either completes fully (`on_connect` run, every channel's `LISTEN` done) or fails with an error and leaves the hold marked lost, so the next use tries again; a cancelled reconnect or a failed `LISTEN` never leaves a half-set-up session in use, and the connection `on_connect` runs on never reconnects without it. A real-server test for the cancel case (the review's 20-channel probe) and a failed `LISTEN`.
- **S12-2:** a connection taken for a hold never goes back to the pool once hold setup has touched its session: if the hold's future is dropped before the hold is stored, the connection is closed. A real-server test.
- **S12-3:** set `tcp_user_timeout` on the server side for held sessions and on the driver for every TCP connection, so a dead client's session is cleared in about a minute even with a notification waiting. A test where the platform allows; otherwise say how it was checked.
- **S12-4:** the plan's 1.20.1 `RECONNECT` paragraph says the key is left out, as every 1.20.1 config does (the review has the wording); `coverage.md` and `manifest.json` in step. No code change.
- **S12-5:** `contracts.md` gains `Db::release`, the boxed `on_connect`, `Held::listen`, `Held::release` and the new calls below, in the fewest words.
- **S12-6:** a hold refused for being past `max_holds` says so, not that no connection became free.
- **Question 1 (a):** forward notifications from the connection (`poll_message`) into a channel the hold owns, and add `held.notification().await`; build R-0688's shared listener if it now can. Tests on a real server, including after a reconnect.
- **Question 2 (a):** after `db.close()`, a checkout or hold returns a new error variant meaning the pool is closed (not `PoolBusy`), recorded in `contracts.md`'s error list; a README line.
- **S12-7 and S12-8** are queued; don't fix them, apart from keeping the PR body true.
- **Plan text:** change wording only as far as these require; changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs, if any, from R-1303 and T-0339 (steps 06 and 09 are being fixed beside you and add none).
- Budget: `contracts.md` is read by every step and step 41 is at about 98% of its cap. Steps 06, 09 and 12 are being fixed side by side and two of them change `contracts.md`: keep additions to the fewest words, run `budget.py` after taking main in, and if a step would go over the cap, stop at a clean commit and report it; don't narrow any step's reads yourself.

Keep the PR body short: a section for this round, your own choices continuing from 15, open questions. Before reporting: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, `decisions_by_step.py` 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed and new IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 2 (a check under "Review cap", scope `52c0827`..head, leaving out what merges of main brought in); review 3 only if needed. Nits to `plans/backlog.md`. Then the coordinator merges, marks step 12 done and deletes the branch.
