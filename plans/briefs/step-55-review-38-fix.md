# Brief: step 55, the thirty-eighth review's fix

Done: fixed at `ecc3553`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-38-fix` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-eighth review of PR #3 is in: `plans/reviews/step-55-review-38.md` on origin/main (`b983ce0`). It found FP1 and FP2, both minor, none needing an owner choice. Fix both on `step-55-enum-proofs` (head `96cffad`; `git checkout -B fix-review-38 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them.

- **FP1:** R-0981's churn sentence, R-1271's "Churn" and R-1288 add spare (ii)'s tail: each connection opened while the transaction runs and still open when it ends counts as changed once more afterwards, at most `max + 1` per server; R-1288 says that on a quiet server the crossing's whole cost comes after the transaction ends. Check the model's count after the transaction ends against `max + 1` per server.
- **FP2:** R-1288's crossing condition uses the same words as R-0981, R-1271 and its own next sentence: still runs, or is prepared and not yet committed or rolled back, and on a standby until it replays the end.

**This is the fourth round of wording slips in the spares.** So, after FP1 and FP2, go through every statement of spares (i), (ii), (iii) and the crossing in steps 14, 20 and 50, and in `proofs.md` and the PR body, as a table: for each, its condition, when it starts, when it stops (with any tail), its bound, and who it applies to (primary, standby, prepared transactions), against R-0981, R-1270 and R-1271 as the source. Fix every row that differs, and put the table in `proofs.md`, so the next review can check it in one place.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-seventh review's fix (2026-12-03)" and the entries before it back to "The thirty-third review's FK1 (2026-12-02)".

**The model:** if its counts or checks need to change for the tail (FP1), start from `plans/models/step-55/` on origin/main (don't edit that folder), make the change, run the affected settings, switches and breaks again, and show it, keeping the work on `wip/step-55-review-38-fix` under `plans/wip/step-55/` and reporting its commit (its README names the final head and the work commit); if not, say why. Record the round in `proofs.md`.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs expected; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (201,551 bytes; if your edits would take it past about 240,000, first move older round sections word for word to `plans/reviews/step-55-pr-history.md` on `main`) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 358). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, never a `wip/...` branch.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, the table's results, changed IDs by step, the model, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed IDs and its own choices in INDEX Decisions, as a new entry "The thirty-eighth review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-ninth review (pattern: `briefs/step-55-review-38.md`): PR #3, scope since `96cffad`, findings `FQ1, …` to `plans/reviews/step-55-review-39.md`, checking the spares' table in `proofs.md` against the text.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
