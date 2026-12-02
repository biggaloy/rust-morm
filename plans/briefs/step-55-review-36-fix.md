# Brief: step 55, the thirty-sixth review's fix

Done: fixed at `5046398`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-sixth review of PR #3 is in: `plans/reviews/step-55-review-36.md` on origin/main (`c85f4f2`). It found FN1 to FN3, all minor, all in R-1288's loud notice (step 50), none needing an owner choice. Fix all three on `step-55-enum-proofs` (head `52e0319`; `git checkout -B fix-review-36 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them.

- **FN1:** R-1288's crossing clause says a transaction that took its transaction id before that point, as R-0981 and R-1271 say; correct `proofs.md`'s record of choice 330 with a note.
- **FN2:** R-1288's spare (i) sentence qualifies the stale statement inside a transaction as spare (ii)'s sentence does (row B2's `XX000`, not row B1's `0A000`); note it in `proofs.md` and the PR body.
- **FN3:** R-1288's per-connection cost reads "three words and one bit", as R-1270 and R-1271 count.

Then sweep R-1288 as a whole, and every other README notice touched since `9066409` (R-1249, R-1250, R-1268, R-1292, R-1294), against R-0981, R-1270 and R-1271 for any other condition, qualifier or cost that differs; fix what you find and list it.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-fifth review's fix (2026-12-03)" and the entries before it back to "The thirty-third review's FK1 (2026-12-02)".

**The model:** these findings should not change what the model checks; if one does, start from `plans/models/step-55/` on origin/main (don't edit that folder), keep the work on `wip/step-55-review-36-fix` under `plans/wip/step-55/`, and report its commit; otherwise say why not. Record the round in `proofs.md`.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs expected; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (183,247 bytes) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 347). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, never a `wip/...` branch.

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

1. Record its changed IDs and its own choices in INDEX Decisions, as a new entry "The thirty-sixth review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-seventh review (pattern: `briefs/step-55-review-36.md`): PR #3, scope since `52e0319`, findings `FO1, …` to `plans/reviews/step-55-review-37.md`.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
