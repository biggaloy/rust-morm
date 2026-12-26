# Brief: step 31, review 1 (deep)

Done: `reviews/step-31-review-1.md` at `9ab966f`, S31-1 to S31-10 block, four nits, 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-31-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 31 (`lint`), PR #39 (repo `biggaloy/rust-morm`, branch `step-31-lint`, head `d597519`). You did not write it. It was built by two agents in turn. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-31-lint`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 31's Reads list names), step 31's file and everything its Reads list names, on the PR branch; on origin/main, INDEX Decisions from "Step 31 built in part" to "Step 31's part 2 question" (2026-12-26), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 31's IDs, on real servers (Postgres 15 to 18): every rule fires where it should and stays quiet where it should (no false positives on valid schemas, no false negatives that let a risky migration through unflagged); size filtering reads real sizes right (partitions, TOAST, a table with no statistics yet); accepted findings match exactly by key and unused keys are reported; the exit codes are right.
- **The manifest and config changes** (`ColumnMeta::secret` and `decimal`, the manifest keys and format 1's strict reader, the `[lint]` table and the new `List` kind with `${VAR}`) keep steps 28 and 10's requirements and tests whole; `contracts.md`'s additions are accurate and short (step 41 at about 173,400).
- **The dispatcher (R-0956)** with no CLI framework: argument handling, unknown commands and `--help`/`--version` behave as the plan says.
- **The agents' own choices 1 to 18** are sound. Look hard at choice 13 (substring matching for secret names) and choice 16 with the owner's Q6 (a) (refusing a project with migrations until step 32): say whether step 32's text says exactly what to remove.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain (one contiguity problem is expected until step 14's PR #35 merges, because R-1309 to R-1314 are on that branch; say so if that's the only one), `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI on the head (both runs; the coverage job fails only for that reason); the PR body accurate; the PR's conflicts with PR #35 (`coverage.md`, `manifest.json`).

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-31-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S31-1, S31-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #39 is ready apart from the contiguity check.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings, taking main in after PR #35 merges; then review 2, review 3 only if needed; then the coordinator merges (step 31 isn't one the owner approves).
