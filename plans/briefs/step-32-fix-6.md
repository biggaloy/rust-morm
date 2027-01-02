# Brief: step 32, fix 6 (focused check 6)

Started 2027-01-02 (background, Opus, high effort; fix 5's agent resumed in its own worktree). If its work isn't on `step-32-proof-files` after a restart, start a fresh agent (`isolation: worktree`) with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-32-check-6.md` and INDEX Decision "Step 32's focused check 6 (2027-01-02)" on origin/main. Work on `step-32-proof-files` (PR #41, head `4aa6bf83`; `git push origin HEAD:step-32-proof-files`, no force). Add no new IDs.

- **S32-57, the part that needs no decision:** a made-up row's columns of one type get different, ordered values where the constraints allow, so that `ends > starts` passes; and the refusal's message says what's true (every made-up row was refused, not every insert). Whether a trigger that raises its own error for every made-up row is named or refused on a table that took rows before is with the owner; build it so that the answer is a small change.
- **S32-58:** with a deferred check, one bad row doesn't count against the others.
- **S32-59:** `as before this migration` is said only for a row that the same cause refused before it.
- **S32-60:** the README and R-0593 claim only what the proof does, and list plainly the trigger faults it doesn't see. Where a fault can be seen with a few lines (a `BEFORE` trigger that returns `NULL` and drops every write; an update that really changes a value), name it in the printed output too.
- **S32-61:** the advice given fits the trigger's shape (row or statement, `UPDATE` alone or with `DELETE`), and a test follows it for each shape.
- **S32-62:** the time no longer grows with the square of the tables, or a line on stderr shows progress; say which, with times.
- **S32-63:** tests for both parts.

Prefer removing a claim or a special case over adding one: this part of the proof has grown over four rounds, and each round's additions brought the next one's findings. If a simpler rule would meet all of checks 4, 5 and 6, propose it in your report with what it gives up, without building it.

Add check 6's 41 new trigger shapes to the table-driven test. Questions 9 and 10 are still with the owner. The coordinator sends any answers that come.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. Build the owner's answers, then a check of only those lines and this fix's, by check 6's reviewer.
