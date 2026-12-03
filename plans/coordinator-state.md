# Coordinator state

Read this first when resuming. It's what the coordinating session needs that isn't in `plan-approved/INDEX.md`. The coordinator updates and pushes it after each milestone. Agent briefs to reuse are in `coordinator-briefs.md`.

**Last updated:** 2026-12-04, the owner asked for the nits fixed before approving; their fix started.

## Where things stand

- **Steps done:** 01 (PR #1, merged `ccd4413`) and 02 (PR #2, merged `34c81aa`), both approved by the owner.
- **Step 55 is `in review`:** PR #3, branch `step-55-enum-proofs`, head `8915697`, CI green (36 checks, push and pull_request), checker 1294 R / 329 T, 0 problems, PR body 231,213 bytes (the next fix moves older rounds first). The thirty-second review's FJ1 and FJ2(b) are fixed and recorded (INDEX Decisions "The thirty-second review's fix (2026-12-02)"), and the model is in `plans/models/step-55/`. The owner chose **(c)** on its open question; written in and recorded (INDEX Decisions "The read at open's leftovers, written in (2026-12-02)"), model in `plans/models/step-55/`. The owner chose **(b)**, the `xmin` compare; its probes found xid wraparound breaks it, so it wasn't written in (INDEX Decisions "The `<n>`-returns case, probed (2026-12-02)"); probes in `plans/models/step-55/`. The owner chose **(b)**, the xid horizon; written in and recorded (INDEX Decisions "xid wraparound, written in (2026-12-02)"), model in `plans/models/step-55/`, no open questions. The thirty-third review is in (`reviews/step-55-review-33.md`, `ad050a5`): FK1 should fix, FK2 and FK3 minor; the three design changes judged sound. The owner chose FK1 **(a)**; FK1 to FK3 fixed and recorded (INDEX Decisions "The thirty-third review's fix (2026-12-03)"), model in `plans/models/step-55/`, no open questions. The thirty-fourth review's FL1 to FL3 are fixed and recorded (INDEX Decisions "The thirty-fourth review's fix (2026-12-03)"), model in `plans/models/step-55/`, no open questions. The thirty-fifth review's FM1 and FM2 are fixed and recorded (INDEX Decisions "The thirty-fifth review's fix (2026-12-03)"), model unchanged, no open questions. The thirty-sixth review's FN1 to FN3 are fixed, with two R-1294 gaps the sweep found, and recorded (INDEX Decisions "The thirty-sixth review's fix (2026-12-03)"), model unchanged, no open questions. The thirty-seventh review's FO1 and FO2 are fixed and recorded (INDEX Decisions "The thirty-seventh review's fix (2026-12-03)"), model in `plans/models/step-55/`, no open questions. The thirty-eighth review's FP1 and FP2 are fixed, with the spares' table in `proofs.md`, and recorded (INDEX Decisions "The thirty-eighth review's fix (2026-12-03)"), model in `plans/models/step-55/`, no open questions. The thirty-ninth review found nothing in the step text; its FQ1 and FQ2 (records) are fixed and recorded (INDEX Decisions "The thirty-ninth review's fix (2026-12-03)"), probe 10 in `plans/models/step-55/`, no open questions. The fortieth review's FR1 and FR2 (records) are fixed and recorded (INDEX Decisions "The fortieth review's fix (2026-12-04)"), probe 11 in `plans/models/step-55/`, no open questions. The forty-first review is in (`reviews/step-55-review-41.md`, `257c532`): FS1 to FS3, nits only, in `proofs.md` and the PR body, nothing in the step text, README notices, requirements or tests; it says PR #3 is ready for the owner with them noted. The owner asked for FS1 to FS3 fixed first. **Running:** `briefs/step-55-review-41-fix.md` (records only; no full review after, per the new process). Then PR #3 back to the owner for approval. The owner adopted all four process changes (INDEX Decisions "The review process (2026-12-04)", `coordinator-briefs.md` "Review process"). Still open for after approval: how steps fit `rules.md`'s context budget now that `proofs.md` is 671 KB and steps 14, 20 and 50 are 120 to 183 KB.
- **PR body:** GitHub's limit is 262,144 bytes; older rounds are moved word for word to `reviews/step-55-pr-history.md` (moves at `19be048`, `b46a0ea`, `214744e`, `8b40835`). It grows about 10 KB a round, so a fix agent moves the oldest remaining rounds again when it passes about 240,000.
- **Token use, owner decisions (2026-11-25):** keep models in `plans/models/` (the EZ round's is in `plans/models/step-55/`), a fresh session at milestones, an hourly wake-up, and the models and efforts in `coordinator-briefs.md` (Opus 5.5 medium for the coordinator, high for every agent). Full review rounds stay, after wording-only fixes too.
- **Next free IDs:** R-1295, T-0330.
- Step 55's open items, reviews and designs: `reviews/step-55-open-items.md`, `reviews/step-55-review.md` and `-review-2.md` to `-review-32.md`, `reviews/stale-statement-design.md`.

## How to resume after a restart

1. The owner starts `claude` in the parent folder, `neurobin`, which isn't a git repo: `cd` into `rust-morm` first, so that agents' worktrees are made in this repo. Read `plan-approved/INDEX.md` ("The coordinating session" and "Decisions since the split") and this file. Stay thin: don't read code or the frozen plan.
2. Set the wake-up again with `CronCreate`: cron `43 * * * *` (hourly), recurring, prompt as in `coordinator-briefs.md`. Check `CronList` first: reopening the same session brings it back, a fresh session doesn't. It expires after 30 days anyway. Last set: `7339d554`, 2026-11-25, expires 2026-12-25 or when that session exits. Record the new ID and expiry here.
3. Check what landed: `gh pr view 3`, `git log origin/step-55-enum-proofs`, and `git log origin/main -- plans/reviews/`. Commits are the truth; unpushed agent work is lost in a crash.
4. Background agents don't survive a restart. Restart whatever the "Where things stand" line names as running, from its brief in `briefs/` (or the matching template in `coordinator-briefs.md`), after checking its old worktree for uncommitted work.
5. Remove stale agent worktrees under `.claude/worktrees/` only after checking each has no uncommitted or unpushed work.

## The review loop (how step PRs go)

1. A step agent opens the PR. A fresh independent reviewer reviews it ("Review round" brief) and pushes `reviews/step-NN-review-K.md` to `main`.
2. The coordinator brings design choices to the owner, with options and a recommendation, and records each answer in INDEX's Decisions on `main`.
3. One fix agent writes the findings and decisions into the PR ("Fix round" brief). The coordinator records the IDs and the fix's own choices in Decisions; those choices are approved by the owner through the PR.
4. Since 2026-12-04, follow "Review process" in `coordinator-briefs.md`: graded findings, short records, a focused check after a wording-only fix, a design-only review before a heavy step. Repeat until no blocking finding is left. Then bring the PR to the owner. The owner approves the PRs of steps 01, 02, 03, 50 and 55; no agent merges without that.
5. After approval: merge with a merge commit, mark the step `done`, check INDEX on `main` keeps its Decisions, delete the merged remote branch and finished worktrees, and start the next step.

## What comes next

1. Step 55: the nits' fix (running), then the owner's approval of PR #3; repeat until clean, then PR #3 to the owner.
2. Step 03 (freeze the contracts) depends on 55. Then follow the order in `INDEX.md`.

## Rules that hold for every agent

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
