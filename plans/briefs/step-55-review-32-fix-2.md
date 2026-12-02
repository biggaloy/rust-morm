# Brief: step 55, the read at open's leftovers, option (c)

Done: written in at `2d012b6`, 2026-12-02. Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-32-fix-2` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-second review's fix (PR #3, head `74ff319`) raised one open question, "The read at open's two leftovers" in the PR body's "Open questions". The owner chose **(c)**, recorded in INDEX Decisions "The read at open's leftovers (2026-12-02)" on origin/main. Write it in on `step-55-enum-proofs` (`git checkout -B fix-leftovers origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), and correct `proofs.md` and the choices that record it.

- **(c), as the PR body words it:** where a read on the failing connection exists, outside a transaction and after a whole rollback (R-0981's read, applied or not), judge the connection by its own server: old by its `<n>` only when its server's `<n>` changed since it opened. Elsewhere (inside a savepoint, on a held connection inside the app's transaction, after a failed read), return the error as it is on a connection its open time doesn't make old, and read `<n>` on that connection when its transaction ends, outside it, replacing it then if its `<n>` changed since it opened. R-1292's savepoint time becomes "or until that transaction ends" on such a connection; a held connection is closed at release already. Put it in R-0981, R-1270's procedure and state table, R-1271 (guarantees, "Churn", "Memory", "What the second row costs"), T-0319 and T-0311, R-0984, and the README notices (R-1288 loud, R-1292, and the others the last round touched), and state its cost (one read per such transaction) where costs are stated.
- **The case (c) brings:** a lowering and a migration that bring `<n>` back to the value a connection opened under can't be told from no change. Look for a way to close it within the decided procedure (for example, whether the pool's own record of moves already tells it); if it closes without a new design choice, close it and show it; otherwise state it as a change made by hand is stated, and raise it as an open question with options and a recommendation.
- **Re-check** the two leftovers of the last round (the churn and the one case) under (c), with the model and the review's trace, and every bound that counts them (R-1271's "Churn", I3, I4, I8), stating in `proofs.md` what (c) closes, what it leaves, and why.

**The PR body:** it is at 199,964 bytes. If your edits would take it past about 240,000, first move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main`, as the last round did. Move the open question to "Answered" with the owner's option.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; `plans/reviews/step-55-review-32.md`; on origin/main INDEX Decisions "The read at open's leftovers (2026-12-02)" and the entries before it back to "The EZ fix round's five open questions (2026-11-25)".

**The model:** start from `plans/models/step-55/` on origin/main (the last round's, with `FJ2_OPT=b` already sketched); don't edit that folder. Put (c) in as the procedure, keep (a) as a switch, run every setting, switch and break again, script the lowering-and-back case, and show it. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-32-fix-2` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this round; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 299). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report, the PR body posted and read back and CI green on your final head included; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, what (c) changed, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "The read at open's leftovers, written in (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-third review (pattern: `briefs/step-55-review-32.md`): PR #3, scope since `9066409`, findings `FK1, …` to `plans/reviews/step-55-review-33.md`; it should check FJ2(b) and (c) as design changes, not only wording.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
