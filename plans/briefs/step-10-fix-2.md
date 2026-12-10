# Brief: step 10, fix round 2 (review 2)

Started 2026-12-10, done 2026-12-10 at `208853e` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-10-config` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #9 (step 10, branch `step-10-config`, head `89443c0`) is in: `plans/reviews/step-10-review-2.md` on origin/main. The owner chose S10-15 (b): read INDEX Decisions "Step 10's review 2" and "Steps 04 and 10, review 2 choices" (2026-12-10) and the earlier step 10 entries on origin/main, and PR #9's body. Work on `step-10-config` (`git checkout -B s10-fix2 origin/step-10-config`, `git push origin HEAD:step-10-config`, no force). Read what step 10 reads, plus step 41's R-1234 and the parts of steps 11 and 12 the fix touches.

- **S10-15 (b):** an ASCII `search_path` is sent at login as now; a non-ASCII one is never put in the startup packet: on a direct connection it is sent with `SET` after login (quoted so it can't inject anything), before any other statement; behind PgBouncer nothing changes. Tests on a real server, including the review's crafted-locale case if you can build it, showing no setting can be injected and a non-ASCII path takes effect whole. Plan text (R-0109, R-1205, R-1206 or whichever say how `search_path` is sent) to match.
- **S10-16:** check `search_path`'s list syntax at load, with the parser R-1234's comparison will use (shared, so step 41 reuses it); an invalid list is `Error::Config` naming the setting and its source; tests.
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. Add no new IDs this round (step 04 is adding IDs in parallel, and `check_coverage.py` needs them contiguous); if one is truly needed, stop and report it.
- **Checks:** `decisions_by_step.py` with no step 10 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Don't merge PR #8 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. Keep the PR body short: a section for this round, your own choices continuing from 25, open questions. S10-17 is queued; don't fix it. Before reporting: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed IDs).
2. Review 3, the last full review under "Review cap" (scope `89443c0`..head, plus anything blocking left). Nits and anything left to `plans/backlog.md`, except what would make the library behave wrongly, lose data or mislead a user, which goes to the owner. Then the coordinator merges (the second of PRs #8 and #9 takes main in first).
