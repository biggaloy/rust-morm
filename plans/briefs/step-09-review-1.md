# Brief: step 09, review 1 (deep)

Done: `reviews/step-09-review-1.md` at `3a79066`, S9-1 to S9-7 block, S9-8 and S9-9 nits, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-09-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 09 (declarative rules and `clean`), PR #16 (repo `biggaloy/rust-morm`, branch `step-09-validation`, head `4b206eb`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-09-validation`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 09's Reads list names), step 09's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 09 built (2026-12-17)" and the step 04 and 05 entries the step relies on, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 09's IDs: built as written, with tests that prove it, on real servers: every rule (`min`, `max`, `len`, `choices`) at and past its boundary (multi-byte text, NaN, float edges, `Option` and `OrDefault`), `clean` and `blocking`, and `db_check`'s CHECKs refusing in Postgres exactly what the app refuses. A rule must never pass a value it should refuse, refuse one it should pass, or let the app and the database disagree.
- **Changes to step 04 and 05 code** (`ColDef` keeping its `#[col]` arguments, helpers made `pub(crate)`) leave their behaviour and tests whole.
- **The agent's own choices 1 to 12** are sound and don't contradict the plan, `contracts.md` or a decision; anything left for a later step (06, 13, 24) is named in that step's text or in `contracts.md`.
- **Generated code** has no cost for fields without rules and no dynamic dispatch, as the step requires.
- **Loud README notices and "use this when" lines** (the seven keys).
- **Checks:** `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; the PR body accurate.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers on the open question (merging main in first if needed, keeping `budget.py` passing); then review 2 (a check), review 3 only if needed; then the coordinator merges (step 09 isn't one the owner approves).
