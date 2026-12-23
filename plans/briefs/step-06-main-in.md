# Brief: step 06, take main in after step 09's merge

Stopped: S6-15 clashes with S9-10's tests; merge at `wip/step-06-main-in` (`71a5bfb`), owner question, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are taking `origin/main` into step 06's PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `07cde0d`). Step 09's PR #16 has just merged into main (`5763f97`); both PRs add code side by side in `expand.rs`, both `lib.rs` files and `model_core.rs`, and maybe elsewhere. Check 6 found PR #17 ready.

Do this: merge `origin/main` into the branch (a merge commit, never a rebase or force-push). Resolve each conflict by keeping both sides' additions in full, with nothing of either dropped or changed in behaviour; where both add to the same list, match or registry, keep both entries in a sensible order. If a conflict can't be resolved by keeping both sides (the two change the same thing differently), stop at a clean state without pushing a broken merge and report exactly what clashes. Then build, run the whole test suite locally as CI does, push, and wait for CI on both runs.

Checks before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py` (commit what it regenerates); CI green on the new head (both runs); GitHub shows the PR clean against main. Add a short "Main taken in" section to the PR body naming the conflicts and how each was resolved, then read the body back.

Report: new head, CI, check results, each conflict and its resolution, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

The PR body ends with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of the merge commit only (each resolution keeps both sides), then the merge of PR #17: it changes `.github/workflows/ci.yml`, so it needs the owner to grant the token's `workflow` scope or to merge it.
