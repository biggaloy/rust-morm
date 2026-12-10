# Brief: step 10, fix round 1 (review 1, the owner's answers)

Started 2026-12-10, done 2026-12-10 at `89443c0` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-10-config` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #9 (step 10, branch `step-10-config`, head `ba6329b`) is in: `plans/reviews/step-10-review-1.md` on origin/main. The owner answered the PR's `search_path` question and the review's S10-4 and S10-12: read INDEX Decisions "Step 10 built", "Step 10's review 1" and "Steps 04 and 10, the owner's answers" (all 2026-12-10) on origin/main, and PR #9's body. Work on `step-10-config` (`git checkout -B s10-fix1 origin/step-10-config`, `git push origin HEAD:step-10-config`, no force). Read what step 10 reads, plus step 11's, 12's (R-0670), 14's and 41's parts the decisions touch, and R-1272.

- **Findings S10-1 to S10-12:** fix each as the review recommends, S10-4 and S10-12 as the owner decided. S10-1 first: refuse control characters in `search_path` at load (file and variable), with tests on a real server showing the injection no longer works. S10-13 and S10-14 are queued; don't fix them.
- **`search_path` behind PgBouncer (a):** nothing sent in transaction mode (as now); step 41's text gains the startup check refusing a session whose `search_path` differs, as it does for `TimeZone`, with a test obligation; R-1272's advice says each pool behind PgBouncer needs its own login role.
- **S10-4 (a):** the interim `Db` and its hidden accessors recorded in `contracts.md` and in steps 11 and 14's text, which replace them.
- **S10-12 (b):** the shipped `morm.toml`'s header and the error message say a value can't hold a literal `${`.
- **Plan text:** change wording only as far as these require; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1350 and T-0370 (step 04 uses R-1300 and T-0337 on).
- **Checks:** `decisions_by_step.py` 0 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

PR #8 (step 04) conflicts with this branch in `Cargo.lock`, two `Cargo.toml` files and `tests/tests/workspace.rs`; don't merge it in. Merge main into the branch only if GitHub reports a conflict with main, and say so. Keep the PR body short: a section for this round, your own choices continuing from 17, open questions. Before reporting: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed and new IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 2 (a check under "Review cap", scope `ba6329b`..head); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then the coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 to merge takes main in first), marks step 10 done and deletes the branch.
