# Brief: step 31, fix round 1 (review 1 and the owner's answers)

Done: head `6c92e92`, CI green but the contiguity check (PR #35 not merged yet), 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-31-lint` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 31's PR #39 (`plans/reviews/step-31-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 31's review 1" and "Step 31's review 1 choices" (2026-12-26). Work on `step-31-lint` (head now `d597519`; `git push origin HEAD:step-31-lint`, no force). When step 14's PR #35 merges into main, take `origin/main` in (merge, never rebase), resolving `coverage.md` and `manifest.json` by keeping both sides, and regenerate `decisions_by_step.md`; that clears the coverage job's contiguity check. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Fix, each with tests on real Postgres 15 to 18:

- **S31-5 (a):** `data-loss` findings are never filtered by size.
- **S31-6 (c):** the secret-name rule matches whole words of the column name (splitting snake_case and camelCase; `api_key`, `apiKey`, `password`, `token`, `secret`) and only on column types that can hold text; tests for `secretary_id`, `max_tokens`, `token_count integer` (quiet) and `apiKey text` (fires).
- **S31-7 (b):** `[migrations] dir` resolves against the workspace root (as the config loader finds it), and an empty chain is said on stderr, so Q6 (a)'s refusal can't be bypassed from a member folder or with `MORM_CONFIG`; tests for both.
- **S31-1:** `SECURITY DEFINER` is read from `pg_proc.prosecdef` (or equivalent), not the printed text, so `STABLE`, `STRICT`, `LEAKPROOF` and `COST` don't hide it.
- **S31-2:** an unanalyzed table is judged by its real size and a row estimate from its pages, and partitions count whether or not analyzed.
- **S31-3:** accepted keys are matched before the size filter, so an accepted key is never reported as unused because its table was small.
- **S31-4:** a table the chain has but the `--url` database doesn't counts as big (reported), not quiet.
- **S31-8:** loud README notices for `--url`'s and the `[lint]` bounds' filtering.
- **S31-9:** R-1273 (step 10's file) lists the shipped `morm.toml`'s tables including `[lint]`.
- **S31-10:** a statement finding's key includes the column when the op names one.
- **Nits S31-11 to S31-14 (cheap):** fix them in the same round.

New IDs, if any, start at R-1316 and T-0349. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 18. Before reporting: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain at 0 problems (once PR #35 has merged and main is in; if it hasn't merged by the time you're done, report the one contiguity problem), `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges.
