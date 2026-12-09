# Brief: step 03, fix round 6 (S3-9, question 15)

Started 2026-12-09, done 2026-12-09 at `96ba57b` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #7 (branch `step-03-contracts-freeze`, head `f5cf794`) is in: `plans/reviews/step-03-review-2.md` on origin/main. The owner decided question 15: read INDEX Decisions "Step 03's review 2 (2026-12-09)" and "Step 03's question 15 (2026-12-09)" on origin/main, the earlier step 03 entries there, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix6 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads.

- **S3-9:** as review 2 recommends: one new test obligation in each of steps 15, 16, 18 and 22, naming that step's calls, requiring that a `List` and `Some(List(..))` return `ListOutsideComp` naming the call before anything is sent; the `contracts.md` comment says each check has a test in its step. New T IDs from T-0330 (check none is used yet); `manifest.json` and `coverage.md` in step. Correct choice 57's record in place in the PR body.
- **Question 15 (a):** writes by key and `.set` also accept a reference to a value they accept, without boxing or allocation for plain keys; tests (and a compile-pass or no-allocation case where it fits); `contracts.md` to match.
- **Checks:** `decisions_by_step.py` 0 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 61, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both the push and pull-request runs (waited for). If GitHub reports the PR conflicting with main, say so; don't merge main in. Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what changed, new and changed IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (new and changed IDs; next free T ID).
2. Review 3, the last full review under "Review cap" (scope `f5cf794`..head, plus anything blocking left). Nits and anything left to `plans/backlog.md`, except what would make the library behave wrongly, lose data or mislead a user, which goes to the owner. Then PR #7 to the owner. Never merge without the owner's approval.
