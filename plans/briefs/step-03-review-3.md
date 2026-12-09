# Brief: step 03, review 3 (the last full review)

Done: `reviews/step-03-review-3.md` at `fe95f09`, S3-10 blocks, S3-11 nit, 2026-12-09. Started 2026-12-09 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-03-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 03 (freeze the contracts), PR #7 (repo `biggaloy/rust-morm`, branch `step-03-contracts-freeze`, head `96518c4`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last full review.

Scope: the changes since review 2's head (`git diff f5cf794 origin/step-03-contracts-freeze`: fix rounds 6 and 7), and anything blocking that remains in the PR. Read `rules.md`, `contracts.md`, step 03's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-03-review-2.md` and INDEX's Decisions from "Step 03's review 2 (2026-12-09)" on, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- S3-9 fixed as review 2 recommended: T-0330 to T-0333 each name the right calls in a step that really binds there, and require the refusal before anything is sent.
- Questions 15 and 16 (a) built as decided: references accepted by writes by key, `.set` and reads by key, without allocation for plain keys; `morm::field_value!` and who registers what (step 03 now, step 13, step 56's derives, a hand-written `SqlType`) with T-0334, T-0335 and R-1296 placed and worded right; the compile-fail message for an unregistered type helps the user; `&List` still refused. Check that nothing a user could reasonably pass before (under S3-2) now fails to compile without a decision saying so.
- The fixes' own choices 61 to 70 are sound and don't contradict the plan or a decision.
- R-1296's README line is in the README's style, with a "use this when" line.
- Nothing earlier regressed.
- Checks: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py` (on the branch and with origin/main's `INDEX.md`), `budget.py`; CI green on the head; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-03-review-3.md`, committed to `main` (`git checkout -B s03-review-3 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered from `S3-10` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #7 is ready for the owner.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX; nits and anything left to `plans/backlog.md`, except a finding that would make the library behave wrongly, lose data or mislead a user: that goes to the owner (fix now with a focused check, or queue with a loud README notice).
2. PR #7 to the owner for approval. Never merge without the owner's approval.
