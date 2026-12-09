# Brief: step 04, review 1 (deep)

Done: `reviews/step-04-review-1.md` at `1143d69`, S4-1 to S4-9 block, S4-10 nit, 2026-12-10. Started 2026-12-10 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-04-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 04 (`#[model]`, names and types), PR #8 (repo `biggaloy/rust-morm`, branch `step-04-model-core`, head `d398a2b`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can, because later reviews only confirm fixes.

Scope: the whole PR (`git diff origin/main...origin/step-04-model-core`). Read `rules.md` (including "Independent review"), `contracts.md`, step 04's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 04 built (2026-12-10)" and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 04's IDs: built as written, with tests that prove it; macro output correct for every option and combination, including names that need quoting and the 63-byte limit.
- **The agent's own choices 1 to 13** are sound and don't contradict the plan, `contracts.md` or a decision; anything they leave for a later step is named in that step's text or in `contracts.md` (choice 12's test-only impls and step 13, especially).
- **Compile-fail cases** prove what they claim; error messages help the user.
- **Loud README notices and "use this when" lines** for anything opt-in or anything that silences a check.
- **Checks:** run `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py`, `budget.py`; CI green on the head; the PR body accurate.

Two open questions are with the owner (`flatten`, R-0169; `check` naming, R-0127 and R-0170): don't decide them, and don't report their missing coverage as a finding, but note anything that bears on them. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-04-review-1.md`, committed to `main` (`git checkout -B s04-review-1 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered `S4-1, S4-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #8 is ready apart from the two open questions.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers on `flatten` and `check`; then review 2 (a check), review 3 only if needed; then the coordinator merges (step 04 isn't one the owner approves).
