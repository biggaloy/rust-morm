# Brief: step 05, fix round 1 (review 1, the owner's answers)

Done: fixed S5-1 to S5-9 and wrote in the four answers, head `1bb0201`, CI green, R-1302 and T-0338 added, 2026-12-17. Started 2026-12-16 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-05-model-types` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #14 (step 05, branch `step-05-model-types`, head `598753a`) is in: `plans/reviews/step-05-review-1.md` on origin/main. The owner answered the PR's four questions and the review's four choices: read INDEX Decisions "Step 05 built", "Step 05's questions", "Step 05's review 1" and "Step 05's review 1 choices" (all 2026-12-16) on origin/main, and PR #14's body. Work on `step-05-model-types` (`git checkout -B s05-fix1 origin/step-05-model-types`, `git push origin HEAD:step-05-model-types`, no force). Read what step 05 reads, plus the parts of steps 06, 13 and 48 and `contracts.md`'s expansion layout that the fix touches.

- **Merge main in first (S5-9):** steps 10 and the Dependabot updates have merged. Merge `origin/main` into the branch keeping both sides (regenerate `decisions_by_step.md` with its script); CI must pass on the merge.
- **Findings S5-1 to S5-8:** fix each as the review recommends, S5-1, S5-3, S5-4 and S5-7 as the owner decided. S5-10 and S5-11 are queued; don't fix them.
- **The four questions:** (1) step 06's text says it shortens CHECK names through `fit_name`; (2) integer list columns get an element CHECK built with `ALL` (and `Vec<u8>` on `int2[]` gets it, per the review's note); (3) step 48's text adds a Postgres service to `bench.yml` and runs the decoding benchmark there; (4) step 13's text binds a `u8` list as `int2[]`, and `{Model}Ref` handles `Vec<u8>` on `int2[]` (the review's note).
- **Plan text:** change wording only as far as these require; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1302 and T-0338 (step 11 runs beside you and adds none).
- **Checks:** `decisions_by_step.py` 0 gaps after the merge; `budget.py` passing (`contracts.md` is read by every step; if step 14 or 41 nears the cap, say so).

Keep the PR body short: a section for this round, your own choices continuing from 14, open questions. Before reporting: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed and new IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 2 (a check under "Review cap", scope `598753a`..head, leaving out what the merge of main brought in); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then the coordinator merges, marks step 05 done and deletes the branch.
