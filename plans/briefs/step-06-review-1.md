# Brief: step 06, review 1 (deep)

Done: `reviews/step-06-review-1.md` at `e42bc31`, S6-1 to S6-9 block, S6-10 nit, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-06-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 06 (bases, indexes and constraint names), PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `ff380ff`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-06-bases-indexes`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 06's Reads list names), step 06's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 06 built (2026-12-17)", "S5-23 choice (2026-12-17)" and the step 04 and 05 entries the step relies on, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **S5-23, fixed first as its own commit (`6f09d3d`):** every spelling of `Option<T>`, through any alias, is nullable, and the `not_null`, `pk` and `identity` rules see through an alias; a `None` through an alias inserts and reads back on a real server.
- **Requirement by requirement** for step 06's IDs: built as written, with tests that prove it, on real servers: name fitting (63 bytes, never splitting a character, the hashed form) for every generated name, including steps 05's and 09's CHECK names, and the clash detection that closes S5-19 and step 06's part of S9-7; bases (nested, across crates, the built-ins); every index option and shortcut; unique keys and duplicates; typed foreign keys; checks, storage, extensions, schema and comments; upsert keys. Postgres must accept every statement the metadata produces and keep every name as written, and every compile error must match something Postgres really refuses.
- **Changes to step 04 and 05 code** (`model_core` edits, `FieldIr::emit_ty`, `Kind::Base`) leave their behaviour and tests whole.
- **The agent's own choices 1 to 15** are sound and don't contradict the plan, `contracts.md` or a decision (the UUIDv7 made in the app and the `uuid` features it turns on; foreign-key type equality; a one-column primary key as a unique key; an explicit index name as the whole name); anything left for a later step is named in that step's text.
- **R-0328's text** still names only the `_range` and `_shape` CHECKs while the code fits every generated name: say whether the plan text needs to change.
- **New dependencies or features** are justified and allowed.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 is at 99%), `decisions_by_step.py`; CI green on the head; the PR body accurate; whether the PR merges cleanly with origin/main (step 09's PR #16 is in review beside it and touches the same `model_core` helpers).

One question is with the owner (a composite primary key has no upsert-key entry); don't decide it, but note anything that bears on it. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly.

Read-only on the PR branch. The only output is `plans/reviews/step-06-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S6-1, S6-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #17 is ready apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answer (merging main in first if needed, keeping `budget.py` passing); then review 2 (a check), review 3 only if needed; then the coordinator merges (step 06 isn't one the owner approves).
