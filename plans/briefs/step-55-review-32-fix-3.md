# Brief: step 55, the `<n>`-returns case, option (b)

Done: stopped before writing in, at `d4e23d9`, 2026-12-02 (wraparound, to the owner). Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-32-fix-3` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Writing in option (c) (PR #3, head `2d012b6`) raised one open question in the PR body's "Open questions": a lowering and a migration that bring a server's `<n>` back to the value a connection opened under. The owner chose **(b)**, recorded in INDEX Decisions "The `<n>`-returns case (2026-12-02)" on origin/main. Write it in on `step-55-enum-proofs` (`git checkout -B fix-xmin origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), and correct `proofs.md` and the choices that record it.

- **(b), as the PR body words it:** wherever morm reads `<n>` (at open, R-0981's read at a failure, the read when a transaction ends), read the `xmin` of the `pg_description` row that holds `<n>` in the same query, keep it per connection beside `<n>`, and count a connection's server as changed when either differs from the values it opened under. Put it in R-0981, R-0982, R-1270's procedure and state table, R-1271 (guarantees, "Churn", "Memory", costs), R-0984, T-0319 and T-0311, R-1116, and the README notices the last two rounds touched, and drop the case's statement as a change made by hand wherever it was stated, saying instead why it's closed.
- **Prove it on real Postgres (17.11 and 18.6), before writing it in:** that the row's `xmin` changes at every write that changes it, the lowering-and-back sequence included; that `VACUUM`, `VACUUM FULL`, `VACUUM FREEZE` and autovacuum's freezing don't change what morm compares, or, if they change it, only make a connection look changed (a spare replacement, never a missed one), and how often; that a standby replays it the same; and what xid wraparound does (an equal `xmin` on a different row version after wraparound: say whether it can happen while a connection lives, and with what bound, by reasoning from Postgres's freezing limits and with a probe where one is feasible, e.g. `pg_resetwal` on a throwaway cluster). Also check `pg_upgrade`, dump and restore, and a migration that rewrites the comment with the same text. If any of these breaks (b), so a stale connection can look unchanged, stop writing it in and raise it as an open question with options and a recommendation; never keep a case as stated.
- **Re-check** every bound that counts replacements by `<n>` (R-1271's "Churn", I3, I4) for the replacements a vacuum or freeze may add, and state them.

**The PR body:** it is at 217,130 bytes. If your edits would take it past about 240,000, first move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main`, as earlier rounds did. Move the open question to "Answered" with the owner's option.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; on origin/main INDEX Decisions "The `<n>`-returns case (2026-12-02)" and the entries before it back to "The thirty-second review's FJ2 (2026-12-02)".

**The model:** start from `plans/models/step-55/` on origin/main; don't edit that folder. Put (b) in (a row version per comment write, with freezes and vacuums that may change what's compared if the probes say so), keep the old compare as a switch, script the lowering-and-back case (it must pass now and fail under the switch), run every setting, switch and break again, and show it. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-32-fix-3` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this round; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 312). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report, the PR body posted and read back and CI green on your final head included; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, what the probes showed, what (b) changed, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "The `<n>`-returns case, written in (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main` (its README naming the head and work commit), then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-third review (pattern: `briefs/step-55-review-32.md`): PR #3, scope since `9066409`, findings `FK1, …` to `plans/reviews/step-55-review-33.md`; it should check FJ2(b), (c) and the `xmin` compare as design changes, not only wording.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
