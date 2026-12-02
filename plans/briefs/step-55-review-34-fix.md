# Brief: step 55, the thirty-fourth review's fix

Done: fixed at `5ccf08c`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` (commit and push any uncommitted work to a `wip/step-55-review-34-fix` branch), then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-fourth review of PR #3 is in: `plans/reviews/step-55-review-34.md` on origin/main (`42fc6f3`). It found FL1 to FL3, all minor, none needing an owner choice. Fix all three on `step-55-enum-proofs` (head `7743813`; `git checkout -B fix-review-34 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally, and correct `proofs.md` and the choices that record them.

- **FL1:** R-1288's loud notice gives spare (iii)'s start as the procedure has it: a transaction with an xid at or above the horizon has ended there; and says what happens when no transaction runs at the open. Check R-0981, R-1270 and R-1271 say it alike.
- **FL2:** the bounds for spares (ii) and (iii) in R-0981, R-1271's "Churn" and `proofs.md`'s cost sentence add row B2's `XX000` term, bounded by stale statements, as the simulation already counts it; sweep every other bound on spares or replacements for a row that runs the old-connection test and isn't counted.
- **FL3:** T-0319's second new fixed sequence says the xid burnt at 0.07 s has its end replayed on both servers at once, so its claim and choice 332's purpose hold; check the model's script does the same, and the other fixed sequences for the same unstated replay timing.

**The PR body comes first:** it is at 235,618 bytes, near GitHub's 262,144 limit. Before anything else, move the oldest remaining round sections, word for word, to the end of `plans/reviews/step-55-pr-history.md` on `main`, as earlier rounds did, so the body is under about 200,000 bytes, and push that to `main`.

Read first: `plans/plan-approved/rules.md`, `contracts.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-third review's fix (2026-12-03)" and the entries before it back to "The thirty-second review's FJ2 (2026-12-02)".

**The model:** start from `plans/models/step-55/` on origin/main; don't edit that folder. If any finding changes what the model checks (FL3's script timing, FL2's bound if a check states it), put it in, run the affected settings, switches and breaks again, and show it; if none does, say why. Record the round in `proofs.md`. Keep model work on `wip/step-55-review-34-fix` under `plans/wip/step-55/`, never on `step-55-enum-proofs`, and report its commit; its README names the final head and the work commit, never the wip branch.

Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. New IDs from R-1295 and T-0330 if needed; no INDEX Decisions edits; keep `manifest.json` and `coverage.md` in step. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 337). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`, where the coordinator puts it, never a `wip/...` branch.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, changed and new IDs by step, what the model showed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its changed and new IDs and its own choices in INDEX Decisions, as a new entry "The thirty-fourth review's fix (2026-12-0x)". Copy any model to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the thirty-fifth review (pattern: `briefs/step-55-review-34.md`): PR #3, scope since `7743813`, findings `FM1, …` to `plans/reviews/step-55-review-35.md`, confirming nothing since `9066409` regressed.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
