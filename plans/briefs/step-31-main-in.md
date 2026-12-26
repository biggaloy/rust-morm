# Brief: step 31, main in and last nits

Done: head `26fcc9b`, CI fully green, mechanical merge; PR #39 merged as `2ddb2dc`, 2026-12-27. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-31-lint` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Step 14's PR #35 has merged into main (`af4a655`). Work on `step-31-lint` (PR #39, head `75e0755`; `git push origin HEAD:step-31-lint`, no force). Read `plans/reviews/step-31-check-3.md` and INDEX Decisions "Step 31's focused check 3" on origin/main. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

1. Take `origin/main` in (merge, never rebase): in `coverage.md` and `manifest.json` keep both sides; resolve any code conflicts with step 14's changes so both steps' requirements hold; regenerate `decisions_by_step.md`. That clears the coverage job's contiguity check.
2. Fix the three nits: S31-21 (correct `Sizes::read`'s rustdoc: narrow typmod columns make the estimate under-count, so it doesn't always err toward reporting; or count typmod widths as the planner does, your choice, said in the PR body), S31-22 (README and `contracts.md` say a relative `MORM_MIGRATIONS_DIR` resolves against the loaded file's folder too), S31-23 (the PR body's open questions: the member-folder one answered (a)).

No new IDs. Before reporting: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI fully green on your final head, both runs (waited for; cancel your own superseded runs), the PR body accurate. Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Report: head, CI, check results, the conflicts and how each was resolved, the nits, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. If the merge needed code changes beyond mechanical ones, a focused check of them; otherwise the coordinator merges PR #39 (merge commit, full head SHA), marks step 31 done, deletes the branch, and starts step 32.
