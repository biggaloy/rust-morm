# Brief: step 30, focused fix 3 (fix 2's questions)

Done: head `2fbd0e0`, CI green, IDs changed in steps 30, 32, 33, 34, one question, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-30-schema-diff` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 30's focused fix 2" and "Step 30's fix 2 questions" (2026-12-25) on origin/main. Work on `step-30-schema-diff` (PR #34, head now `0465872`; `git push origin HEAD:step-30-schema-diff`, no force). If step 14's PR #35 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. This is a focused fix.

- **Q2 (a):** `migrate` reads `drop_identity`'s next value on the live database inside the up's transaction (through `Op::stored_value()`) and records it in step 33's ledger, and `rollback`'s down reads it from there (through `Op::with_stored_value()`), so no deleted key is reused on the live database; `drop_identity` then declares `none` (unless something else is still lost; say what). Step 30 makes the op side fit that (a value read on the database the op runs on). Change steps 32, 33 and 34's text (what `makemigrations` stores, if anything; what `migrate` records in the ledger; what `rollback` reads), each with its test obligation in an existing T- obligation's text. Correct R-1132 and T-0274.
- **Q3 (a):** R-1132's restart rule, R-1199's and the stored-value rule compare in the identity's increment direction (lowest instead of highest for a negative increment, `least` instead of `greatest`), with tests on Postgres 15 to 18 for a descending identity in all three.
- **Nit (cheap):** fix the ambiguous intra-doc links `cargo doc -D warnings` reports in `lib.rs`, `diff.rs` and `ops.rs`.

No new IDs (step 14 holds the range). Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at 179,253 of 180,000: check which of these steps' parts it reads, and keep any addition there very short).

Keep the PR body short: a section for this round, your own choices continuing from 25, and mark the questions answered. Before reporting: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of fix rounds 1 to 3), review 3 only if needed; then the coordinator merges.
