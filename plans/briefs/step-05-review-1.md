# Brief: step 05, review 1 (deep)

Done: `reviews/step-05-review-1.md` at `1143d69`, S4-1 to S4-9 block, S4-10 nit, 2026-12-16. Done: `reviews/step-05-review-1.md` at `43c3505`, S5-1 to S5-9 block, S5-10 and S5-11 nits, 2026-12-16. Started 2026-12-16 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-05-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 05 (type inference and decoding), PR #14 (repo `biggaloy/rust-morm`, branch `step-05-model-types`, head `598753a`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-05-model-types`). Read `rules.md` (including "Independent review"), `contracts.md`, step 05's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 05 built (2026-12-16)" and the step 04 entries the step relies on (S4-4 especially), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 05's IDs: built as written, with tests that prove it; every inferred type, range CHECK, widening rule and decoder, on real servers (a value the column holds that the field can't must never decode silently wrong).
- **The agent's own choices 1 to 13** are sound and don't contradict the plan, `contracts.md` or a decision; anything left for a later step is named in that step's text or in `contracts.md`.
- **New dependencies** are justified and allowed.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`; `decisions_by_step.py` with origin/main's `INDEX.md` (the branch predates main's latest; gaps outside step 05 aren't this PR's); CI green on the head; the PR body accurate.

Four questions are with the owner (CHECK names over 63 bytes; element CHECKs on integer lists; Postgres for the benchmark; how a `u8` list binds); don't decide them, but note anything that bears on them. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly.

Read-only on the PR branch. The only output is `plans/reviews/step-05-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S5-1, S5-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #14 is ready apart from the open questions.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers on the four questions; then review 2 (a check), review 3 only if needed; then the coordinator merges (step 05 isn't one the owner approves).
