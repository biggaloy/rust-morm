# Brief: step 29, fix round 1 (review 1 and the owner's answers)

Done: head `06031b8`, CI green, R-0595, R-1064, R-1174 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-29-schema-ir` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 29's PR #32 (`plans/reviews/step-29-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 29 built", "Step 29's review 1" and "Step 29's review 1 choices" (2026-12-24). Work on `step-29-schema-ir` (head now `7515bfa`; `git push origin HEAD:step-29-schema-ir`, no force). If step 56's PR #33 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Fix, each with tests on real Postgres 15 to 18:

- **S29-5 (a):** the chain replay takes each migration's steps and runs a no-transaction step (e.g. `CREATE INDEX CONCURRENTLY`) on its own; step 32's text says it reads `morm-migrations/` and replays the chain through this.
- **S29-6 (a):** the IR records whether a column's NOT NULL is validated, so `NOT NULL ... NOT VALID` on Postgres 18 never reads equal to a validated one (15 to 17 behaviour stays right).
- **S29-12:** step 32's text says `makemigrations` computes `meta.json`'s `schema_before` and `schema_after` from the reader's IR as step 33 describes fingerprints; adjust the Reads lists (`check_step_refs.py` must pass).
- **S29-1:** an `E'..'` string continued over a newline by `'..'` is read as one escape string (and the same for every continuation rule Postgres's lexer has); the review's default is refused.
- **S29-2:** the reader reads the owner's ACL entries, so `REVOKE ... FROM PUBLIC` on a function or type never reads equal to the default ACL (revisit choice 3 accordingly).
- **S29-3:** a grant's object keeps its names quoted and separate, so `a."b.c"` and `"a.b".c` never read equal; tests with quoted and odd names across the reader.
- **S29-4:** `ScratchDb` drops its database on `Drop` (and on cancel or panic), with a test that cancels `chain_schema` and checks nothing is left.
- **S29-7:** the schema filter doesn't depend on `standard_conforming_strings` (no `LIKE` with backslashes, or an E-string); test with it off.
- **S29-8:** a test that a held key under another name (`p3_other`, `p5_pkey1`) doesn't match a declared `pk`.
- **S29-9:** fix the T-0298 tag.
- **S29-13:** step 39's text (R-1064) says it reads the live table's column order from `pg_attribute`, since the IR doesn't hold it.
- **Nits S29-10, S29-11 (cheap):** correct the PR body; add the missing "use this when" lines.

Add no new IDs (step 56, beside you, holds the next free range); write into existing requirements. If a new ID is unavoidable, stop at a clean commit and report it. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at 179,964 of 180,000).

Keep the PR body short: a section for this round, your own choices continuing from 8. Before reporting: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 29 isn't one the owner approves).
