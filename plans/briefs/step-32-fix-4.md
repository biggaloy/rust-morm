# Brief: step 32, fix 4 (focused check 4)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-32-proof-files` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-32-check-4.md` and INDEX Decisions "Owner answers (2027-01-01)" and "Step 32's focused check 4" on origin/main. Work on `step-32-proof-files` (PR #41, head `67b72981`; `git push origin HEAD:step-32-proof-files`, no force). Add no new IDs; if you need one, stop at a clean commit and report it.

Fix, each with tests on real Postgres 15 to 18 that fail on the old code:

- **S32-42, the trigger half:** an `INSERT` (or `INSERT OR UPDATE`) trigger that breaks a constraint the migration adds fails the proof, as an `UPDATE` one does: a row is left out only when the constraint refuses the row itself, not what a trigger made of it. R-0593, the README and the PR body then say what is true. Correct the `NOT PROVEN:` advice.
- **S32-42, the backfill half:** the owner hasn't chosen yet, (a) refuse when no row of a table is left and what refuses them reads a column the up adds or writes (recommended), (b) keep as built with a clear notice. Build the rest first; the coordinator sends the answer. If it hasn't come when everything else is done, report with this left open.
- **S32-43:** the objects a migration records and the live read (R-0600, step 33, and `manifest.json`) leave out what every database has of its own or an administrator changes, as the review recommends, so a first migration runs on a database with `public` locked down, changed or missing, and without `plpgsql`.
- **S32-44:** when the down fails on a constraint that isn't the dropped column's, the message names the real cause and the way that works (two migrations, the key first), and blames no other column.
- **Nits S32-45 to S32-49:** fix them all, S32-46's printed effect and reason included; for S32-48, at least say what the run is doing while it works, and make it faster if that's small. The older `cargo doc` failure at `lint.rs:162` too.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 32 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check on the lines it touched; nothing blocking: merge PR #41 and start step 33.
