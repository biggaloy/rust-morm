# Brief: build the cached types fix (S15-36)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `fix-cached-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Build the design in `plans/reviews/cached-types-design.md` on a new branch `fix-cached-types`, started from `origin/step-15-reads` (PR #40, about to merge with a merge commit; if it has merged, start from `origin/main`). Open a PR against `main`; no force, never merge. Read the design, INDEX Decisions "Cached reads that decode by an old type, design (2027-01-02)" and "Owner answers (2027-01-02)", and the step 14 and 15 texts they name, all on origin/main. The prototype is on `wip/cached-types-design` (`wip-notes/proto6-onto-b834826c.patch`): use what's good in it, on `wire.rs`'s own tracking rather than a second tracker.

The owner chose (a) for A to E:
- **A:** every cached run behind a pooler describes its own result in the same round trip and is decoded by that answer.
- **B:** a result with a type the connection has never met is kept aside, up to 16 MB, while the type is looked up, then read; over that, `SchemaChanged` once, and the README says loudly that a write may already have taken effect.
- **C:** `FETCH` and SQL `EXECUTE` are never cached, on direct connections too.
- **D:** PR #40's remaining `SchemaMismatch` race uses the same keep-aside. This wasn't prototyped: if it can't be done soundly, stop on it and report.
- **E:** its own PR, before step 16.

Also add R-1316's line for joined queries in step 20 (the owner's answer): behind a pooler, with the caches on or off, they wait for an unnamed run and overlap otherwise, with T-0351 in step.

Tests on Postgres 15 to 18 through real PgBouncers (1.20.1, 1.26.1, prepared statements kept and not) and direct, that fail without the fix: type changes of each kind, `SELECT *` with columns moved and types unchanged, `RETURNING`, streams, raw SQL, functions and `CALL`, `FETCH` and `EXECUTE`, an enum swap, a result over 16 MB, TLS, messages split at any byte, calls dropped midway; and a stress run with constant schema changes: no wrong value, every insert run exactly once. Measure the cost of a one-row read and a 10,000-row read beside `step-15-reads` and plain tokio-postgres; anything clearly above the design's figures is a finding to report.

You hold the next free IDs, R-1317 and T-0353; no other agent adds any. Text changes go in the step files and `manifest.json` (`text` and `block`), with `contracts.md` where it applies. Step 14 has about 40 tokens to spare with PR #49 merged: put new text in step 15 where it belongs, or shorten without losing a rule; keep `budget.py` passing. Delete `wip/cached-types-design` only after the PR's review passes (the coordinator does it).

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 1, deep, by a fresh reviewer, then fixes and a focused check; merge, then step 16.
