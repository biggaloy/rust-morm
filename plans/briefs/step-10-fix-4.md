# Brief: step 10, fix round 4 (S10-24, step 14's budget)

Started 2026-12-10, done 2026-12-16 at `24c49df` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-10-config` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Step 10's focused check is in: `plans/reviews/step-10-check-1.md` on origin/main. The owner chose S10-24 (a) and narrowing step 14's reads: read INDEX Decisions "Step 10's focused check" and "S10-24 and step 14's budget" (2026-12-10) and the earlier step 10 entries on origin/main, and PR #9's body. Work on `step-10-config` (PR #9, head `6126860`; `git checkout -B s10-fix4 origin/step-10-config`, `git push origin HEAD:step-10-config`, no force). Read what step 10 reads, plus step 41's R-1234 and T-0297, step 14's file and its Reads list, and `plans/plan-approved/tools/write_reads.py`.

- **S10-24 (a):** R-1234 (step 41) says the startup check has the server read both lists in its one statement, folding unquoted names as the database does (`parse_ident`), and stops the pool loudly, naming both values, if the session's `search_path` doesn't survive `convert_from(convert_to(..., 'UTF8'), 'UTF8')` unchanged; T-0297 tests the review's folding case (a one-byte locale that folds `À`) and a duplicate-code case (EUC_JP); correct question 2's advice in R-1234 and R-1237 if it now overstates. Plan text only for step 41's parts; nothing in step 10's code needs to change unless the shared parser's doc claims too much.
- **Step 14's budget (a):** narrow step 14's Reads list (through `write_reads.py`) to the `contracts.md` sections and the parts of steps 10, 41 and 50 its text relies on, so it stays under the cap with PR #8's `contracts.md` too (PR #8, `step-04-model-core`, head `8b28c80`: measure with its `contracts.md` and step files in a copy) and keeps room to grow. Check nothing step 14 must follow drops out of its reads. If PR #8 has merged by then, merge main in instead of using a copy.
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. Add no new IDs; if one is truly needed, stop and report it.
- **Checks:** `decisions_by_step.py` with no step 10 gaps on the branch and with origin/main's `INDEX.md`; `budget.py` passing on the branch and on the combined copy with PR #8; report step 14's number both ways.

Don't merge PR #8 in. Merge main into the branch only if GitHub reports a conflict with main, or PR #8 has merged, and say so. S10-17, S10-22, S10-23, S10-25 and S10-26 are queued; don't fix them. Keep the PR body short: a section for this round, your own choices continuing from 34, open questions. Before reporting: `check_coverage.py --step 10 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each item was fixed, changed IDs by step, step 14's tokens (alone and with PR #8), your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of `6126860`..head against S10-24 and step 14's narrowed reads (nothing step 14 must follow lost); output `plans/reviews/step-10-check-2.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 10 done and deletes the branch.
