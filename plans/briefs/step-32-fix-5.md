# Brief: step 32, fix 5 (focused check 5)

Started 2027-01-02 (background, Opus, high effort; the fix 4 agent resumed in its own worktree). If its work isn't on `step-32-proof-files` after a restart, start a fresh agent (`isolation: worktree`) with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-32-check-5.md` and INDEX Decisions "Owner answers (2027-01-01)" and "Step 32's focused check 5 (2027-01-02)" on origin/main. Work on `step-32-proof-files` (PR #41, head `e2c60c72`; `git push origin HEAD:step-32-proof-files`, no force). Add no new IDs; if you need one, stop at a clean commit and report it.

Fix all of these together, with one clear rule for triggers and made-up rows written in R-0593, the README and the code, rather than a patch for each case. The rule: **a made-up row that doesn't go in is left out and named, whatever refused it (a constraint the migration adds, or a trigger's own error); the proof fails only when a trigger the rows reach makes writes fail for every row of a table that took rows before, or when a row fails that went in before the up and no new constraint or trigger error explains it.** If the cases below show that the rule as worded is wrong, say so and use the nearest one that fits them all.

- **S32-50:** working triggers pass: an `AFTER INSERT` trigger that raises for a bad row, one that reads a row of a table written later, one the chain already had, with an unrelated migration.
- **S32-51:** following the refusal's advice works, tested by following it.
- **S32-52:** a new constraint on a value the chain's trigger works out (a unique `slug` from `lower(name)`) is written, the refused rows left out and named; refused only when no row passes. This replaces choice 56.
- **S32-53:** deferred constraints and deferred triggers are forced before the proof decides (`SET CONSTRAINTS ALL IMMEDIATE`, or a real commit on scratch), so a fault that shows only at `COMMIT` is found.
- **S32-54:** a scratch role that may not turn a trigger off still gets its migration, or a message that says what's missing and the way on.
- **S32-55, S32-56:** correct question 10's facts in the PR body (types too), and add the missing test.

Keep check 4's trigger faults refused. Put every trigger case from checks 4 and 5 into one table-driven test on Postgres 15 to 18, with what's expected of each, so that the next change can't trade one for another.

Questions 9 and 10 are still with the owner ((a) recommended for both). The coordinator sends the answers if they come; if they haven't when everything else is done, report with them open.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. A check of only those lines by the check 5 reviewer; nothing blocking, and questions 9 and 10 built: merge PR #41 and start step 33.
