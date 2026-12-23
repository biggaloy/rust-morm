# Brief: step 06, review 2 (a check)

Done: `reviews/step-06-review-2.md` at `ccfecda`, S6-11 to S6-13 block, S6-14 nit, S6-15 to the owner, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-06-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 06 (bases, indexes and constraint names), PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `57437c1`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff ff380ff origin/step-06-bases-indexes`, leaving out what the merge of main brought in). Read `rules.md`, `contracts.md` (or the sections step 06's Reads list names), step 06's file and its Reads list on the PR branch, plus step 30's R-0547; on origin/main, `plans/reviews/step-06-review-1.md`, INDEX's step 06 Decisions entries ("Step 06 built", "Step 06's question", "Step 06's review 1", "Step 06's review 1 choices", "Step 06's fix round 1"), and the PR body.

Check, grading every finding *blocks* or *nit*:

- The question (b) and review 1's blocking findings S6-1 to S6-9 fixed as decided; S6-10 is queued, don't raise it. On real servers (18.6 and 17.11) and in a two-crate fixture: `UK.pkey` works as an upsert target; a base's foreign key resolves where the base is written; the foreign-key type check accepts what Postgres accepts and refuses what it refuses; duplicates are exactly the indexes Postgres treats as the same; reserved names are refused as Postgres truncates them; `flatten` works in a base; the explicit names are kept exactly and clash-checked.
- The fix's own choices 16 to 21 are sound. Look hard at choice 17 (a domain or extension type matches only the same name, so a domain over `bigint` pointing at a `bigint` key is refused though Postgres accepts it): say whether this refuses models users will write, what message they see, and what the clean fix is, for the owner.
- The changed IDs (step 06: R-0137, R-0158, R-0167, R-0221, R-0317, R-0328, R-0329, R-0330, R-1297; step 30: R-0547) say what the code does and still say what they said apart from these answers.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #17 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-06-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S6-11`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #17 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator takes main in if needed (step 09's PR #16 conflicts beside it in four files, each a side-by-side addition), merges PR #17 (merge commit, `--match-head-commit` with the full SHA), marks step 06 done and deletes the branch. Something blocking: a focused fix, then review 3, as "Review cap" says; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
