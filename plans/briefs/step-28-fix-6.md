# Brief: step 28, focused fix 6 (check 6's S28-26, S28-27)

Done: head `da69007`, CI green, R-0046 changed, two questions, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-28-check-6.md` and INDEX Decisions "Step 28's focused check 6" and "Step 28's check 6 choices" (2026-12-24) on origin/main. Work on `step-28-manifest` (head now `3cbfb97`; `git push origin HEAD:step-28-manifest`, no force). Step 07's PR #30 has merged into main and PR #29 still merges cleanly; take `origin/main` in only if that stops being true (merge, never rebase), keeping `budget.py` passing. This is a focused fix, with tests on real cargo.

- **S28-26:** the same package from the same source counts as the same crate whatever the version requirement and whether either side is optional (don't decide from the featureless run's edges); requirements cargo can't unify are left to cargo's own resolver error with choice 37's hint. Drop "or version" from the README's command-line notice. Real-cargo tests: `serde = "1"` beside `serde = "1.0.200"`, each side optional in turn, is accepted and both crates' models reach the manifest; a genuinely different crate under the key is still refused.
- **S28-27:** reword the S28-18 notice's clause: another member's optional dependency with that key is also turned on, with that member's same-named feature, so a model behind that feature can add an unused table (nothing is lost).

Add no new IDs (step 08 holds the next free range); write into R-0046. If a new ID is unavoidable, stop at a clean commit and report it. Step text changes in the step file and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 37. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 6; nothing blocking: the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done and starts step 56.
