# Brief: step 09, review 3 (a check)

Done: `reviews/step-09-review-3.md` at `5bdc060`, S9-12 to S9-14 block, no nits, 2026-12-18. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-09-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 09 (declarative rules and `clean`), PR #16 (repo `biggaloy/rust-morm`, branch `step-09-validation`, head `b16ba92`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review; after it, only focused checks.

Scope: the changes since review 2's head (`git diff 89823d0 origin/step-09-validation`). Read `rules.md`, step 09's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-09-review-2.md`, INDEX's "Step 09's review 2" and "Step 09's review 2 choices" entries, and the PR body.

Check, grading every finding *blocks* or *nit*:

- S9-10 fixed as decided: on 18.6 and 17.11, every literal `default` that compiles beside a rule is stored as a value the rule takes (quoted numbers, `NaN`/`Infinity` spellings, bare numbers and booleans on text, list and `bytea` literals), with and without `db_check`; every one the macro can't count is refused with a clear message; nothing that should compile is refused.
- S9-11 fixed: a `len` minimum above `varchar(n)`'s `n` is a compile error.
- The open question (a) built as decided: `len` and `choices` on text over `jsonb`, `"char"` and `name` refused in every spelling, kept on `json` and unknown types, and the "use this when" line in the PR body says what the owner chose.
- The fix's own choices 17 to 22 are sound and don't contradict the plan or a decision.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #16 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S9-8, S9-9). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-09-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S9-12`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #16 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #16 (merge commit, `--match-head-commit` with the full SHA), marks step 09 done, deletes the branch, regenerates `decisions_by_step.md`. Something blocking: a focused fix with a focused check; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
