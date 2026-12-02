# Brief: step 55, the thirty-second review's fix

Done: fixed at `74ff319`, 2026-12-02. Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-32-fix` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-second review of PR #3 is in: `plans/reviews/step-55-review-32.md` on origin/main (`3d819c4`). It found FJ1 (minor) and FJ2 (should fix). The owner chose FJ2's option **(b)**, recorded in INDEX Decisions "The thirty-second review's FJ2 (2026-12-02)". Fix both on `step-55-enum-proofs` (head `9066409`; `git checkout -B fix-review-32 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), and correct `proofs.md` and the choices that record them.

- **FJ2, option (b), close the case in the procedure:** in a pool that reaches several servers, morm reads `<n>` when a connection opens and counts a connection old in any epoch whose `<n>` is above the one it opened under. Put this in R-0981 (its epoch test, "Old connection" and its closing reason), R-1270's procedure and state table (the per-connection word), and T-0319 (the simulation and the invariants it touches, I8 among them), and state its cost (one more catalog read per open in such a pool, a word per connection) where the text states the procedure's costs (R-1271's "What the second row costs" or wherever the text keeps them), and in the README where R-1288 says what a pool that reaches several servers gives up. Then check that R-0981's, R-1040's, R-1292's, R-1271's and I8's times after a migration hold from the commit for a lagging standby, trace the review's case (`W` = 60 s, commit at 0, the pool learns at 20, B replays at 30) and probe 3's, and say in `proofs.md` why they hold, correcting the FI2 re-check and choice 284 in place. Look for anything else the read at open changes: connections opened while Postgres refuses connections, a read at open that fails or races the pool's own read, a lowered `<n>` (R-1270's lowering rule), PgBouncer (row D2), single-server pools (which don't read), and the churn and span bounds (R-1271's "Churn", I4). If any of these needs a design choice the owner hasn't made, it's an open question with options and a recommendation.
- **FJ1:** R-0984's "never" and its "until then" list, reworded to match the text after FJ2(b): the review's FJ1 wording was written for option (a), so keep what of it still holds (while Postgres refuses connections, the held-connection case) and drop or reword the lagging-standby clause to what (b) leaves.

**The PR body comes first:** it is at 238,632 bytes, near GitHub's 262,144 limit. Before anything else, move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main` (as the twenty-ninth review's fix did, at `b46a0ea`), so the body is under about 200,000 bytes, and push that to `main`.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-second review's FJ2 (2026-12-02)" and the entries before it back to "The EZ fix round's five open questions (2026-11-25)".

**The model:** start from `plans/models/step-55/` on origin/main; don't edit that folder. FJ2(b) changes what the model checks: put the read at open and the per-connection `<n>` in, add the review's lagging-standby trace as a scripted case (it must fail I8 on the old procedure and pass on the new), run the settings and the switches again, and show it. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-32-fix` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 288). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report, the PR body posted and read back and CI green on your final head included; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "The thirty-second review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-third review (pattern: `briefs/step-55-review-32.md`): PR #3, scope since `9066409`, findings `FK1, …` to `plans/reviews/step-55-review-33.md`; it should check FJ2(b) as a design change, not only wording.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
