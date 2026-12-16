# Brief: step 04, fix round 6 (S4-25)

Started 2026-12-10, done 2026-12-16 at `a65e154` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 2 of PR #8 (step 04, branch `step-04-model-core`, head `8b28c80`) is in: `plans/reviews/step-04-check-2.md` on origin/main. The owner chose S4-25 (a): read INDEX Decisions "Step 04's focused check 2" and "Step 04's S4-25" (2026-12-10) on origin/main. Work on `step-04-model-core` (`git checkout -B s04-fix6 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force).

- **S4-25 (a):** for a field that doesn't hold the literal, the float rounding check takes the rounding from the type's `SqlType::CAST` (`float4` or `float8`) instead of from `DefaultLiteral`; a `ui/pass` case with the review's `Meters(f64)` as `Option<Meters>` with `not_null` on `double precision` and on `real`, and as `db_set` on `double precision`; the refusals S4-22 added for morm's own types still hold; correct choice 50 in place in the PR body.
- Change nothing else. S4-26 is queued.
- **Checks:** `budget.py` passing; don't grow what step 14 reads (`contracts.md` and the parts of steps it reads).

Don't merge PR #9 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. Your own choices continue from 52. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut may come at any moment: push after every finished edit and at least every 10 minutes.

Report: head, CI, check results, what changed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of `8b28c80`..head against S4-25; output `plans/reviews/step-04-check-3.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first and keeps `budget.py` passing), marks step 04 done and deletes the branch.
