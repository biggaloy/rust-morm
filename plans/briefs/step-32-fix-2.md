# Brief: step 32, fix round 2 (review 2)

Started 2026-12-31 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-32-proof-files` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-32-review-2.md` and INDEX Decisions from "Step 32's review 1 choices" to "Step 32's review 2" on origin/main. Work on `step-32-proof-files` (PR #41, head `7e08324`; `git push origin HEAD:step-32-proof-files`, no force). Step 15 holds the next free IDs: add none; if you need one, stop at a clean commit and report it. When step 15's PR #40 merges, take `origin/main` in (merge, never rebase).

Fix each as the review recommends, with tests on real Postgres 15 to 18 that fail on the old code:

- **S32-21:** the down restores everything a dropped table or column had, or names what it can't and refuses; nothing is lost silently. Work from the catalog's own list of table, column, rule and sequence properties, not only the cases the review names.
- **S32-22:** a hand-written migration's data effect can't be recorded as safe when rows or values are lost, up or down, the enum type swap included; when it can't be told, record the unsafe answer.
- **S32-23:** `rebase-chain` killed at any point is finished by the next run, tested at each point, folder removal included.
- **S32-24:** R-0600's text (step 33, and `manifest.json`): the read before a migration uses the parent migration's `objects`.
- **S32-25:** `mgr lint --url` judges sizes on a table or column renamed by `was`.
- **S32-26:** the `min_postgres` table covers what the review lists and the rest found by going through the 16, 17 and 18 release notes again; the README's list of what can't be told is complete or says plainly that it isn't.
- **Nits S32-27 to S32-32:** fix the cheap ones (at least S32-27, S32-29, S32-31, S32-32); say which you left and why.

Question 7 (an enum's added label refused until step 51) is still with the owner: leave the refusal as it is.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing. Keep the PR body short: a section for this round, your own choices continuing from 40, and a true CI line. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

Keep the PR body ending with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX; nits left go to `plans/backlog.md`.
2. Review 3, the last full review; then the coordinator merges, or anything still open goes to the owner.
