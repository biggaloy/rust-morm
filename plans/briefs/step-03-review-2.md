# Brief: step 03, review 2 (a check)

Done: `reviews/step-03-review-2.md` at `463fdf5`, S3-9 blocks, no nits, 2026-12-09. Started 2026-12-09 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-03-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 03 (freeze the contracts), PR #7 (repo `biggaloy/rust-morm`, branch `step-03-contracts-freeze`, head `f5cf794`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 6a2f400 origin/step-03-contracts-freeze`; `d2ea6d0` merged main in, so ignore plans-only changes that came from main). Read `rules.md`, `contracts.md`, step 03's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-03-review-1.md` and INDEX's Decisions from "Step 03's question 13 (2026-12-09)" on, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- Each of review 1's blocking findings S3-1 to S3-5 is fixed as recommended, S3-2 as the owner decided (option a). S3-6 to S3-8 were handled on main or queued; don't raise them again.
- Question 13 (b) and question 14 (a) are built as decided: every place that binds one value either checks for a list now or names the step that writes the check, and that step really binds there; the hold location is the caller's.
- The fixes' own choices 51 to 60 are sound and don't contradict the plan or a decision.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `decisions_by_step.py` (on the branch and with origin/main's `INDEX.md`), `budget.py`; CI green on the head; the PR body accurate.

Don't re-litigate settled owner decisions. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-03-review-2.md`, committed to `main` (`git checkout -B s03-review-2 origin/main`, `git push origin HEAD:main`, no force; push your draft at least every 15 minutes), findings numbered `S3-9, S3-10, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #7 is ready for the owner.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX; nits to `plans/backlog.md`.
2. If nothing blocks: PR #7 to the owner for approval. If something blocks: a fix, then review 3 (the last full review); then the owner. Never merge without the owner's approval.
