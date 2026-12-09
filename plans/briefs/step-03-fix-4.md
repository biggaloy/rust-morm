# Brief: step 03, fix round 4 (review 1's findings, question 13, S3-2)

Started 2026-12-09, done 2026-12-09 at `b040004` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #7 (branch `step-03-contracts-freeze`, head `6a2f400`) is in: `plans/reviews/step-03-review-1.md` on origin/main. The owner decided question 13 and S3-2: read INDEX Decisions "Step 03's question 13 (2026-12-09)", "Step 03's review 1 (2026-12-09)" and "Step 03's S3-2 (2026-12-09)" on origin/main, the earlier step 03 entries there, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix4 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads.

- **Findings S3-1 to S3-5:** fix each as the review recommends, S3-2 as the owner decided (option a). S3-6 is already cleared on main; S3-7 and S3-8 are queued in `plans/backlog.md`: don't fix them.
- **Question 13:** every place that binds one value checks the list marker first and returns a new `Error` variant naming the call before anything is sent; with S3-4's fix, a list wrapped in an option is caught too. Tests for each place, as far as this step can test them; where a step later fills the place, the stub or `contracts.md` says the check is part of what that step builds.
- **Plan text:** change step text only as far as these require; list every ID whose text changed, by step; keep `manifest.json` and `coverage.md` in step. New IDs, if any, from R-1296 and T-0330.
- **Checks against main's INDEX:** `decisions_by_step.py` must show 0 gaps both on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md` (main records question 13's spans `ListOutsideComp { call }` and `is_list()`, and S3-2's); fix by step text or `SPANS`, not by asking to reword INDEX.
- **Budget:** run `budget.py`; every step stays under the cap. If one can't, stop and report it as an open question.

Keep the PR body short: a section for this round, your own choices continuing from 51, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, `budget.py` passing, CI green on your final head (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed and new IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 2 (a check under "Review cap": each blocking finding fixed, anything blocking left); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then PR #7 to the owner. Never merge without the owner's approval.
