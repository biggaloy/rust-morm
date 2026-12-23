# Brief: step 13, review 1 (deep)

Done: `reviews/step-13-review-1.md` at `9f2d49a`, S13-1 to S13-11 block, three nits, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-13-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 13 (numbers and special types), PR #24 (repo `biggaloy/rust-morm`, branch `step-13-types`, head `47677bb`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-13-types`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 13's Reads list names), step 13's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 13 built (2026-12-23)" and "Step 13's question (2026-12-23)", and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 13's IDs: built as written, with tests that prove it on real servers (Postgres 15 to 18). Above all, no value may be silently changed, truncated or rounded on write or read (decimal scale and precision, `Numeric` NaN and Infinity, floats, ranges, `inet`/`cidr` netmasks, times and time zones, `infinity`), and every refusal is loud and names the field.
- **Cargo features:** `chrono`, `uuid`, `decimal` on by default, `time` off; every combination builds and tests; new dependencies (`rust_decimal`, `time`) are justified and in `ALLOWED_DEPS`.
- **Changes to earlier steps' code and tests** (the step 04 test fields moved from numeric to `float8`, the test types listing their columns, the replaced hand-written `FitsList` impls, `Decode`'s new lifetime and `u32` codes) keep those steps' requirements and tests whole; nothing earlier was weakened to make this step pass.
- **The agent's own choices 1 to 13** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 13 (enforcing step 05's R-0186 here) and at the meaning chosen for "a type morm doesn't know" (`String` on `name`, `xml`, `"char"`).
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 99%), `decisions_by_step.py`; CI green on the head; the PR body accurate; whether the PR merges cleanly with origin/main (step 06's PR #17 is about to merge beside it).

The owner has answered the PR's open question (b: `Param` in `contracts.md` encodes through `Fits<Self>`); the fix round writes it in. Don't re-decide it, but note anything that bears on it. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-13-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S13-1, S13-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #24 is ready apart from the owner's answer.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answer (b) on `Param` (merging main in first if needed, keeping `budget.py` passing); then review 2, review 3 only if needed; then the coordinator merges (step 13 isn't one the owner approves).
