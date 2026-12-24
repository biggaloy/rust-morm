# Brief: step 56, fix round 1 (review 1 and the owner's answers)

Done: head `54c447f`, CI green, new R-1308 and T-0343, two questions, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-56-enum-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 56's PR #33 (`plans/reviews/step-56-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 56 built", "Step 56's questions", "Step 56's review 1" and "Step 56's review 1 choices" (2026-12-24). Work on `step-56-enum-types` (head now `5abb9d8`; `git push origin HEAD:step-56-enum-types`, no force). First merge `origin/main` in (never rebase): it conflicts in `crates/morm-macros/src/lib.rs` where step 08's Groups paragraph and your derives were both inserted into `#[model]`'s doc comment; resolve it as S56-4 below says. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Fix, each with tests that prove it on real Postgres 15 to 18 where it touches the database:

- **Question 1 (a):** a `PgDomain` over a base morm doesn't map (e.g. `citext`) is read through `::text` (and `::text[]` for a list) when its inner type has a text form, so no OID lookup happens; otherwise a compile error naming the base.
- **Question 2:** the `time` crate's types (and chrono's under its feature) are allowed inside a `PgComposite`, parsing Postgres's ISO text output exactly (time zones, fractional seconds, `infinity` refused loudly as elsewhere), with round-trip tests.
- **S56-1:** writing the `unknown` variant through a real connection returns `Error::Validation`: map the error through `pg_error` on the statement path (`hold.rs`'s `failed` and the pool path); test through `Conn::run` and `held.run`. Note in `contracts.md`, briefly, that every later statement path maps errors this way; keep `budget.py` passing (step 41 at 179,964 of 180,000 reads contracts by section: put the note in a section step 41 skips, or keep it within its spare tokens).
- **S56-2 (compile error):** a `Vec<u8>` (or any byte list) field inside a `PgComposite` is a compile error with a clear message; drop `u8` from the composite text-value set.
- **S56-3:** a list of a `PgDomain` over another `PgDomain` reads through the inner type's list form (`READ_AS_LIST`, else `CAST_LIST`), never the inner domain's array OID; tests nesting two and three domains.
- **S56-4:** the four derives' docs move out of `#[model]`'s doc comment to their own items, and `#[model]` gets its full docs back (including step 08's Groups paragraph).
- **S56-5:** the README notice for `#[pg_enum(unknown)]` / `#[text_enum(unknown)]` says that serializing the fallback variant fails, so a row read through it can't be returned as JSON as is.

New IDs, if any, start at R-1308 and T-0343 (step 29, beside you, adds none). Step text changes in the step files and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 9. Before reporting: `check_coverage.py --step 56 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, the merge resolution, how each finding was fixed, changed and new IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 56 isn't one the owner approves).
