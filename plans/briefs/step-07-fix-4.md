# Brief: step 07, focused fix 4 (check 4's S7-12, step 17's text)

Done: head `6fe5b27`, CI green, R-1301 and T-0337 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-07-views` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 07's check 4 choice" (2026-12-24) and the review it names on origin/main. Work on `step-07-views` (head now `6afd174`; `git push origin HEAD:step-07-views`, no force). If the other PR beside you (#29 or #30) has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides, and keep `budget.py` passing (step 41 at 179,953 of 180,000). This is a focused fix.

Check 4 is `plans/reviews/step-07-check-4.md`. This is a plan-text fix; no code should change.

- **S7-12:** R-1301 (step 17) says `OrDefault<T>` parses strictly whenever `T` does, through the same strict path (`Body`/`ExactShape`), in an `input` view, a model's `Deserialize` and a column set's. T-0337 adds `OrDefault<Decimal>` and `OrDefault<Option<Decimal>>` fields, one in a flattened set, in a model with `deserialize` and in an `input` view, each refusing a JSON float, reading a string exactly, taking an integer and round-tripping.

No new IDs. Step text changes in the step files and `manifest.json` (`text` and `block`), and `coverage.md` if needed.

Keep the PR body short: a section for this round, your own choices continuing from 26. Before reporting: `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check; nothing blocking: the coordinator merges (merge commit, full head SHA).
