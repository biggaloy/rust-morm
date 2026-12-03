# Brief: PR #5, step 50's subheadings

Done: at `d91c121`, 2026-12-04, no step over the cap. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/plan-context-budget` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #5 (branch `plan-context-budget`, head `1f338e9`) left step 14 over the 180k-token cap (215.8k), because it reads step 50 whole for four README notices. The owner chose (b): read INDEX Decisions "Step 14's budget (2026-12-04)" on origin/main. Work on `plan-context-budget` (`git checkout -B cb-fix-3 origin/plan-context-budget`, `git push origin HEAD:plan-context-budget`, no force).

- Give step 50's README section subheadings that group its notices, without changing any requirement's text, block or order; only new heading lines are added. Show by `check_moves.py origin/main` that every ID's text and block hash is unchanged and that the only frame change is the new headings.
- Point steps 14 and 20, and every other step that reads step 50 for part of it, at only the parts they rely on (the `NN-name.md › <heading>` form). Keep `check_step_refs.py` at 0 gaps.
- Re-measure with `budget.py`; put the table in the PR body. If any step is still over the cap, say so as an open question; don't change requirement text.

Run every check on the final head (`check_proofs_split.py`, `check_moves.py origin/main`, `check_coverage.py` plain, with `--code` and per step, `decisions_by_step.py`, `check_step_refs.py`, `budget.py`), and update the PR body (short). Your own choices continue from 29. CI green on your final head, waited for. Push at least every 15 minutes and before any long run.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, the token table's summary, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file. Then review 2 (the cap's check), graded; nits to `plans/backlog.md`.
2. Then PR #5 to the owner. Never merge without the owner's approval.
