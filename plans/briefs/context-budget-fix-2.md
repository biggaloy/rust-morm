# Brief: PR #5, cross-step reads

Done: at `1f338e9`, 2026-12-04, step 14 over the cap. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/plan-context-budget` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #5 (branch `plan-context-budget`, head `5d7b7f3`) raised one open question, answered by the owner: option (a). Read INDEX Decisions "Cross-step reads (2026-12-04)", "The review cap (2026-12-04)" and "Power-cut safety (2026-12-04)" on origin/main. Work on `plan-context-budget` (`git checkout -B cb-fix-2 origin/plan-context-budget`, `git push origin HEAD:plan-context-budget`, no force).

- **The rule:** `rules.md` (lines 3 and 47 and "Keeping sessions small") and the step-agent and review briefs in `plans/coordinator-briefs.md` say a step's Reads list may name another step's file, or named parts of it, and that a session reads those too; `budget.py` counts them.
- **The sweep:** find every place in any step file that relies on another step's text (for example "as step N states", "step N's", or an ID defined in another step), and add that step's file (or the part, if a part is clearly enough) to the Reads list. Steps 14 and 20 each get the other's file. List every reference you found and what you added, in the PR body; make `decisions_by_step.py` or a new check confirm no step names another step's text that its Reads list doesn't include.
- **Restore** the `proofs.md` sections the first version cut from steps 14 and 59 only to fit the old window ("Step 55: proofs 13 to 18", proof 13 and proof 15 for 14; "Step 55: proofs 13 to 18" for 59).
- **Re-measure** with `budget.py` and put the table in the PR body. If any step goes over the 180k-token cap, say so as an open question; don't split it.

Run every check on the final head (`check_proofs_split.py`, `check_moves.py origin/main`, `check_coverage.py` plain, with `--code` and per step, `decisions_by_step.py`, `budget.py`) and put their output in the PR body, kept short. Your own choices continue from 20. CI green on your final head, waited for. Push at least every 15 minutes and before any long run.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, the token table's summary, the sweep's list, your own choices, open questions, leftovers.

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
