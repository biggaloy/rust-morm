# Brief: step 55, the thirty-ninth review's fix

Done: fixed at `6d9f95c`, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The thirty-ninth review of PR #3 is in: `plans/reviews/step-55-review-39.md` on origin/main (`2447172`). It found FQ1 and FQ2, both minor, both in the records (`proofs.md` and the PR body), none needing an owner choice; the step text has no finding. Fix both on `step-55-enum-proofs` (head `ecc3553`; `git checkout -B fix-review-39 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force). No requirement text, manifest entry or model should change; if you find one must, say why.

- **FQ1:** the spares' table claims every statement. Make the claim exact and true: the table covers every statement in the step text (steps 14, 20, 41, 50, 59), which is the source of truth, and every record in `proofs.md` and the PR body that states a rule, condition, start, stop or bound of a spare; say plainly in its heading what it covers. Then add a row for each such record the review lists that isn't there (FL1, FM1, FN2, FO1, FO2, the FO sweep, the xid horizon round's "Checks" and "The scripts", FK2's prepared probe, choices 320, 323, 331, 335, 338, 339, 342, 352 to 355, 361, 362), and every other one you find. Add the FP1 note to `proofs.md`'s FN-sweep R-1294 record and the PR body's FN-sweep R-1294 bullet, and a note of its own to the PR body's FL2 sweep.
- **FQ2:** in the four rows the review names, move each bound to "Bound" and fill "Applies to" from the text; T-0311's row names the no-row case as a change caused by a write, not spare (iii).

After that, check the table once more yourself, row against text, and say in the report how many rows it has and that each was checked.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-eighth review's fix (2026-12-03)".

Record the round in `proofs.md`. Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs; no INDEX Decisions edits. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (213,252 bytes; if your edits would take it past about 240,000, first move older round sections word for word to `plans/reviews/step-55-pr-history.md` on `main`) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 366). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, the table's row count and check, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its own choices in INDEX Decisions, as a new entry "The thirty-ninth review's fix (2026-12-0x)". Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the fortieth review (pattern: `briefs/step-55-review-39.md`): PR #3, scope since `ecc3553`, findings `FR1, …` to `plans/reviews/step-55-review-40.md`.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
