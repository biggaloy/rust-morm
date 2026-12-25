# Brief: step 30, focused fix 7 (review 3's S30-25 to S30-29)

Done: head `18207fa`, CI green, IDs changed in steps 30, 32, 33, 34, 41, one question, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-30-schema-diff` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-30-review-3.md` and INDEX Decisions "Step 30's review 3" and "Step 30's review 3 choices" (2026-12-25) on origin/main. Work on `step-30-schema-diff` (PR #34, head now `09a9041`; `git push origin HEAD:step-30-schema-diff`, no force). If step 14's PR #35 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. This is a focused fix.

- **S30-28 (a):** dropping or creating the table or column a stored-value setting names records an empty value for that setting (in the ledger, as a value is recorded), so a later `add_identity` on a new object of the same name starts fresh; the op side in step 30, the commands in steps 33 and 34's text; tests on Postgres 15 to 18 (drop and re-create the table, and the column, then add identity: no old grants, no refusal over a dropped role, keys start fresh).
- **S30-25:** step 41's R-1195 and T-0272 say identity added to a partitioned table's column is refused on 15 and 16 (as R-1199 says), deploying as on a plain table on 17 and 18.
- **S30-26:** apply the S30-20 (b) rule to taking a partitioned identity back to `serial` (R-1199's op as a down): that down has no partitioned check on 15 and 16 if a CI test on 15 and 16 proves it restores the earlier state; otherwise refuse the up there; README and T-0274 say what holds.
- **S30-27:** R-0598 and R-1098 say the recorded values outlive their migration's rollback and re-run, and what orders "latest" (the ledger's order of record).
- **S30-29 (nit, cheap):** correct the stale PR body records.

No new IDs. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at 172,590 here).

Keep the PR body short: a section for this round, your own choices continuing from 41. Before reporting: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, step 41's figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 7; nothing blocking: the coordinator merges PR #34 (merge commit, full head SHA), marks step 30 done and deletes the branch.
