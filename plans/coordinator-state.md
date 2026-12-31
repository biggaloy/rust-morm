# Coordinator state

Read this first when resuming. It's what the coordinating session needs that isn't in `plan-approved/INDEX.md`. The coordinator updates and pushes it after each milestone. Agent briefs to reuse are in `coordinator-briefs.md`.

**Last updated:** 2026-12-31: steps 01–14, 28–31, 55 and 56 done; step 15 needs fix 3 after an owner choice on S15-19 (head `ffb7e93`); step 32 in review 3 (head `5c199f64`).

## Where things stand

- **Steps done:** 01 (PR #1, merged `ccd4413`), 02 (PR #2, merged `34c81aa`), 03 (PR #7, merged `59f7c49` on 2026-12-09, after one deep review, two more reviews and a focused check) and 55 (PR #3, merged `0bcad8d` on 2026-12-04, after forty-one review rounds), all approved by the owner.
- **Steps 04 and 10** (wave 5, side by side). **Step 04:** PR #8 at `d398a2b` (INDEX Decisions "Step 04 built"); the owner answered its two questions (INDEX Decisions "Step 04's questions"). Review 1 is in (INDEX Decisions "Step 04's review 1"): S4-1 to S4-9 block. The owner took every recommendation (INDEX Decisions "Step 04's review 1 choices"). Fix round 1 landed at `9576213` (INDEX Decisions "Step 04's fix round 1 landed"). The owner answered questions 3 and 4. Fix round 2 landed at `dc2ddc4` (INDEX Decisions "Step 04's fix round 2 landed"). The owner answered question 5 (b). Review 2 is in (INDEX Decisions "Step 04's review 2"): S4-11 to S4-14 block. The owner chose S4-12 (a), S4-14 (b). Fix round 3 landed at `dfb1e05` (INDEX Decisions "Step 04's fix round 3 landed"). Review 3 is in (INDEX Decisions "Step 04's review 3"): S4-16 to S4-19 block. The owner took every recommendation (INDEX Decisions "Steps 04 and 10, review 3 choices"). Fix round 4 landed at `7d7861a` (INDEX Decisions "Step 04's fix round 4 landed"). The owner chose question 7 (a). The focused check is in (INDEX Decisions "Step 04's focused check"). Fix round 5 landed at `8b28c80` (INDEX Decisions "Step 04's fix round 5 landed"). Focused check 2 is in (INDEX Decisions "Step 04's focused check 2"): S4-25 blocks. The owner chose S4-25 (a). Fix round 6 landed at `a65e154` (INDEX Decisions "Step 04's fix round 6 landed"). Merged 2026-12-16 as `5630956` (PR #8). Step 04's next free IDs: R-1302, T-0338. **Step 10:** PR #9 at `ba6329b` (INDEX Decisions "Step 10 built"). Review 1 is in (INDEX Decisions "Step 10's review 1"): S10-1 to S10-12 block. The owner answered its three questions. Fix round 1 landed at `89443c0` (INDEX Decisions "Step 10's fix round 1 landed"). Review 2 is in (INDEX Decisions "Step 10's review 2"): S10-15, S10-16 block. The owner chose S10-15 (b). Fix round 2 landed at `208853e` (INDEX Decisions "Step 10's fix round 2 landed"). Review 3 is in (INDEX Decisions "Step 10's review 3"): S10-18 to S10-21 block. The owner took every recommendation. Fix round 3 landed at `6126860` (INDEX Decisions "Step 10's fix round 3 landed"). The focused check is in (INDEX Decisions "Step 10's focused check"): S10-24 blocks. The owner chose S10-24 (a) and narrowing step 14's reads. Fix round 4 landed at `24c49df` (INDEX Decisions "Step 10's fix round 4 landed"; step 14 at 169.6k). Focused check 2 is in (INDEX Decisions "Step 10's focused check 2"): S10-27 and S10-28 block. The owner took S10-27 (a) and S10-28 now. Merged 2026-12-16 as `c20c02d` (PR #9). Step 14 is at 179,998 of 180,000: the second of PRs #8 and #9 to merge must keep `budget.py` passing. Step 10's IDs from R-1350, T-0370. Step 04's IDs from R-1297, T-0336. Each then goes through the review cap; neither needs the owner's approval to merge. Step 03's history is in INDEX Decisions from "Step 03's questions (2026-12-09)" to "Step 03 approved and merged".
- **Step 05:** done. PR #14 merged 2026-12-17 as `a5712f9` after three reviews and focused checks 4 and 6 (INDEX Decisions from "Step 05 built" to "Step 05's focused check 6 and merge"). S5-23 (an `Option` behind a type alias read as not nullable; step 04's code): the owner chose (a); step 06 fixes it first.
- **Step 11:** done. PR #15 merged 2026-12-17 as `8c8480d` after three reviews and focused check 4 (INDEX Decisions from "Step 11 built" to "Step 11's focused check 4 and merge").
- **Step 09:** done. PR #16 merged 2026-12-23 as `5763f97` after three reviews and focused checks 4 to 8 (INDEX Decisions from "Step 09 built" to "Step 09's focused check 8 and merge").
- **Step 06:** done. PR #17 merged by the owner 2026-12-23 after three reviews, focused checks 4 to 8 and a take-in of main (INDEX Decisions from "Step 06 built" to "Step 06 merged").
- **Step 12:** done. PR #23 merged 2026-12-23 as `5cedfcb` after three reviews and focused checks 4 and 5 (INDEX Decisions from "Step 12 built" to "Step 12's focused check 5 and merge"). R-1303 and R-1304 added.
- **Dependabot PRs #18 to #22:** done 2026-12-23: #18, #20, #21 merged; #19 and #22 replaced by #25 and #26 (merged) and closed. Serde minimum 1.0.230 merged as PR #28.
- **Nightly:** failing since 2026-12-07; check the latest nightly run on every heartbeat (`gh run list --workflow nightly.yml -L 1`). Step 12's nightly fix done: PR #27 (head `72c92d5`; workflows lacked the restart command). Focused check done (nothing blocks; S12-18 to S12-20 nits). PR #27 merged by the owner 2026-12-23. The audit and deny failures clear with the serde_json PR and step 13's chrono change.
- **Step 13:** done. PR #24 merged 2026-12-23 after three reviews, fix rounds 1 to 5 and focused checks 5 and 6 (INDEX Decisions from "Step 13 built" to "Step 13's focused check 6 and merge"). New IDs R-1305, R-1306, T-0339, T-0340.
- **Step 07:** done. PR #30 merged 2026-12-24 as `5d94dfd` after review 1, fix rounds 1 to 4, review 2 and focused checks 4 and 5 (INDEX Decisions from "Step 07 built" to "Step 07's focused check 5 and merge"). New IDs R-1307, T-0341, T-0342.
- **Step 08:** done. PR #31 merged 2026-12-24 after review 1, fix rounds 1 and 2, review 2 and focused check 3 (INDEX Decisions from "Step 08 built" to "Step 08's focused check 3 and merge"). Step 41 now reads contracts.md by section (179,964 of 180,000).
- **Step 28:** done. PR #29 merged 2026-12-24 as `2f0b5e0` after three reviews, fix rounds 1 to 6 and focused checks 5 to 7 (INDEX Decisions from "Step 28 built" to "Step 28's focused check 7 and merge").
- **Step 29:** done. PR #32 merged 2026-12-25 as `c1f1f4d` after three reviews, fix rounds 1 to 4 and focused checks 4 and 5 (INDEX Decisions from "Step 29 built" to "Step 29's focused check 5 and merge").
- **Step 30:** done. PR #34 merged 2026-12-25 as `16427e4` after three reviews, fix rounds 1 to 7 and focused checks 4 to 6 (INDEX Decisions from "Step 30 built" to "Step 30's focused check 6 and merge").
- **Step 31:** done, PR #39 merged as `2ddb2dc` on 2026-12-27.
- **Step 32:** built in part, PR #41 (head `4d61ef9`, CI green); the owner answered its four questions. Part 2 done (head `d40d8da`); the owner chose Q5 (a). Part 3 done (head `29418df`); owner chose Q6 (a). Part 4 (Q6 (a)) done (head `16f6ecd`). Review 1 found S32-1 to S32-11 (owner answered S32-3, 4, 8, 10). Fix round 1 done (head `7e08324`, CI green, no new IDs). **Waiting on the owner:** Q7, an enum's added label refused until step 51 (a, recommended) or built here (b). Review 2 found S32-21 to S32-26 (none needs the owner). Fix round 2 done (head `5c199f64`, CI green). **Waiting on the owner:** Q8, a hand-written `NOT VALID` constraint refused when the synthetic rows break it: (a) skip constraint errors in the proof's update (recommended), (b) keep the refusal with a README notice. **Running:** review 3, the last, `briefs/step-32-review-3.md`.
- **Flaky test fix:** done, PR #42 merged 2026-12-27 (a race in the test).
- **Step 15:** built in part, PR #40 (head `8ca69b0`, CI green); the owner answered its four questions. Part 2 done (head `13d75cc`). Review 1 done (S15-1 to S15-7; owner: refuse None keys, tuple with field names). Fix round 1 done (head `907a53a`); owner chose S15-11 (b). S15-11 (b) built (head `c9d7256`). Review 2 found S15-13, S15-14 (owner: least(); look up types at connect). Fix 2 done (head `ffb7e93`, new T-0349); owner chose (a) on its question. Focused check 3 found S15-19 to S15-23 (`reviews/step-15-check-3.md`). The checker confirmed S15-19's costs (`7fbaf89`). **Waiting on the owner:** S15-19, how to stop the hang: (1) prepare and run through the driver, and with the caches off detect the driver's lookup, return an error and close the connection for model reads (recommended); (2) prepare and run everywhere, 4 or 5 more round trips on every caches-off read; (3) fix tokio-postgres. **Next:** fix 3 (all five, plus S15-26) and a focused check; then merge. Then 16 and 17.
- **Step 56:** done. PR #33 merged 2026-12-24 as `17c9ecf` after three reviews, fix rounds 1 to 4 and focused check 5 (INDEX Decisions from "Step 56 built" to "Step 56's focused check 5 and merge"). New IDs R-1308, T-0343 to T-0346.
- **Step 14:** done, PR #35 merged as `af4a655` on 2026-12-26.
- **PR body:** GitHub's limit is 262,144 bytes; older rounds are moved word for word to `reviews/step-55-pr-history.md` (moves at `19be048`, `b46a0ea`, `214744e`, `8b40835`). It grows about 10 KB a round, so a fix agent moves the oldest remaining rounds again when it passes about 240,000.
- **Token use, owner decisions (2026-11-25):** keep models in `plans/models/` (the EZ round's is in `plans/models/step-55/`), a fresh session at milestones, a wake-up (hourly, every 20 minutes since 2026-12-04), and the models and efforts in `coordinator-briefs.md` (Opus 5.5 medium for the coordinator, high for every agent). Since 2026-12-04 the "Review process" in `coordinator-briefs.md` replaces the full review after wording-only fixes with a focused check.
- **Disk:** agents' `target/` folders under `.claude/worktrees/` filled the disk on 2026-12-24; check `df -h .` on heartbeats and delete finished agents' `target/` folders when free space drops under 30 GB.
- **Step 41's budget:** about 172,781 of 180,000 once PRs #34 and #35 both merge (step 30's fix 6 narrowed its Reads); steps 32, 33, 34, 39, 40 and 60 are still read whole if more room is needed.
- **Next free IDs:** R-1316, T-0350 (step 15 holds them; step 32 adds none now). `check_coverage.py` requires IDs to be contiguous, so parallel steps can't hold separate ranges: give new IDs to one parallel step at a time, or have the second to merge renumber its new IDs.
- Step 55's open items, reviews and designs: `reviews/step-55-open-items.md`, `reviews/step-55-review.md` and `-review-2.md` to `-review-32.md`, `reviews/stale-statement-design.md`.

## How to resume after a restart

1. The owner starts `claude` in the parent folder, `neurobin`, which isn't a git repo: `cd` into `rust-morm` first, so that agents' worktrees are made in this repo. Read `plan-approved/INDEX.md` ("The coordinating session" and "Decisions since the split") and this file. Stay thin: don't read code or the frozen plan.
2. Set the wake-up again with `CronCreate`: cron `7,27,47 * * * *` (every 20 minutes), recurring, prompt as in `coordinator-briefs.md`. Check `CronList` first: reopening the same session brings it back, a fresh session doesn't. It expires after 30 days anyway. Last set: `649ead17`, 2026-12-31, expires 2027-01-30. Record the new ID and expiry here.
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

1. Steps 15 and 32 (in review, see above): finish the review cap; the coordinator merges. Then steps 16 and 17 (after 15) and 33 (after 32), one step at a time adding IDs.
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

- Dependabot opened PRs #6 and #10 to #13 (cargo updates: trybuild, bytes, tokio-postgres, syn 3.0.10, uuid). Owner decision 2026-12-16, done: all five reviewed and merged on 2026-12-16 (INDEX Decisions "Dependabot PRs merged"). The rule for later ones: an agent reviews each against the new main (rebased by Dependabot, CI green, changelog read, syn 3 ported if needed), and the coordinator merges the ones that pass; any that can't be made to pass go to the owner.
- Four collaborators have write access, and `main` needs no review. The owner may want to reduce that list.

## Housekeeping

- Agent worktrees and their local branches were removed after steps 01 and 02 merged, with the owner's go-ahead. `target/`, old scratch files and the merged remote branches were removed on 2026-11-13. After each future merge, delete the merged remote branch and the finished worktrees, as the owner asked.
