# Coordinator state

Read this first when resuming. It's what the coordinating session needs that isn't in `plan-approved/INDEX.md`. The coordinator updates and pushes it after each milestone. Agent briefs to reuse are in `coordinator-briefs.md`.

**Last updated:** 2026-12-09, step 03's fix round 3 landed; review 1 in, five blocking findings; fix round 4 landed; review 2 in, S3-9 blocks; the focused check passed; PR #7 is with the owner for approval.

## Where things stand

- **Steps done:** 01 (PR #1, merged `ccd4413`), 02 (PR #2, merged `34c81aa`) and 55 (PR #3, merged `0bcad8d` on 2026-12-04, after forty-one review rounds), all approved by the owner.
- **Next: step 03** (freeze the contracts; owner-approved). The context budget is done: PR #5 merged as `3d5dff8` (`proofs.md` split, a Reads list per step, cross-step reads, 1M window, every step under the 180k-token cap, step 14 at 99%). Step 03 is PR #7 (`step-03-contracts-freeze`, head `303682c`, CI 36/36, checker 0 problems). The owner took every recommendation (INDEX Decisions "Step 03's questions (2026-12-09)"). Fix round 1 landed at `1c2c54c` (CI 36/36, checks clean, no step over the cap; step 14 at 174.7k): the query API frozen for steps 11, 12/25, 15 to 22, 26, 27; `PoolStats`; stubs; step 14's Reads narrowed. The owner took every recommendation and confirmed choice 32 (INDEX Decisions "Step 03's API questions (2026-12-09)"). Fix round 2 landed at `18208ba` (CI 36/36, checks clean, step 14 at 175.3k; INDEX Decisions "Step 03's fix round 2 landed"). The owner answered questions 10 to 12 (INDEX Decisions "Step 03's questions 10 to 12"). Fix round 3 landed at `6a2f400` (CI 36/36, checks clean, step 14 at 176.0k; INDEX Decisions "Step 03's fix round 3 landed"). Review 1 is in (INDEX Decisions "Step 03's review 1"): S3-1 to S3-5 block. The owner chose S3-2 (a) (INDEX Decisions "Step 03's S3-2"). Fix round 4 landed at `b040004`, main merged in at `d2ea6d0` (INDEX Decisions "Step 03's fix round 4 landed"). The owner chose question 14 (a) (INDEX Decisions "Step 03's question 14"). Fix round 5 landed at `f5cf794` (INDEX Decisions "Step 03's fix round 5 landed"). Review 2 is in (INDEX Decisions "Step 03's review 2"): S3-9 blocks. The owner chose question 15 (a) (INDEX Decisions "Step 03's question 15"). Fix round 6 landed at `96ba57b` (INDEX Decisions "Step 03's fix round 6 landed"): S3-9 fixed; question 15 not buildable as it stands. The owner chose question 16 (a) (INDEX Decisions "Step 03's question 16"). Fix round 7 landed at `96518c4` (INDEX Decisions "Step 03's fix round 7 landed"). Review 3 is in (INDEX Decisions "Step 03's review 3"): S3-10 blocks, S3-11 nit. The owner chose to fix S3-10 now (INDEX Decisions "Step 03's S3-10"). Fix round 8 landed at `7658c40` (INDEX Decisions "Step 03's fix round 8 landed"). The owner chose question 17 (a) (INDEX Decisions "Step 03's question 17"). Fix round 9 landed at `e2da59f` (INDEX Decisions "Step 03's fix round 9 landed"). The focused check found nothing blocking (INDEX Decisions "Step 03's focused check"). **With the owner:** PR #7's approval at `e2da59f`. Then review 3 (the last full review), then the owner. The owner answered question 13 (INDEX Decisions "Step 03's question 13"); it goes into the fix after review 1. Then review 1 (deep), review 2, approval.
- **PR body:** GitHub's limit is 262,144 bytes; older rounds are moved word for word to `reviews/step-55-pr-history.md` (moves at `19be048`, `b46a0ea`, `214744e`, `8b40835`). It grows about 10 KB a round, so a fix agent moves the oldest remaining rounds again when it passes about 240,000.
- **Token use, owner decisions (2026-11-25):** keep models in `plans/models/` (the EZ round's is in `plans/models/step-55/`), a fresh session at milestones, a wake-up (hourly, every 20 minutes since 2026-12-04), and the models and efforts in `coordinator-briefs.md` (Opus 5.5 medium for the coordinator, high for every agent). Since 2026-12-04 the "Review process" in `coordinator-briefs.md` replaces the full review after wording-only fixes with a focused check.
- **Next free IDs:** R-1297, T-0336.
- Step 55's open items, reviews and designs: `reviews/step-55-open-items.md`, `reviews/step-55-review.md` and `-review-2.md` to `-review-32.md`, `reviews/stale-statement-design.md`.

## How to resume after a restart

1. The owner starts `claude` in the parent folder, `neurobin`, which isn't a git repo: `cd` into `rust-morm` first, so that agents' worktrees are made in this repo. Read `plan-approved/INDEX.md` ("The coordinating session" and "Decisions since the split") and this file. Stay thin: don't read code or the frozen plan.
2. Set the wake-up again with `CronCreate`: cron `7,27,47 * * * *` (every 20 minutes), recurring, prompt as in `coordinator-briefs.md`. Check `CronList` first: reopening the same session brings it back, a fresh session doesn't. It expires after 30 days anyway. Last set: `6799ef28`, 2026-12-04, expires 2027-01-03. Record the new ID and expiry here.
3. Check what landed, including the newest snapshot of each agent's unpushed work on `autosave/<worktree>` branches (`git ls-remote origin 'refs/heads/autosave/*'`; a restarted agent can start from one, then the branch is deleted). Also: `gh pr view 3`, `git log origin/step-55-enum-proofs`, and `git log origin/main -- plans/reviews/`. Commits are the truth; unpushed agent work is lost in a crash.
4. Background agents don't survive a restart. Restart whatever the "Where things stand" line names as running, from its brief in `briefs/` (or the matching template in `coordinator-briefs.md`), after checking its old worktree for uncommitted work.
5. Remove stale agent worktrees under `.claude/worktrees/` only after checking each has no uncommitted or unpushed work.

## The review loop (how step PRs go)

1. A step agent opens the PR. A fresh independent reviewer reviews it ("Review round" brief) and pushes `reviews/step-NN-review-K.md` to `main`.
2. The coordinator brings design choices to the owner, with options and a recommendation, and records each answer in INDEX's Decisions on `main`.
3. One fix agent writes the findings and decisions into the PR ("Fix round" brief). The coordinator records the IDs and the fix's own choices in Decisions; those choices are approved by the owner through the PR.
4. Since 2026-12-04, follow "Review cap" (at most three full reviews; nits and leftovers to `plans/backlog.md`) and "Review process" in `coordinator-briefs.md`: graded findings, short records, a focused check after a wording-only fix, a design-only review before a heavy step. Repeat until no blocking finding is left. Then bring the PR to the owner. The owner approves the PRs of steps 01, 02, 03, 50 and 55; no agent merges without that.
5. After approval: merge with a merge commit, mark the step `done`, check INDEX on `main` keeps its Decisions, delete the merged remote branch and finished worktrees, and start the next step.

## What comes next

1. Step 03 (PR #7): review 1 (deep), review 2 (review 3 only if needed), then the owner's approval.
2. Then follow the order in `INDEX.md`; heavy steps get a design-only review first.
3. After the whole build (after step 50): the backlog in `plans/backlog.md` as a next-version hardening pass.

## Rules that hold for every agent

- **Power-cut safety (owner decision, 2026-12-04):** agents push at least every 15 minutes and before long runs; the heartbeat runs every 20 minutes and first runs `plans/tools/autosave.sh`, which pushes a snapshot of any unpushed agent work to `autosave/<worktree>` without touching the worktree; the repo has `core.fsync=all` so commits survive a power cut on disk; the coordinator pushes this file after every milestone. Delete an `autosave/` branch once its agent's work has landed.

- Commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin, with the session's attribution lines.
- Never use `/tmp`; keep working files in `.claude/scratch/` with `TMPDIR` set there. Clean up when done, and report what's left.
- No gaps left open: close each one, or bring it to the owner. Never record one as "accepted".
- Anything that silences a check or stops a developer's work gets a loud README notice; every opt-in call or setting gets a "use this when" line.
- Never force-push, never merge, never change repository settings without the owner.

## Usage limits

When an agent stops on a usage limit, resume it with `SendMessage` once the limit lifts. Wake-ups can't run during a limit either; they queue and arrive together after it. On a heartbeat, resend a stopped agent even when unsure the limit has lifted: an early resend does no harm.

## Open with the owner

- Four collaborators have write access, and `main` needs no review. The owner may want to reduce that list.

## Housekeeping

- Agent worktrees and their local branches were removed after steps 01 and 02 merged, with the owner's go-ahead. `target/`, old scratch files and the merged remote branches were removed on 2026-11-13. After each future merge, delete the merged remote branch and the finished worktrees, as the owner asked.
