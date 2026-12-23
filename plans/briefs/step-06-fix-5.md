# Brief: step 06, focused fix 5 (check 5's wording finding)

Done: head `07cde0d`, CI green, wording only, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 5 of PR #17 (`plans/reviews/step-06-check-5.md` on origin/main) found the code ready and one wording finding, S6-19. Work on `step-06-bases-indexes` (head now `c172982`; `git push origin HEAD:step-06-bases-indexes`, no force). This is a wording fix only; no code behaviour changes.

- **S6-19:** R-0367's fraction clause contradicts R-0775. Reword it, in the step file and both the `text` and `block` of `manifest.json`, to the check's suggestion: "…where an integer column rounds it; on a `numeric` column with a scale R-0775 refuses it at compile time, and on one with no scale the range CHECK refuses the row." Make `int_range_check`'s doc comment and the PR body say the same.
- Merge `origin/main` in first only if the PR no longer merges cleanly.

Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Use a local branch name of your own.

Report: head, CI, check results, the new sentence, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of the sentence and CI only; nothing blocking: the coordinator merges PR #17, marks step 06 done and deletes the branch.
