# Coordinator state

Read this first when resuming. It's what the coordinating session needs that isn't in `plan-approved/INDEX.md`. The coordinator updates and pushes it after each milestone. Agent briefs to reuse are in `coordinator-briefs.md`.

**Last updated:** 2026-12-04, step 55 approved and merged (`0bcad8d`); PR #5's review 2 found nothing blocking; PR #5 is with the owner for approval.

## Where things stand

- **Steps done:** 01 (PR #1, merged `ccd4413`), 02 (PR #2, merged `34c81aa`) and 55 (PR #3, merged `0bcad8d` on 2026-12-04, after forty-one review rounds), all approved by the owner.
- **Next: step 03** (freeze the contracts; owner-approved). **First, the context budget:** the owner chose (a) split `proofs.md`, (b) reading lists per step, (c) split steps that still don't fit (INDEX Decisions "The context budget (2026-12-04)"). PR #5 (`plan-context-budget`, head `43cfcad`, CI green) does it: `proofs.md` 677 KB to 103 KB (the rest in `proofs-history.md`), a Reads list per step, steps 14, 20, 41, 50 and 59 split into new steps 61 to 68; 67 of 68 steps fit a 36k-token reading cap, step 61 is over (50.9k). Its review is in (`reviews/context-budget-review-1.md`, `c784df9`): CB1 to CB6 block, CB7 to CB10 nits. CB1: split parts need requirement text left in their sibling step, so 62, 63, 64 and 66 are really 44k to 72k tokens; CB3 and CB5 are misplaced requirements; CB4 asks what a test-only step does when its tests fail; CB6: whether the splits are needed at all depends on the window size. The owner chose to undo the step splits (INDEX Decisions "The context budget, after PR #5's review (2026-12-04)"; the owner confirmed a 1M-token window). The fix landed at `5d7b7f3` (CI green): splits undone, every ID back in its step with the same hash, all 60 steps under the 180k-token cap (largest 14 at 78.7k), CB1 to CB10 dealt with. The owner chose (a): a Reads list may name another step's file (INDEX Decisions "Cross-step reads (2026-12-04)"). The second fix landed at `1f338e9` (CI green): the rule, the sweep (95 reads in 27 steps, a new `check_step_refs.py`), the restored sections. The owner chose (b) for step 14's budget (INDEX Decisions "Step 14's budget (2026-12-04)"). The third fix landed at `d91c121` (CI green): 11 headings in step 50's README section, partial reads; no step over the cap (14 at 99%, 41 at 93%). One open question with the owner: step 14 has 1,466 tokens to spare ((a) leave it, `budget.py` catches any change that tips it; recommended). Review 2 is in (`reviews/context-budget-review-2.md`, `94473f8`): nothing blocks; nits CC1 to CC6 are in `plans/backlog.md`. **Waiting on the owner:** approval of PR #5, and the step-14 question. No agent is running. After the merge: regenerate `tools/decisions_by_step.md` on `main` (CC3), then step 03. Step 55's history: INDEX Decisions, `reviews/step-55-review*.md`, `reviews/step-55-pr-history.md`, `plans/models/step-55/`.
- **PR body:** GitHub's limit is 262,144 bytes; older rounds are moved word for word to `reviews/step-55-pr-history.md` (moves at `19be048`, `b46a0ea`, `214744e`, `8b40835`). It grows about 10 KB a round, so a fix agent moves the oldest remaining rounds again when it passes about 240,000.
- **Token use, owner decisions (2026-11-25):** keep models in `plans/models/` (the EZ round's is in `plans/models/step-55/`), a fresh session at milestones, a wake-up (hourly, every 20 minutes since 2026-12-04), and the models and efforts in `coordinator-briefs.md` (Opus 5.5 medium for the coordinator, high for every agent). Since 2026-12-04 the "Review process" in `coordinator-briefs.md` replaces the full review after wording-only fixes with a focused check.
- **Next free IDs:** R-1295, T-0330.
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

1. PR #5: the owner's approval, merge, regenerate `decisions_by_step.md`; then step 03; repeat until clean, then PR #3 to the owner.
2. Step 03 (freeze the contracts). Then follow the order in `INDEX.md`.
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
