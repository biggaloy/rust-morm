# Brief: step 03, review 1 (deep)

Done: `reviews/step-03-review-1.md` at `1d6ecca`, S3-1 to S3-5 block, S3-6 to S3-8 nits, 2026-12-09. Started 2026-12-09 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-03-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 03 (freeze the contracts), PR #7 (repo `biggaloy/rust-morm`, branch `step-03-contracts-freeze`, head `6a2f400`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can, because later reviews only confirm fixes.

Scope: the whole PR (`git diff origin/main...origin/step-03-contracts-freeze`). Read `rules.md` (including "Independent review"), `contracts.md`, step 03's file and everything its "Reads" list names, on the PR branch; and on origin/main INDEX's Decisions entries for step 03 (all of them from "Step 03's questions (2026-12-09)" on) and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 03's own IDs: built as written, with tests that prove it.
- **The frozen API** in code and `contracts.md` matches every owner decision (questions 1 to 12 and choice 32) exactly, no more and no less; the fix rounds' own choices 1 to 50 are sound and don't contradict the plan or a decision; every stub names the step that fills it, and that step really does.
- **The plan text changes** across the step files: every ID whose text changed (fix rounds 1 to 3) still says what it said, apart from what a decision required; no old shape is left anywhere in the 60 step files; `manifest.json` and `coverage.md` match.
- **Compile-fail cases and the no-allocation test** prove what they claim. Postgres claims, including R-1295's, on real servers where you can.
- **Loud README notices and "use this when" lines** for anything opt-in or anything that silences a check.
- **Checks:** run `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py`, `budget.py`; CI green on the head; the PR body accurate.

Question 13 (a `List` passed where one value is bound) is with the owner; don't decide it, but note anything that bears on it. Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-03-review-1.md`, committed to `main` (`git checkout -B s03-review-1 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered `S3-1, S3-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #7 is ready for the owner apart from question 13.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and question 13's answer; then review 2 (a check), review 3 only if needed; then PR #7 to the owner. Never merge without the owner's approval.
