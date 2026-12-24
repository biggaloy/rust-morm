# Brief: step 07, review 2

Done: `reviews/step-07-review-2.md` at `629dd9b`, S7-11 blocks, no nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-07-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 07 (views, input, patch and secret), PR #30 (repo `biggaloy/rust-morm`, branch `step-07-views`, head `6e2f104`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 5b028a1 origin/step-07-views`). Read `rules.md`, `contracts.md` (or the sections step 07's Reads list names), step 07's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-07-review-1.md`, INDEX's step 07 Decisions entries (from "Step 07 built" to "Step 07's fix 1 questions"), `plans/briefs/step-07-fix-1.md` and `-fix-2.md`, and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's S7-1 to S7-6 and the owner's answers (column sets parse as nested objects; secrets in schemas only as `writeOnly` in an input or patch view's request schema; a secret in a set stays refused; `OrDefault` in a patch view is `Patch<T>`) fixed as decided, on real servers (15 to 18). Above all: no secret value leaks through any error, schema, `Debug`, `Serialize` or a nested set; no hidden field can be set from a request body through a nested set's object; nothing silently changes a value (`Decimal`, timestamps, ranges, numerics).
- The column sets' `Deserialize` (R-1307, choices 16, 17, 19): unknown, repeated and missing keys inside the nested object behave as at the top level; a set holding a protected column is refused in `input` and `patch`.
- The every-field `Body::<T>::SEED` path (choice 14) doesn't change how any other type parses from before.
- The fix rounds' choices 13 to 23 are sound; the new R-1307, T-0341, T-0342 and the changed R-0175, R-0259, R-0362, R-0483, R-1301 and T-0337 say what the code does or what the later step must build, and nothing more.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #30 merges cleanly with origin/main (step 28's PR #29 may merge first); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S7-7, S7-8). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-07-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S7-11`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #30 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking, then review 3 only if needed; then the coordinator merges (step 07 isn't one the owner approves).
