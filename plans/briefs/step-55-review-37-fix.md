# Brief: step 55, the thirty-seventh review's fix

Done: fixed at `96cffad`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-37-fix` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-seventh review of PR #3 is in: `plans/reviews/step-55-review-37.md` on origin/main (`b9553b4`). It found FO1 and FO2, both minor, none needing an owner choice; both concern the crossing case's spare. Fix both on `step-55-enum-proofs` (head `5046398`; `git checkout -B fix-review-37 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them (choice 330 and the FN1 bullet get a note).

- **FO1:** in R-0981 (both sentences), R-1270, R-1271's "Churn", T-0319's I4 and R-1288, the crossing case counts a transaction that took its xid at or before the alias xid ("at or before", "no newer than").
- **FO2:** in the same places, the crossing case counts a connection as changed not "at its first read" but once a transaction with an xid at or after that point has ended there, which on a busy server is at once, as spare (iii)'s start is worded; correct R-0981's reason to match.
- **Sweep:** every other statement of the spares' conditions and starts (spares (i) to (iii) and the crossing) in steps 14, 20 and 50 and `proofs.md`, for the same boundary or start error.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-sixth review's fix (2026-12-03)" and the entries before it back to "The thirty-third review's FK1 (2026-12-02)".

**The model:** check how the model's I4 classes a transaction holding the alias xid itself and a crossing whose first read is unchanged. If its classing differs from the fixed text, start from `plans/models/step-55/` on origin/main (don't edit that folder), fix it, run the affected settings, switches and breaks again, and show it, keeping the work on `wip/step-55-review-37-fix` under `plans/wip/step-55/` and reporting its commit (its README names the final head and the work commit); if it already matches, say why. Record the round in `proofs.md`.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs expected; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (190,848 bytes) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 352). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, never a `wip/...` branch.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, the sweep's results, changed IDs by step, the model, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed IDs and its own choices in INDEX Decisions, as a new entry "The thirty-seventh review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-eighth review (pattern: `briefs/step-55-review-37.md`): PR #3, scope since `5046398`, findings `FP1, …` to `plans/reviews/step-55-review-38.md`.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
