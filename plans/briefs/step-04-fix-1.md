# Brief: step 04, fix round 1 (review 1, the owner's answers)

Started 2026-12-10, done 2026-12-10 at `9576213` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #8 (step 04, branch `step-04-model-core`, head `d398a2b`) is in: `plans/reviews/step-04-review-1.md` on origin/main. The owner answered the PR's two questions and the review's three choices: read INDEX Decisions "Step 04 built", "Step 04's questions", "Step 04's review 1" and "Step 04's review 1 choices" (all 2026-12-10) on origin/main, and PR #8's body. Work on `step-04-model-core` (`git checkout -B s04-fix1 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force). Read what step 04 reads, plus step 05, step 06's naming parts (R-0141, R-0144, R-0326 to R-0328) and step 13's `SqlType` parts as far as the fix needs.

- **Findings S4-1 to S4-9:** fix each as the review recommends, S4-4, S4-5 and S4-9 as the owner decided (option a each). S4-10 is queued; don't fix it.
- **`flatten` (R-0169), question 1 (a):** `#[morm::columns]` on the nested struct; columns `<field>_<column>`, reached as `F.shipping.city`; each prefixed name through the 63-byte, lowercase and S4-3 uniqueness checks; a compile-pass case where two embeddings of one struct don't collide; tests as R-0169 asks.
- **`check`, question 2 (a) with S4-9:** `check` and R-0127's test move to step 06, named R-0326's way through `object_name` with a new `NameKind::Check` in `contracts.md`; step 04 keeps no half-built `check`.
- **Plan text:** write the decisions into steps 04, 05, 06 and 13 and `contracts.md`, changing wording only as far as they require; INDEX's decision spans (`#[morm::columns]`, `NameKind::Check`, and others) must be read by the steps they bind, so `decisions_by_step.py` shows 0 gaps on a copy of the branch's `plans/` with origin/main's `INDEX.md`. List every ID whose text changed or moved, by step; `manifest.json` and `coverage.md` in step. New IDs, if any, from R-1297 and T-0336 (step 10 uses R-1350 and T-0370 on).
- **Budget:** `budget.py` passes; if a step can't stay under the cap, stop and report it as an open question.

Merge main into the branch only if GitHub reports a conflict, and then only by regenerating `decisions_by_step.md`; say so. Keep the PR body short: a section for this round, your own choices continuing from 14, open questions. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both the push and pull-request runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed, moved and new IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (changed, moved and new IDs).
2. Review 2 (a check under "Review cap"); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then the coordinator merges (merge commit, full head SHA), marks step 04 done and deletes the branch.
