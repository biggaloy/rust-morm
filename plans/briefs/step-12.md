# Brief: step 12, `db.hold()`, jobs and PgBouncer

Done: PR #23, head `52c0827`, CI green, no new IDs, two open questions, 2026-12-18. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If its branch `step-12-hold-pooler` isn't on origin with an open PR after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are doing step 12 of the rust-morm build. Repo `biggaloy/rust-morm`. Read `plans/plan-approved/rules.md`, `contracts.md` (whole, unless the step's Reads list names `contracts.md` sections, then only those) and `steps/12-hold-pooler.md`, and what its "Reads" list names (sections of `proofs.md` and `INDEX.md`, and other step files, whole or by part), and nothing else (every other owner decision that binds the step is already in its text), then do the step. Branch from `origin/main` as `step-12-hold-pooler`, push it and open a PR to `main`. Don't edit INDEX or the frozen plan, except where a requirement of this step says to. If the step uses throwaway spikes, a final commit deletes them before merge and `proofs.md` names the last commit that has them. New IDs start at R-1303 and T-0339 (steps 06 and 09 are in review beside you and add none).

Steps 06 (PR #17) and 09 (PR #16) are in review beside this one; `contracts.md` covers what you share. If you need something shared that isn't in `contracts.md`, stop at a clean commit and report it as an open question; don't change the contract yourself.

Before reporting: the coverage checker (`check_coverage.py --step 12 --code crates tests benches fuzz .github`, and plain) at 0 problems, `decisions_by_step.py`, `check_step_refs.py` and `budget.py` passing, CI green on your final head (waited for), and a short PR body listing the requirements covered, the end-to-end result, owner decisions and your own choices (numbered). Anything needing a design choice the owner hasn't made goes in the PR body as an open question with options and a recommendation; don't decide it, and if it blocks the step, stop at a clean commit and report.

When pushing, never force; a power cut or usage limit may stop you at any moment, so push after each finished file, at least every 10 minutes, and before anything long (builds, test runs, waiting on CI). Finish everything before you report; if you must hand back early, say exactly what's left.

Report: PR number and head, CI, checker totals, what was built and tested, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), graded, under "Review cap"; nits to `plans/backlog.md`. Fix, review 2, review 3 only if needed.
3. Step 12 isn't one the owner approves: once the reviews leave nothing blocking and CI is green, the coordinator merges it (merge commit, full head SHA), marks it done and deletes the branch.
