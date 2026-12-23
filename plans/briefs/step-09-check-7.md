# Brief: step 09, focused check 7 (fix 6)

Done: `reviews/step-09-check-7.md` at `5bb0ce7`, S9-23 and S9-24 block, no nits, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-09-check-7.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 09's fix 6 on PR #16 (repo `biggaloy/rust-morm`, branch `step-09-validation`, head `81104d3`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 6 changed.

Scope: `git diff 17d9c0a origin/step-09-validation`. Read `plans/reviews/step-09-check-6.md`, INDEX Decisions "Step 09's check 6 choices" and `plans/briefs/step-09-fix-6.md` on origin/main, R-0545 in step 29's file on the branch, and the PR body's "Fix round 6" section.

Check, grading every finding *blocks* or *nit*:

- S9-20 as decided: a `--` comment ends at `\n` or `\r`, matching Postgres on 18.6 and 17.11; no other comment-ending case is missed.
- S9-21 (a) as decided: R-0545's new text is clear and complete enough for step 29 to build, the wrapping it prescribes is safe for every default the macro accepts (try line comments, block comments, strings, dollar quotes, escape strings, quoted names), and the refusal rule catches every default that could still change the DDL's structure. Choice 34 (the test written into R-0545's text, no T- ID) is acceptable under the plan's rules.
- The fix's choice 35 is sound.
- Checks: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 99%), `decisions_by_step.py`; **CI green on `81104d3`, both runs: wait for the pull-request run, which was queued**; PR #16 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S9-8, S9-9, S9-19, S9-22). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-09-check-7.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S9-23`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #16 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #16 (merge commit, `--match-head-commit` with the full SHA), marks step 09 done, deletes the branch, regenerates `decisions_by_step.md`; then starts step 13.
