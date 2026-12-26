# Brief: fix step 29's flaky autovacuum test

Done: a race in the test, PR #42 merged, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its PR isn't open after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

`crates/morm-migrate/tests/scratch.rs`'s `a_role_that_may_not_end_autovacuum_still_drops_its_database` (added in step 14's fix round 2b, under R-0543) has failed once each in later CI runs: on Postgres 15 over the socket (step 15's PR #40 push run) and on Postgres 16 (step 32's PR #41, run on `62e2b95`), passing on rerun. Read INDEX Decisions "Step 14's fix round 2b" and "Step 14's review 3" on origin/main, the test, and `scratch.rs`'s `drop_database`. Find the logs with `gh run view --log-failed` for those runs (`gh run list --branch step-15-reads` and `--branch step-32-proof-files`).

Find the cause. If it's a race in the test (e.g. autovacuum not reaching the database in time, or leaving before the forced drop), make the test deterministic without weakening what it proves. If the library's `drop_database` fallback can itself fail (e.g. a new autovacuum worker arriving after the sessions are ended, or the 5 s wait running out), that's a library bug: fix it, with a test, and say so plainly. No widened timeouts or retries without a reason you can show.

Branch from `origin/main` as `fix-scratch-autovacuum-flake`, open a PR to `main` titled "Fix: step 29's autovacuum drop test flake", and get CI green, both runs, and run the test at least 20 times locally on 15 to 18 where installed (say which). No new IDs; if R-0543's text needs changing, change it in the step file and `manifest.json`. Before reporting: `check_coverage.py` (plain and with `--code crates tests benches fuzz .github`) at 0 problems, `check_step_refs.py`, `decisions_by_step.py` and `budget.py` passing. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Report: PR number and head, CI, the cause with evidence, the fix, local run counts per version, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check if the library changed; otherwise the coordinator merges it (merge commit, full head SHA) and tells the open PRs to take main in.
