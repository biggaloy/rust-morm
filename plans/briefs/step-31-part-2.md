# Brief: step 31, build part 2 (the owner's answers and CI)

Done: head `d597519`, CI green but coverage contiguity, new R-1315, one question, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-31-lint` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are finishing step 31 (`lint`) of the rust-morm build. An earlier agent built most of it in PR #39 (branch `step-31-lint`, head `68fe920`), but CI fails in the integration jobs on Postgres 15 to 18 and five questions were open. Read `plans/plan-approved/rules.md`, `contracts.md` (or the sections step 31's Reads list names), `steps/31-lint.md` and its Reads list; on origin/main, INDEX Decisions "Step 31 built in part" and "Step 31's questions" (2026-12-26); and the PR body. Work on `step-31-lint` (`git push origin HEAD:step-31-lint`, no force). If step 14's PR #35 merges into main, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

1. **CI first:** read the failing integration jobs' logs (`gh run view <run> --log-failed`), find each cause and fix it so the tests prove what they ask on 15 to 18.
2. **The owner's answers:**
   - **Q1:** add a `secret` flag to `ColumnMeta` and the manifest (step 28's format; record it in `contracts.md` briefly), and narrow R-0263 to secret columns; build its rule and test.
   - **Q2:** add `decimal: bool` to `ColumnMeta` from `Probe::DECIMAL`, and build R-0427's rule and test.
   - **Q3:** accepted findings live in a `[lint] accept = [...]` section of `morm.toml` (the config loader and its contract), with a "use this when" line and a test.
   - **Q4 and Q5:** statement findings lint the pending migration (`diff(chain, models)`), with `--url` supplying only table sizes; write into step 32's text that it wires the chain in, and build what step 31 can now (a test with a chain made by hand). Keep 10,000 estimated rows or 10 MiB as defaults, settable under `[lint]`.
   Step text changes in the step files and `manifest.json` (`text` and `block`).
3. Before reporting: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (step 41 at about 173,600: `contracts.md` additions count, keep them short), CI green on your final head, both runs (waited for; cancel your own superseded runs). Update the PR body: a section for this round, your own choices continuing from 11, the questions marked answered.

New IDs, if any, start at R-1315 and T-0349 (step 14, beside you, adds none).

Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each CI failure's cause and fix, how each answer was built, changed and new IDs, step 41's figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), then the review cap; then the coordinator merges (step 31 isn't one the owner approves).
