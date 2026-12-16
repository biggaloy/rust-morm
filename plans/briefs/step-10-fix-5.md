# Brief: step 10, fix round 5 (S10-27, S10-28)

Started 2026-12-16, done 2026-12-16 at `28e635a` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-10-config` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 2 of PR #9 (step 10, branch `step-10-config`, head `24c49df`) is in: `plans/reviews/step-10-check-2.md` on origin/main. The owner took both recommendations: read INDEX Decisions "Step 10's focused check 2" and "S10-27 and S10-28" (2026-12-16) on origin/main, and PR #9's body. Work on `step-10-config` (`git checkout -B s10-fix5 origin/step-10-config`, `git push origin HEAD:step-10-config`, no force).

- **Merge main in first:** step 04 (PR #8) has merged. Merge `origin/main` into the branch, resolving conflicts so both sides' changes stay (regenerate `decisions_by_step.md` with its script); then `budget.py` must pass with both.
- **S10-27 (a):** R-1234 (step 41): the startup statement also returns the configured value as the server holds it (`$1::text`), and morm parses and compares that instead of its own text; a T-0297 case for `¦` in an EUC_JP database; R-1234's "always passes" made true.
- **S10-28:** a step that names `contracts.md` sections in its Reads list also lists the sections it skips (in the same Reads item form, marked as skipped), and `budget.py` fails on any `contracts.md` heading that such a step neither reads nor skips; step 14's skip list written; `rules.md` and `write_reads.py` to match; a test of the tool if the tools have tests.
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. Add no new IDs (step 05 runs beside you and holds R-1302 and T-0338 on).
- **Checks:** `decisions_by_step.py` with no step 10 gaps; `budget.py` passing; report step 14's tokens.

S10-17, S10-22, S10-23, S10-25, S10-26 and S10-29 to S10-32 are queued; don't fix them. Keep the PR body short: a section for this round, your own choices continuing from 39, open questions. Before reporting: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each item was fixed, changed IDs by step, step 14's tokens, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of `24c49df`..head (leaving out what the merge of main brought in) against S10-27 and S10-28; output `plans/reviews/step-10-check-3.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; `budget.py` passing), marks step 10 done and deletes the branch. Then the Dependabot PRs.
