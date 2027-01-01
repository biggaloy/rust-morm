# Brief: step 15, fix 3 (check 3 and the owner's answer)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-15-reads` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-15-check-3.md` (S15-19's corrected text included) and INDEX Decisions "Step 15's focused check 3" and "Owner answers (2027-01-01)" on origin/main. Work on `step-15-reads` (PR #40, head `ffb7e93`; `git push origin HEAD:step-15-reads`, no force). You hold the next free IDs, R-1316 and T-0350; no other agent adds any. Take `origin/main` in first (merge, never rebase).

Fix, each with tests on real Postgres 15 to 18 that fail on the old code, and through both PgBouncers where the path depends on a pooler:

- **S15-19 (owner: (a), split by mode):** every unnamed run prepares the text through the driver and then runs that same prepared statement, straight to Postgres and behind a pooler with the caches on, the retry after a type change included. An ordinary cached read pays nothing. With the caches off: raw SQL is prepared and run inside one transaction, so its lock makes an `ALTER` wait; a model read isn't described: morm detects the driver's own type lookup, returns a clear error and closes the connection, at no round trip, with TLS and without. Prove the TLS detection early; if it can't be made sound, stop at a clean commit and report it with options, as the owner was told. The error names the column or type where it can, and the way on. Tests: a column changed to `citext` and to an enum, cached and first use; an expression column over `citext`; a type made again; under and over 200 rows; every mode.
- **S15-20:** no by-name lookup can fail a read: a role with no `USAGE` on the type's schema, and a renamed type, read as before, `count`, `exists` and `filter_cols` included.
- **S15-21:** `FETCH`, `EXECUTE` and a statement after a nested comment.
- **S15-22:** the README and the step text state the true cost in every mode, the caches-off one loudly.
- **S15-23:** the real error and position are kept, inside a transaction too.
- **S15-24 to S15-27:** fix them all, step 20's `Route::Direct` line and its test obligation included (S15-26).
- **The C2 panic:** PR #40's `Hand::has_slot` fixes it; add the deterministic test from `origin/wip/pooler-c2-panic` (`5f21c3a7`), taking the test only, not its older helper copies (PRs #47 and #48 change those).

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing. Another agent is changing how `exec.rs` gives back the momentary extra (branch `fix-connection-bound`): leave that alone, and say where the two would conflict.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX; delete `wip/pooler-c2-panic`.
2. A focused check; nothing blocking: the coordinator merges PR #40, marks step 15 done, and starts step 16.
