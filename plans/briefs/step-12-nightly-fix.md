# Brief: step 12, the nightly property-test failure

Done: PR #27, head `72c92d5`, CI green, workflows only, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on a PR after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The nightly workflow's `property` job failed on 2026-12-23 (run 51303888171) in step 12's test `hold::a_lost_held_connection_returns_connection_lost_and_frees_its_slot`. Step 12 merged as PR #23; read INDEX Decisions from "Step 12 built" to "Step 12's focused check 5 and merge", step 12's file (`steps/12-hold-pooler.md`) and the requirement the test proves, and the run's log (`gh run view 51303888171 --log-failed`). Also list the nightly runs since 2026-12-07 (`gh run list --workflow` for the nightly file) and say which of their failures are this test.

Find the cause: reproduce it (loop the test, under load if needed, on Postgres 18.6 and 17.11 in your scratch). Say whether it is a bug in the library (a lost held connection not returning `ConnectionLost`, or not freeing its slot, would make the library behave wrongly) or a race in the test only.

- **A library bug:** fix it on a branch `fix-12-lost-hold` from a fresh `origin/main`, with a test that fails before the fix and passes after, looped enough to show it's stable. If the fix needs a design choice the owner hasn't made, stop and report options with a recommendation.
- **A test race:** fix the test so it proves the same requirement without the race, same branch name.

Open a PR "Step 12: fix <short cause>" to `main`; CI green on both runs (waited for); `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py` passing. No plan text changes unless the requirement text was wrong, then say so.

Report: the cause, evidence (how often it failed before and after), PR number, head, CI, check results, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43


The PR body ends with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of the fix; nothing blocking: the coordinator merges it (merge commit, full head SHA).
