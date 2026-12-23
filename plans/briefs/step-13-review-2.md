# Brief: step 13, review 2

Done: `reviews/step-13-review-2.md` at `038cb9e`, S13-15 blocks, two nits, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-13-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 13 (numbers and special types), PR #24 (repo `biggaloy/rust-morm`, branch `step-13-types`, head `168e64a`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 47677bb origin/step-13-types`, leaving out what merges of main brought in). Read `rules.md`, `contracts.md` (or the sections step 13's Reads list names), step 13's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-13-review-1.md`, INDEX's step 13 Decisions entries ("Step 13 built", "Step 13's question", "Step 13's review 1", "Step 13's review 1 choices", "Step 13's fix round 1", "Step 13's fix 1 choice"), and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's blocking findings S13-1 to S13-11 and the owner's `Param` answer (b) fixed as decided, on real servers (15 to 18). Above all: no value silently changed, cut or rounded on write or read; every refusal loud and naming the field.
- `Param` through `Fits<Self>`: every mapped type binds as itself (none as `oid` or `"char"`), `&T` works, user `SqlType`s are told they need `Fits<Self>`, and `contracts.md`'s changes are accurate and short (step 41 is at 99%).
- S13-4 (a): the built-in list is complete for Postgres 15 to 18 (base, range, multirange types; a test compares it with each server), the five exceptions (`xml`, `bit`, `varbit`, `macaddr`, `pg_lsn`) truly refuse rather than cut on every supported version, and the "one column type" parser refuses every malformed `sql` without refusing a valid single type (arrays, quoted and schema-qualified names, `timestamp(3) with time zone`, `double precision`, `character varying(5)`, user types). The owner chose (a) on collations: refusing a trailing `collate` is right.
- The fix's own choices 14 to 17 are sound (choice 15 adds `Cow<str>` to R-0186's list beside the owner's answer; say whether it fits).
- The changed R-0186, R-0425, R-1208, R-1213 and R-1214 say what the code does and nothing more; CI's feature step and the new `time` integration step test what they say; `repo_policy.rs` still guards what it guarded.
- The two step 09 trybuild cases that keep `String` on `"char"` and `name` still show what they were written to show.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #24 merges cleanly with origin/main (step 06's PR #17 may merge first; then it will conflict, and the fix round takes main in); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S13-12 to S13-14). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-13-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S13-15`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #24 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking (taking main in if PR #17 has merged), then review 3 only if needed; then the coordinator merges (step 13 isn't one the owner approves).
