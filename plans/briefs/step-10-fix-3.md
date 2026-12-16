# Brief: step 10, fix round 3 (review 3, questions 2 and 3)

Started 2026-12-10, done 2026-12-10 at `6126860` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-10-config` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #9 (step 10, branch `step-10-config`, head `208853e`) is in: `plans/reviews/step-10-review-3.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 10's review 3" and "Steps 04 and 10, review 3 choices" (2026-12-10) and the earlier step 10 entries on origin/main, and PR #9's body. Work on `step-10-config` (`git checkout -B s10-fix3 origin/step-10-config`, `git push origin HEAD:step-10-config`, no force). Read what step 10 reads, plus step 41's R-1234 and T-0297, and step 50's PgBouncer notices.

- **S10-19:** the shared parser doesn't cut names; tests in a non-UTF8 database where two long names share their first 63 bytes.
- **S10-18:** "control character" in R-0109, the settings row and the shipped `morm.toml` says ASCII.
- **S10-20:** step 10's parser tests are tagged R-0109 only, not R-1234.
- **S10-21:** one sentence in R-0109 and the shipped file: after `RESET search_path`, `RESET ALL` or `DISCARD ALL` in the app's own SQL, a non-ASCII `search_path` falls back to the role's.
- **Question 2 (a):** R-1234 and the README's PgBouncer notice (step 50) tell users to write a non-ASCII name with capitals in double quotes, in its stored case.
- **S4-18 (a), for step 04:** step 41's startup check (R-1234, T-0297) also refuses a `SQL_ASCII` database, with a message saying why.
- **Question 3 (a):** `nightly.yml` and `release.yml` get the integration job's setup (the second server, the socket volume, the variables, the locale step); `repo_policy.rs` to match.
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. Add no new IDs (step 04 is adding IDs in parallel); if one is truly needed, stop and report it.
- **Checks:** `decisions_by_step.py` with no step 10 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Don't merge PR #8 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. S10-17, S10-22 and S10-23 are queued; don't fix them. Keep the PR body short: a section for this round, your own choices continuing from 30, open questions. Before reporting: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each item was fixed, changed IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check ("Focused check" brief) of `208853e`..head against S10-18 to S10-21, S4-18 and questions 2 and 3; output `plans/reviews/step-10-check-1.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first), marks step 10 done and deletes the branch.
