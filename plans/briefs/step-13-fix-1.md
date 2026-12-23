# Brief: step 13, fix round 1 (review 1 and the owner's answers)

Done: head `168e64a`, CI green, no new IDs, one open question, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-13-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 13's PR #24 (`plans/reviews/step-13-review-1.md`) is in on origin/main. Read it, INDEX Decisions "Step 13 built", "Step 13's question", "Step 13's review 1" and "Step 13's review 1 choices" (2026-12-23), and `plans/backlog.md`'s S13-13. Work on `step-13-types` (head now `47677bb`; `git push origin HEAD:step-13-types`, no force). If step 06's PR #17 has merged into main by the time you start, or before you finish, merge `origin/main` in (never rebase), resolving the conflicts (about five files: `sql_type.rs`, morm's `Cargo.toml`, `lib.rs`, two `.stderr` files) by keeping both sides in full; regenerate `decisions_by_step.md` with its script.

Fix, each with tests that prove it (on real Postgres 15 to 18 where it touches the database):

- **`Param` (b):** `Param` in `contracts.md` encodes through `Fits<Self>`, so every type morm maps works as a free parameter in `sql_unchecked`, `set_local` and `emit_keyed` (`u8`, `u16`, `u32`, `u64`, `i8`, `i128`, `u128`, `NonZero*` among them). Mind S13-13: `str` and `[T]` need a `Fits<Self>`; `contracts.md` says every user `SqlType` needs one; fold `Own` into `Free` if that's cleaner. Keep `budget.py` passing.
- **S13-1:** chrono `NaiveTime` (and any chrono time type that wraps) is decoded by morm, and `24:00:00` is refused with the field named, as the `time` feature's `Time` does.
- **S13-2:** a date past chrono's range, `infinity` on a date, and a `Range<T>` bound its `T` can't hold give morm's own error naming the field (`Error::Decimal` for a `Range<Decimal>` bound), not a bare `Error::Postgres`. Fix choice 5's text in the PR body.
- **S13-3:** `Decimal` on a `numeric` with a negative scale is a compile error with a clear message (R-0425, R-0771).
- **S13-4 (a):** "a type morm doesn't know" means a type that isn't a Postgres built-in (a user enum, a domain, an extension type). A built-in morm doesn't map is refused at compile time, naming the field, its type and the `sql`, except a list of built-ins proven (on 15 to 18) to error on bad text input rather than cut or round; the list and its proof go in the step's text. `"char"`, `name`, `money`, `interval` and `timetz` with `String` are refused unless proven otherwise. A malformed `sql` (e.g. `"text not null"`) is refused at compile time. Change the step's text (R-1208 or wherever choice 1's meaning lives) to say this.
- **S13-5 (a):** R-0186's text lists `Box<str>` and the `time` crate's types among the types with a default column; code unchanged for them. A `Cow<'static, str>` field gets a clear error naming the field (or works, if that's simple and the plan allows it).
- **S13-6:** the `time` feature's types run against Postgres in CI, with `Range` support where the plan maps one; the read matrix adds `24:00:00`, `date`'s upper end, `infinity` and NULL cells; CI's feature step covers every combination that changes code paths (or the feature-combination job is shown to test, not only build, them).
- **S13-7:** a test proves R-0423's "no heap use" when decoding `Decimal`.
- **S13-8:** `bytea` writes at the driver's speed (no byte-by-byte copy); a test or benchmark shows it.
- **S13-9:** `Numeric` holds every value Postgres's `numeric` holds; the compile-time default check refuses any default `Numeric` can't hold, so `Default` never panics.
- **S13-10 (a):** R-1214's text lists the extra conversions (`Decimal` into a `Numeric` field, a `NonZero*` into its base type's field, the string types into `Box<str>` and `Cow<str>` fields), with a test for each.
- **S13-11:** the README's "Numbers and times" section appears once.

Step text changes go in the step file and `manifest.json` (`text` and `block`). New IDs, if any, start at R-1305 and T-0339. Loud README notices for anything that refuses or limits, and a "use this when" line for every opt-in call.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 13 isn't one the owner approves).
