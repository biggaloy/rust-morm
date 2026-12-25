# Brief: step 14, fix round 1 (review 1 and the owner's answer)

Done: head `f3e2de9`, CI green, R-1221, T-0281, T-0318, R-0670, R-1205 changed, one question, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 14's PR #35 (`plans/reviews/step-14-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 14's review 1" and "Step 14's review 1 choices" (2026-12-25). Work on `step-14-statements` (head now `c3285eb`; `git push origin HEAD:step-14-statements`, no force). If step 30's PR #34 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Fix, each with tests on real Postgres 15 to 18 (PgBouncer and the standby job where the case says):

- **S14-2 (a):** `standard_conforming_strings=on` is sent in the startup options as `TimeZone` is; where the option can't reach the server (a pooler that drops startup options), the connection checks the setting at start and refuses with a clear error if it's off. Test both.
- **S14-1:** the fragment scanner follows Postgres's string-continuation rule (whitespace with a newline between two quoted parts continues the string, in every mode: E, standard, B, X, N, U&), so no `$n` is invented; tests with the review's case and each mode.
- **S14-3:** a checkout's begun take finishes under the `<n>` its step started with; T-0318's named case as a test.
- **S14-4:** pending slots store their expiry and expire on time.
- **S14-5:** a failed first prepare is never judged as a cached statement (R-0983); test with `42883` and a typo casting to a non-built-in type.
- **S14-6:** a `FATAL` error on a cached statement returns its own typed error (e.g. `TransactionTimeout`), never a fresh run on the dead connection.
- **S14-7:** pools on one server share the momentary-extra budget, so together they never pass the process's connection budget.
- **S14-8:** one loom model covers every interleaving T-0318 describes (not copies of the logic), or say exactly why the bound used is complete.
- **S14-9:** the flaky PgBouncer test is made deterministic with the review's hidden pause hook (or its fallback), proving the second run reaches another session by `pg_backend_pid()`.

Step 41 is at about 179,880 of 180,000 once PRs #34 and #35 both merge; step 30's fix round is narrowing what step 41 reads to make room. Add nothing step 41 reads unless you must; report step 41's figure on your branch and merged with `step-30-schema-diff`. No new IDs unless unavoidable (then R-1315, T-0349). Step text changes in the step files and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 20. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, step 41's figures, your own choices, open questions, leftovers.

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
