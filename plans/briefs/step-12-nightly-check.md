# Brief: step 12, focused check of the nightly fix (PR #27)

Done: `reviews/step-12-nightly-check.md` at `b129bb4`, nothing blocks, S12-18 to S12-20 nits, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-nightly-check.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for PR #27 (repo `biggaloy/rust-morm`, branch `fix-12-lost-hold`, head `72c92d5`), "Step 12: fix nightly and release lacking the server-restart command". You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main.

Scope: `git diff origin/main...origin/fix-12-lost-hold`. Read INDEX Decisions "Step 12's nightly fix" (2026-12-23), `plans/briefs/step-12-nightly-fix.md`, and the PR body.

Check, grading every finding *blocks* or *nit*:

- The cause is right: nightly's property job and release's test job lacked `MORM_TEST_RESTART`, so step 11's and step 12's restart tests panicked before testing anything; the library isn't at fault (the agent looped the test 200 times on 18.6 and 17.11; spot-check that).
- The workflow changes give each job a restart command that restarts the very server its `MORM_TEST_DSN` points at, and nothing else in those workflows changed.
- The new `repo_policy.rs` guard (`every_test_run_against_a_service_container_can_restart_it` and its companion) catches a future workflow step that runs the restart tests without the variable, and doesn't pass by accident (try removing the variable from each of the three jobs, and adding a new job that runs them). Say whether a test outside `hold.rs` and `pool.rs` that restarts the server would slip past it.
- Every other workflow job that runs tests against a server gets what `ci.yml`'s integration job gets, as step 10's decision says; list any other gap of that kind you find.
- Checks: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); the nightly run the agent dispatched on the branch (51349360159) passed its property job; PR #27 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-12-nightly-check.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S12-18` (check `plans/reviews/step-12-*.md` for the last S12 number used and start after it if higher). Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #27 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: PR #27 changes workflow files, so the owner merges it; tell the owner it's ready.
