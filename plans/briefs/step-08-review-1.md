# Brief: step 08, review 1 (deep)

Done: `reviews/step-08-review-1.md` at `b28b6e8`, S8-1 to S8-7 block, three nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-08-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 08 (group declarations and masks), PR #31 (repo `biggaloy/rust-morm`, branch `step-08-groups`, head `0aa01ff`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-08-groups`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 08's Reads list names), step 08's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 08 built (2026-12-24)" and "Step 08's questions (2026-12-24)", and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 08's IDs: built as written, with tests that prove it on real servers. Above all: a mask never grants a field a group doesn't cover (bit numbering, `sudo` at bit 0, word boundaries at 64 and beyond, the AND across words, a scoped mask can't be used on another model, global and scoped bits can't be confused); an unknown or misspelt group name is always a compile error or a refused run-time name, never silently ignored; a group view never shows a field outside its groups.
- **Changes to earlier steps' code** (step 04's mask types, step 07's views taking `groups`, step 06's `flatten` accepting `groups` and `sudo`, the changed step 07 trybuild case) keep those steps' requirements and tests whole.
- **The agent's own choices 1 to 10** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 9 (the new `Mask` methods, `UnknownGroup` and the hidden per-model group table not in `contracts.md`, though step 26 will read the table): say what `contracts.md` must record for later steps.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 08 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 is within about 50 tokens of its cap), `decisions_by_step.py`; CI green on the head (both runs); the PR body accurate; whether the PR merges cleanly with origin/main (step 28's PR #29 is about to merge beside it).

The owner has answered the PR's two open questions (1 (a): a model with only scoped groups needs `G` in scope, and proof 3's sentence is narrowed to match; 2 (a): `from_names` returns `morm::UnknownGroup`). The fix round writes them in; don't re-decide them. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-08-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S8-1, S8-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #31 is ready apart from the owner's answers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers (merging main in first if needed, keeping `budget.py` passing; new IDs from R-1308, T-0343); then review 2, review 3 only if needed; then the coordinator merges (step 08 isn't one the owner approves).
