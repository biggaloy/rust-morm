# Brief: step 55, the `xmin` compare with an xid horizon

Done: written in at `db94975`, 2026-12-02. Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-32-fix-4` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The last round (PR #3, head `d4e23d9`) probed the owner's `xmin` compare and found xid wraparound breaks it; it raised "xid wraparound and the comment row's `xmin`" in the PR body's "Open questions". The owner chose **(b)**, the xid horizon, recorded in INDEX Decisions "xid wraparound (2026-12-02)" on origin/main, which with "The `<n>`-returns case (2026-12-02)" is what to write in. Write it in on `step-55-enum-proofs` (`git checkout -B fix-horizon origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), and correct `proofs.md` and the choices that record it.

- **What to write in:** wherever morm reads `<n>` (at open, R-0981's read at a failure, the read when a transaction ends), the same query reads the comment row's `xmin`; at open it also reads the snapshot's lowest running xid and morm computes `C`, the first full 64-bit xid at or after it whose low 32 bits equal that `xmin`; later reads also read the next xid. The connection's server counts as changed when `<n>` or `xmin` differs from the values it opened under, or the later read's next xid is above `C`. Put it in R-0981, R-0982, R-1270's procedure and state table, R-1271 (guarantees, "Churn", "Memory", costs), R-0984, T-0319 and T-0311, R-1116, and the README notices the last rounds touched (R-1288 loud, R-1292 and the rest). Drop the `<n>`-returns case's statement as a change made by hand wherever it's stated, saying instead why it's closed. State the cost (two more words per connection, no extra query, no xid assigned) and the spare replacements (one per connection per about 2^32 xids; a connection opened while a transaction older than the comment's last write runs, churn bounded by session-class failures while it runs) where costs and churn are stated, the churn loudly in R-1288.
- **Prove it on real Postgres 17.11 and 18.6,** primary and hot standby, from the kept probes (`plans/models/step-55/probes/xmin_probe*.sh`): the query and `C` on both; the wraparound case with `pg_resetwal`, caught; the long-transaction spare and its end; a standby, where the snapshot's xids come from the primary; and a subtransaction's xid. If anything shows a stale connection can look unchanged, stop and raise it as an open question with options and a recommendation; never keep a case as stated.
- **Re-check** every bound that counts replacements by `<n>` (R-1271's "Churn", I3, I4) for each committed write of the comment row and the spares above, and state them.

**The PR body:** it is at 228,485 bytes. Before your edits, move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main`, as earlier rounds did, so the body ends well under 240,000. Move the open question to "Answered" with the owner's option.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; on origin/main INDEX Decisions "xid wraparound (2026-12-02)" and the entries before it back to "The thirty-second review's FJ2 (2026-12-02)".

**The model:** start from `plans/models/step-55/` on origin/main; don't edit that folder. Put the compare in: a row version per comment write with its xid, a 32-bit `xmin`, the horizon, wraparound events, and long transactions that hold the lowest running xid back. Keep switches for the old `<n>`-only compare and for `xmin` without the horizon; script the lowering-and-back case (passes now, fails under the `<n>`-only switch) and the wraparound case (passes now, fails without the horizon). Run every setting, switch and break again and show it. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-32-fix-4` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this round; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 315). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report, the PR body posted and read back and CI green on your final head included; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, what the probes showed, what changed, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "xid wraparound, written in (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main` (its README naming the head and work commit), then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-third review (pattern: `briefs/step-55-review-32.md`): PR #3, scope since `9066409`, findings `FK1, …` to `plans/reviews/step-55-review-33.md`; it should check FJ2(b), (c) and the `xmin` compare with its horizon as design changes, not only wording.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
