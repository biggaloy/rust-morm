# Brief: step 03, fix round 2 (the API decisions)

Started 2026-12-09, done 2026-12-09 at `18208ba` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #7 (branch `step-03-contracts-freeze`, head `1c2c54c`) raised questions 4 to 9 in fix round 1. The owner took every recommendation and confirmed choice 32: read INDEX Decisions "Step 03's API questions (2026-12-09)" and "Step 03's questions (2026-12-09)" on origin/main, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix2 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads (its Reads list now includes the API parts of steps 14 to 27).

- **Code and `contracts.md`:** freeze each decision: (4) column calls without a turbofish, the model taken from `F`; (5) builders end in an async method (choose the names per kind of call, consistently, and list them), with no boxing, and a test that a repeated call allocates nothing where that can be checked at this stage; (6) `update_only` takes a tuple; (7) `db.pool(name)` is `async fn -> Result<Db>`; (8) limits take a `Duration`; compile-fail tests for the old shapes where they'd compile by accident.
- **Plan text:** change every example and requirement in the step files that uses an old shape, wherever it is (search all 60 step files, not only step 03's Reads), so the plan and the frozen API agree; change wording only as far as the decision requires. List every ID whose text changed, by step, and update `manifest.json` and `coverage.md` so the checker passes. (9) Add `db.extra_conn()`'s loud README notice as a new requirement in step 50, next to its "use this when" line (R-0873); new IDs from R-1295 and T-0330.
- **Budget:** run `budget.py`; every step stays under the cap. If one can't, stop and report it as an open question.

Keep the PR body short: a section for this round, your own choices continuing from 36, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` and `decisions_by_step.py` at 0 gaps, `budget.py` passing, CI green on your final head (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what changed in code and plan (IDs by step), the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs). Then review 1 (deep) under "Review cap", graded; nits to `plans/backlog.md`.
2. Fix, review 2, review 3 only if needed; then PR #7 to the owner. Never merge without the owner's approval.
