# Brief: step 06, review 3 (a check)

Done: `reviews/step-06-review-3.md` at `f4bf7cc`, nothing blocks, S6-16 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-06-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 06 (bases, indexes and constraint names), PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `738a059`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review; after it, only focused checks.

Scope: the changes since review 2's head (`git diff 57437c1 origin/step-06-bases-indexes`). Read `rules.md`, step 06's file and its Reads list on the PR branch, plus R-0961 (step 56) and R-0367 (step 04); on origin/main, `plans/reviews/step-06-review-2.md`, INDEX's "Step 06's review 2" and "Step 06's review 2 choices" entries, and the PR body.

Check, grading every finding *blocks* or *nit*:

- S6-11 as decided: `sql_base` compares a domain as its base type; a type morm doesn't know, without `sql_base`, skips the compile-time check and Postgres decides at step 30's scratch build; misuse of `sql_base` is refused clearly; the README notice is loud with its "use this when" line; the mismatch message no longer advises changing a column's real type. On 18.6 and 17.11.
- S6-12 and S6-13 as decided: quoted plain names equal unquoted ones; Postgres 18's not-null names are reserved for constraints (and unique constraints) as 18 really refuses them, and R-0330 says which reserved names apply where.
- S6-15 as decided: a literal default of the wrong kind on an `Option`, `OrDefault` or `db_set` field is refused, and nothing that should compile is refused (dates, JSON, text on text-like columns).
- The fix's choices 22 to 26 are sound (26: R-0367 in step 04 gained a sentence for S6-15, outside the brief's named steps: say whether it is right and needed).
- The open question (an out-of-range integer default on `Option<i16>`) is the owner's; note anything that bears on it.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #17 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S6-10, S6-14). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-06-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S6-16`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #17 is ready to merge apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking and the open question answered (a fix for it gets a focused check): the coordinator takes main in if needed (step 09's PR #16 conflicts beside it in four files, each a side-by-side addition), merges PR #17, marks step 06 done and deletes the branch. Something blocking: a focused fix with a focused check; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
