# Brief: PR #49, focused check

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/pr-49-check.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below.

---

You are the independent checker of the fixes on PR #49 (repo `biggaloy/rust-morm`, branch `fix-connection-bound`, head `60e4ee41`), which counts each server process against a pool's bound until it has ended. You did not write it. A focused check under "Review cap" in `plans/coordinator-briefs.md`: only `git diff ce8374b2 origin/fix-connection-bound`.

Read `plans/reviews/pr-49-review.md`, `plans/briefs/connection-bound-fix.md`, INDEX Decisions "Owner answers (2027-01-01)" and "PR #49's review (2027-01-01)", and the PR body (choices 47 to 54, question 11). On real Postgres 15 to 18, grading every finding *blocks* or *nit*:

- **P49-1 to P49-10** fixed: rerun the review's own cases, and confirm the new tests catch each defect.
- **The hand-over of a returned connection** (P49-2, choice 47): no lost wake-up, order kept, a cancelled or timed-out waiter never swallows a connection, and a broken or too-old one isn't handed over as good.
- **The wait on starting a pool** (P49-4, choices 52 and 53): no deadlock between pools on one budget, including two that start at once and one started while the old pool is held by the same task; the error when it times out is clear.
- **The cut-off login** (P49-3, choice 50): the half-closed socket leaks no task or file descriptor, also with TLS and with a server that never answers.
- **Timers and tasks** all end when a pool closes or the runtime shuts down.
- The mixed load on 17 and 18, and the checkout cost beside `0490a2a9`.
- Changed texts (R-0643, R-0650, R-0981, T-0311), the README and the docs say what the code does.
- Question 11 is with the owner: check its facts, don't grade the choice.
- Checks: `check_coverage.py` both forms, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head, both runs; the PR body accurate; merges with origin/main and PRs #40 (`b834826c`) and #41: resolve #40's conflicts in scratch as the PR says and run the stale, pool, pooler, reads, unnamed and slow-exit tests on the result.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Don't print environment variables: some hold tokens. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/pr-49-check.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `P49-11`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #49 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Build the owner's answer to question 11 with any blocking findings, checked on those lines. Then it merges after #47 and #48, on the owner's go-ahead.
