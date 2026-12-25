# Brief: step 30, focused fix 6 (Q6 and room for step 41)

Done: head `09a9041`, CI green, step 41 narrowed to 172,590, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-30-schema-diff` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 30's fix round 5" and "Step 30's fix 5 question and step 41's room" (2026-12-25) on origin/main. Work on `step-30-schema-diff` (PR #34, head now `c538eb1`; `git push origin HEAD:step-30-schema-diff`, no force). If step 14's PR #35 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

- **Q6 (a):** for a stored-value setting, `migrate` and `rollback` give the latest value the ledger holds for it, from any migration and either command, so a chain of identity changes on one column under `rollback --to` never reuses a key; a clause each in steps 33 and 34's text (R-0598, R-1098 or the requirement on giving values) with their test obligations in existing T- text; the op side in step 30 if anything changes there, with a test of the chain (off, on, off again, `rollback --to` the first).
- **Room for step 41 (owner's choice):** step 41 reads all of step 30's file and is at about 179,880 of 180,000 once PRs #34 and #35 both merge. Read step 41's text and narrow its Reads list to the parts of step 30 (and of any other step it reads whole) that its text actually relies on, through `write_reads.py`, as step 29's part was narrowed; trim redundant text it reads where meaning isn't lost. Say, for each part dropped, why step 41 doesn't need it. Aim for a margin of at least 3,000 tokens on the tree merged with `step-14-statements`. If narrowing can't reach that without step 41 losing something it needs, stop and report the options (including splitting step 41) instead.

No new IDs unless unavoidable (then R-1315, T-0349; step 14 adds none). Step text changes in the step files and `manifest.json` (`text` and `block`); `check_step_refs.py` must pass.

Keep the PR body short: a section for this round, your own choices continuing from 39, and mark Q6 answered. Before reporting: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, what step 41 no longer reads and why, step 41's figures (this branch and merged with step 14's), changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (focused on fix rounds 5 and 6; the last review, also checking step 41 still reads everything it needs); then focused checks only; then the coordinator merges.
