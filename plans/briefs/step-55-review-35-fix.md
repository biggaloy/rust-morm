# Brief: step 55, the thirty-fifth review's fix

Done: fixed at `52e0319`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-fifth review of PR #3 is in: `plans/reviews/step-55-review-35.md` on origin/main (`491d340`). It found FM1 and FM2, both minor wording, none needing an owner choice. Fix both on `step-55-enum-proofs` (head `5ccf08c`; `git checkout -B fix-review-35 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them.

- **FM1:** R-1288's sentence on spare (i) says "at its next stale-session error, stale statement inside a transaction or read at a transaction's end"; sweep every other sentence on the spares (R-0981, R-1270, R-1271, T-0319, R-1288) for the same missing row B2.
- **FM2:** `proofs.md`'s FL2 sweep sentence quotes R-1292 and R-1294 as they read ("the notice beside `read_only`"); check the round's other quotations of the text in `proofs.md` and the PR body against the text.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-fourth review's fix (2026-12-03)".

**The model:** neither finding should change what the model checks; if one does, start from `plans/models/step-55/` on origin/main (don't edit that folder), keep the work on `wip/step-55-review-35-fix` under `plans/wip/step-55/`, and report its commit; otherwise say why not. Record the round in `proofs.md`.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs expected; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (178,405 bytes) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 344). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, never a `wip/...` branch.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, changed IDs by step, the model, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed IDs and its own choices in INDEX Decisions, as a new entry "The thirty-fifth review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-sixth review (pattern: `briefs/step-55-review-35.md`): PR #3, scope since `5ccf08c`, findings `FN1, …` to `plans/reviews/step-55-review-36.md`, confirming nothing since `9066409` regressed.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
