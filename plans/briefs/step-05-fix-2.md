# Brief: step 05, fix round 2 (review 2, the owner's answers)

Done: S5-12 to S5-14 fixed as decided, head `b08d958`, CI green, no new IDs, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-05-model-types` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #14 (step 05, branch `step-05-model-types`, head `1bb0201`) is in: `plans/reviews/step-05-review-2.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 05's review 2" and "Step 05's review 2 choices" (2026-12-17) on origin/main, and PR #14's body. Work on `step-05-model-types` (`git checkout -B s05-fix2 origin/step-05-model-types`, `git push origin HEAD:step-05-model-types`, no force). Read what step 05 reads, plus the parts of other steps the fix touches. This is a focused fix, not a rewrite.

- **Merge main in first:** the PR conflicts with main in the generated `decisions_by_step.md`. Merge `origin/main` in (take main's side of that file and regenerate it with its script).
- **S5-12:** limit R-0201's sentence on list fields to the types step 05 checks, and point to step 13's R-1208 for the rest.
- **S5-13 (a):** give a `Vec<char>` (and `Option` elements of it) the cast-based element CHECK the review tested (`"c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c")`, adjusted for `Option` elements), drop the README notice line and fix R-0190, choice 17 and the PR body to match. Prove on 18.6 and 17.11 that it refuses exactly what morm would refuse to read.
- **S5-14 (a):** every list column gets a separate shape CHECK named `__CHK_{t}_{c}_shape__`: `array_ndims("c") = 1`, plus `array_position("c", NULL) IS NULL` when the element type isn't an `Option`. Name length goes through step 06's shortening as the other CHECK names do. Reword R-0190 to promise it; prove on 18.6 and 17.11 that `'{1,NULL}'` and `'{{1,2},{3,4}}'` are refused and an empty list and a NULL column (for an `Option` field) are taken.
- **S5-15** is queued; don't fix it, apart from keeping the PR body true for what this round changes.
- **Plan text:** change wording only as far as these require; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs, if any, from R-1303 and T-0339 (step 11's fix runs beside you and adds none).
- **Checks:** `decisions_by_step.py` 0 gaps after the merge; `budget.py` passing (step 41 is at 98%: don't add to what every step reads unless you must, and say so if you do).

Keep the PR body short: a section for this round, your own choices continuing from 20, open questions. Before reporting: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding was fixed, changed and new IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 3 (a check, scope `1bb0201`..head, leaving out what the merge of main brought in); after that, focused checks only. Nits to `plans/backlog.md`. Then the coordinator merges, marks step 05 done and deletes the branch.
