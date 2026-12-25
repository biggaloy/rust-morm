# Brief: step 14, fix round 2b (CI failures on 63f320b)

Done: head `c96e170`, CI green, a step 29 scratch-drop bug fixed, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Fix round 2 of step 14's PR #35 (INDEX Decisions "Step 14's fix round 2", `plans/briefs/step-14-fix-2.md`) left head `63f320b` with CI failing in `integration (pg 15, tcp)`, `integration (pg 15, unix)` and `integration (pg 17, unix)`. Work on `step-14-statements` (`git push origin HEAD:step-14-statements`, no force). If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Read each failing job's log (`gh run view <run> --log-failed`). For each failure, find the cause and fix it so the test proves what its requirement asks, deterministically: no wider timeouts or retries that hide a real race in the library, and no weakening of what a test proves. If a failure is in another step's test (round 2 reported step 30's `a_run_that_awaits_finish_leaves_nothing_when_its_runtime_ends_right_after` failing once with `must be a member of the role whose process is being terminated`), find out whether step 14's changes cause it; if not, fix the test's race on this branch if it's a clear test-only fix, else report it with options. If a failure shows a real library bug, fix it with a test. Then push, wait for CI on both runs to be green, update the PR body's CI line (and record the role-limit test's change in round 2's section), and rerun the four checkers.

No new IDs. Keep `budget.py` passing.

Report: head, CI, check results, each failure's cause and fix, changed IDs, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (fix round 2 and 2b; the last review); then the coordinator merges.
