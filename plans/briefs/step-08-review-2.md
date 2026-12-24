# Brief: step 08, review 2

Done: `reviews/step-08-review-2.md` at `13e783f`, S8-11 and S8-12 block, no nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-08-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 08 (group declarations and masks), PR #31 (repo `biggaloy/rust-morm`, branch `step-08-groups`, head `7bca89d`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 0aa01ff origin/step-08-groups`, leaving out what the merge of main brought in). Read `rules.md`, `contracts.md` (or the sections step 08's Reads list names), step 08's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-08-review-1.md`, INDEX's step 08 Decisions entries (from "Step 08 built" to "Step 08's review 1 choices"), `plans/briefs/step-08-fix-1.md`, and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's S8-1 to S8-7 and the owner's answers fixed as decided. Above all: no mask can grant a field its groups don't cover, and nothing lets one app's groups or masks act on another app's models. Look hard at choice 13 (a model whose `Global` is `()`, including one with no groups, takes a group from any `groups!`, setting nothing): say whether that can ever grant access or hide a mistake a user would want caught, and whether R-0281's forms and the `|` operator (choice 11, the hidden `__with_global`) keep apps apart.
- The narrowed proof 3 sentence, the "Groups (step 08)" section of `contracts.md`, and T-0336's new text say what the code does and nothing more.
- Step 41's section reads (`write_reads.py`): it still reads every part of `contracts.md` it needs (check what it skips: the groups section, morm-admin layout, the untitled heading) and `budget.py` passes at 179,964 of 180,000; say whether step 14's new skip is right.
- The README notices (not enforced yet; sudo on every model) are loud and accurate, with "use this when" lines.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 08 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`, `check_proofs_split.py`; CI green on the head; PR #31 merges cleanly with origin/main (steps 29 and 56 are being built beside it); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S8-8 to S8-10). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-08-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S8-11`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #31 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking, then review 3 only if needed; then the coordinator merges (step 08 isn't one the owner approves).
