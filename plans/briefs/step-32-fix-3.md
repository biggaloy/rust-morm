# Brief: step 32, fix round 3 (review 3 and the owner's answers)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-32-proof-files` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-32-review-3.md` and INDEX Decisions "Step 32's review 3" and "Owner answers (2027-01-01)" on origin/main. Work on `step-32-proof-files` (PR #41, head `5c199f64`; `git push origin HEAD:step-32-proof-files`, no force). Add no new IDs (step 15 holds them); if you need one, stop at a clean commit and report it. Take `origin/main` in first (merge, never rebase).

Fix, each with tests on real Postgres 15 to 18 that fail on the old code:

- **S32-33:** a table or column name is never read as a function call (`REFERENCES "timezone" ("id")`), for every name in the table.
- **S32-34:** a dropped and recreated schema's place in `FOR TABLES IN SCHEMA` publications, and changed rights on an extension's objects, are restored or refused by name, never lost silently.
- **S32-35:** R-0600's text (step 33, and `manifest.json`) works for a chain's first migration.
- **S32-36 and question 8 (owner: (a)):** a made-up row that a constraint the migration adds refuses is left out, in the proof's fill and its update, `NOT VALID` included, so a broken trigger on the other rows still shows. A table that loses a required column gets no rows until step 38's `down_fill`; say so in step 38's text if it must undo it. A loud README notice says which rows are left out and what is then not proven, and the run tells the developer when rows were left out.
- **Question 7 (owner: (a)):** the refusal of an added enum label stays until step 51; record it as answered in the PR body.
- **S32-37:** each way the review names of hiding a loss.
- **Nits S32-38 to S32-41:** fix them all, or say which you left and why.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX; nits left go to `plans/backlog.md`.
2. A focused check (no further full review); nothing blocking: the coordinator merges PR #41 and starts step 33.
