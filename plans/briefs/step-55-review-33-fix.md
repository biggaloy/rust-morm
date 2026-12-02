# Brief: step 55, the thirty-third review's fix

Done: fixed at `7743813`, 2026-12-03. Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-33-fix` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-third review of PR #3 is in: `plans/reviews/step-55-review-33.md` on origin/main (`ad050a5`). It found FK1 (should fix) and FK2, FK3 (minor). The owner chose FK1's option **(a)**, recorded in INDEX Decisions "The thirty-third review's FK1 (2026-12-02)". Fix all three on `step-55-enum-proofs` (head `db94975`; `git checkout -B fix-review-33 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them.

- **FK1, option (a):** when the comment row doesn't exist at a connection's open, `C` is the open's lowest running xid. Put it in R-0981, R-1270's procedure and state table, R-1271 (guarantees, "Churn", spares), T-0319 (I8 and the model's world: a comment that can be missing, written and removed) and T-0311, and R-1288's loud notice with its spare (only while a database has no comment). Prove it on real Postgres 17.11 and 18.6, primary and hot standby, with the review's probe 1 (missed before, caught now) and probe 5. Sweep every other place a read can find no row (at a failure, at a transaction's end, the startup statement) for the same gap.
- **FK2:** a forgotten prepared transaction holds spare (ii) with no session and across restarts, and `idle_in_transaction_session_timeout` doesn't end it: state it, loudly in R-1288 with how to find and end one (`pg_prepared_xacts`), and add the crossing case R-0981 and R-1271 state, as the review gives.
- **FK3:** R-1116 says the startup statement in a pool that reaches several servers also reads R-0981's `xmin` and snapshot-bound columns for the first connection's stored values.

**The PR body:** it is at 224,967 bytes. If your edits would take it past about 240,000, first move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main`, as earlier rounds did.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-third review's FK1 (2026-12-02)" and the entries before it back to "The thirty-second review's FJ2 (2026-12-02)".

**The model:** start from `plans/models/step-55/` on origin/main; don't edit that folder. Put FK1(a) in (a comment that can be missing at open, then written and removed), keep the old rule as a switch, script probe 1's sequence (passes now, fails under the switch), add FK2's prepared transaction to the long-transaction setting if it changes a count, run every setting, switch and break again, and show it. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-33-fix` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit; its README names the final head and the work commit, never the wip branch.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 326). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, what the probes showed, one bullet per finding, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "The thirty-third review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-fourth review (pattern: `briefs/step-55-review-33.md`): PR #3, scope since `db94975`, findings `FL1, …` to `plans/reviews/step-55-review-34.md`, confirming nothing since `9066409` regressed.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
