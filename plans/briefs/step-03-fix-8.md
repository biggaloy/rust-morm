# Brief: step 03, fix round 8 (S3-10, S3-11)

Started 2026-12-09, done 2026-12-09 at `7658c40` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #7 (branch `step-03-contracts-freeze`, head `96518c4`) is in: `plans/reviews/step-03-review-3.md` on origin/main. The owner chose to fix S3-10 now: read INDEX Decisions "Step 03's review 3 (2026-12-09)" and "Step 03's S3-10 (2026-12-09)" on origin/main, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix8 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads, as far as this fix needs.

- **S3-10:** `morm::field_value!`'s generic form also takes const parameters and an optional trailing `where` clause, so a generic type with a bound on its declaration (`struct W<T: Clone>(T)`) or a const parameter (`A<const N: usize>`) registers; a doc example and a compile-pass test for each form (the review's two failing cases included); the forms named in `contracts.md`. R-1296's wording stays.
- **S3-11:** the PR body's "Open questions for the owner" section says no question is open (question 16 answered with (a) and built in round 7).
- Change nothing else.

Keep the PR body short: a section for this round, your own choices continuing from 71. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` and `decisions_by_step.py` (on the branch and with origin/main's `INDEX.md`) at 0 gaps, `budget.py` passing, CI green on your final head, both the push and pull-request runs (waited for). If GitHub reports the PR conflicting with main, say so; don't merge main in. Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, what changed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check ("Focused check" brief in `coordinator-briefs.md`) of `96518c4`..head against S3-10 and S3-11; output `plans/reviews/step-03-check-1.md`. Anything it finds that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. PR #7 to the owner for approval. Never merge without the owner's approval.
