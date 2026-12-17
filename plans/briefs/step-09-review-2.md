# Brief: step 09, review 2 (a check)

Done: `reviews/step-09-review-2.md` at `7857916`, S9-10 and S9-11 block, no nits, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-09-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 09 (declarative rules and `clean`), PR #16 (repo `biggaloy/rust-morm`, branch `step-09-validation`, head `89823d0`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 4b206eb origin/step-09-validation`, leaving out what the merge of main brought in). Read `rules.md`, `contracts.md` (or the sections step 09's Reads list names), step 09's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-09-review-1.md`, INDEX's step 09 Decisions entries ("Step 09 built", "Step 09's question", "Step 09's review 1", "Step 09's review 1 choices"), and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Review 1's blocking findings S9-1 to S9-6 fixed as recommended, S9-2, S9-5 and S9-6 as the owner decided, and the PR's question (a supertrait of `Hooks`); S9-7 is step 06's, S9-8 and S9-9 are queued, don't raise them. On real servers (18.6 and 17.11): every rule and `db_check` pairing that compiles agrees between the app and Postgres, and every pairing that can't is refused at compile time with a clear message.
- The fix's choice 14 (`len` kept on `citext`, where the owner's option named it as refused): say whether `char_length` really agrees with the app on `citext` for every value, so the owner can confirm or reverse it.
- The per-field form (`FieldRules<T>`, `CleanNow`, `check_field`, `clean_field`) matches what step 24's changed text and `contracts.md`'s new note say, and the whole-row form is exactly their sum.
- The fix's own choices 13 to 16 are sound and don't contradict the plan or a decision.
- The changed IDs (R-1299, T-0337, R-0237, R-0296, R-0299) still say what they said apart from these answers; `contracts.md`'s additions are accurate and as short as they can be (step 41 is at 99% of the cap).
- The open question (a text rule on a column that rewrites text) is the owner's; note anything that bears on it.
- Nothing earlier regressed, including step 11's code the merge of main touched; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-09-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S9-10`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #16 is ready to merge apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: with the open question answered, the coordinator takes main in if needed, merges PR #16 (merge commit, `--match-head-commit` with the full SHA), marks step 09 done and deletes the branch. Something blocking: a focused fix, then review 3, as "Review cap" says; anything that would make the library behave wrongly, lose data or mislead a user goes to the owner first.
