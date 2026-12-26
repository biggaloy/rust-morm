# Brief: step 15, review 1 (deep)

Done: `reviews/step-15-review-1.md` at `bf837df`, S15-1 to S15-7 block, five nits, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-15-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 15 (reads), PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `13d75cc`). You did not write it. It was built by two agents in turn. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-15-reads`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 15's Reads list names), step 15's file and everything its Reads list names, on the PR branch; on origin/main, INDEX Decisions from "Step 15 built" to "Step 15's part 2" (2026-12-27), and the PR body.

Check, grading every finding *blocks* or *nit*, as "Review process" says:

- **Requirement by requirement** for step 15's IDs, on real servers (Postgres 15 to 18, both PgBouncers): every get form, filter, ordering and ending returns exactly the right rows (NULLs, empty results, a limit of 0 and very large, unicode and arrays, types that need casts), streams end cleanly on errors and drops, and nothing a user supplies reaches SQL unbound except where `q_unchecked` says so with its notice.
- **"No allocation on repeats"** as the step text means it: say how you measured.
- **R-1309's decoder choice** per cache entry across re-prepares, generation bumps and the caches-off pooler.
- **The hidden items now in `contracts.md`** (Q1) are minimal, sound and enough for steps 16, 18, 20 and 22; step 41's budget (174,594 of 180,000).
- **Q2 to Q4 as decided**, and choice 16 (a fix in step 05/07's generated `Ref` type: secrets were printed and serialized): say whether anything else in steps 05 and 07's code has the same leak.
- **The agents' own choices 1 to 18.** Look hard at choice 4 (`order_by_allowed` takes a tuple, not R-0392's array) and choice 10 (the text map starts over at 1024).
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head (both runs); the PR body accurate; how PR #40 merges with step 32's PR #41 beside it.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-15-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S15-1, S15-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #40 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings (plus R-1232's reword, from Q2); then review 2, review 3 only if needed; then the coordinator merges (step 15 isn't one the owner approves).
