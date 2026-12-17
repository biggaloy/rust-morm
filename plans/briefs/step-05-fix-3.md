# Brief: step 05, focused fix 3 (review 3)

Done: S5-16 and S5-17 fixed, head `fc05530`, CI green; one open question (`Vec<u8>` on `_int2`), 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-05-model-types` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #14 (step 05, branch `step-05-model-types`, head `b08d958`) is in: `plans/reviews/step-05-review-3.md` on origin/main. Two findings block; neither makes the library read a wrong value or lose data, and both have a clear fix. Work on `step-05-model-types` (`git checkout -B s05-fix3 origin/step-05-model-types`, `git push origin HEAD:step-05-model-types`, no force). This is a small, focused fix.

- **Merge main in first:** `decisions_by_step.md` conflicts again; take main's side and regenerate it with its script.
- **S5-16 (the review's fix a):** every list field gets the shape CHECK whatever its `sql` spelling (including Postgres's `_name` array forms such as `_text`, `"_text"`, `pg_catalog._text`), except `Vec<u8>` off an integer array. Prove on 18.6 and 17.11 that `Vec<String>` on `_text` now refuses `{a,NULL}` and `{{a,b},{c,d}}` with 23514 naming the CHECK; keep the existing proof test passing.
- **S5-17:** reword R-0201's sentence as the review suggests, so it claims only what step 05 checks (`Vec<u8>`'s actual cases; R-1208's text form included in what step 13 allows). Wording only.
- **S5-18 and S5-19** are nits queued in `plans/backlog.md`; don't fix them.
- **Plan text:** change wording only as far as these require; list changed IDs; `manifest.json` and `coverage.md` in step; no new IDs.

Keep the PR body short: a section for this round, own choices continuing from 25. Before reporting: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` 0 gaps, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of this fix (S5-16 and S5-17 only, scope `b08d958`..head without the merge); nothing blocking: the coordinator merges PR #14, marks step 05 done, deletes the branch.
