# Brief: step 10, review 3 (the last full review)

Done: `reviews/step-10-review-3.md` at `7830b00`, S10-18 to S10-21 block, S10-22 and S10-23 nits, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-10-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 10 (config, TLS and connecting), PR #9 (repo `biggaloy/rust-morm`, branch `step-10-config`, head `208853e`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last full review.

Scope: the changes since review 2's head (`git diff 89443c0 origin/step-10-config`), and anything blocking that remains in the PR. Read `rules.md`, `contracts.md`, step 10's file and its Reads list on the PR branch, plus step 41's R-1234; on origin/main, `plans/reviews/step-10-review-2.md`, INDEX's step 10 Decisions entries, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Review 2's blocking findings fixed: S10-15 as the owner decided (b), S10-16 as recommended. S10-17 is queued; don't raise it. Probe hard on real servers: any way, through any config source, encoding or locale, to get a setting other than `search_path` into a session, or a `search_path` that takes effect other than whole.
- The shared `search_path` parser agrees with Postgres; R-0109, R-1205 and R-1234 say what the code does.
- The fix's own choices 25 to 29 are sound and don't contradict the plan or a decision.
- Secrets still never reach a message, log or `Debug` output.
- Nothing earlier regressed; anything blocking that remains.
- Checks: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`; `decisions_by_step.py`'s gaps are all step 04's (from PR #8); CI green on the head; the PR body accurate.

Two questions are with the owner (unquoted non-ASCII capitals in one-byte-encoding databases; the nightly and release workflows' test setup); don't decide them. Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-10-review-3.md`, committed to `main` (`git checkout -B s10-review-3 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered from `S10-18`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #9 is ready to merge apart from the two questions.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX; nits and anything left to `plans/backlog.md`, except a finding that would make the library behave wrongly, lose data or mislead a user: that goes to the owner (fix now with a focused check, or queue with a loud README notice).
2. The two questions' answers and any such fix in one round, then a focused check. Then the coordinator merges.
