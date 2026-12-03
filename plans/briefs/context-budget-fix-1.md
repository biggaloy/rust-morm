# Brief: PR #5, undo the step splits and fix the review

Done: fixed at `5d7b7f3`, 2026-12-04. Started 2026-12-04 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/plan-context-budget` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #5 (branch `plan-context-budget`, head `43cfcad`) restructured the plan for the context budget. Its review is in: `plans/reviews/context-budget-review-1.md` on origin/main (`c784df9`), CB1 to CB10. The owner then chose to **undo the step splits** (INDEX Decisions "The context budget, after PR #5's review (2026-12-04)" on origin/main): read that, "The context budget (2026-12-04)", "The review process (2026-12-04)" and the review first. Work on `plan-context-budget` (`git checkout -B cb-fix origin/plan-context-budget`, `git push origin HEAD:plan-context-budget`, no force).

- **Undo (c).** Steps 14, 20, 41, 50 and 59 go back to whole files and steps 61 to 68 go: the step files, `manifest.json`, `coverage.md`, INDEX's step table, order and "Can run beside" lists, `rules.md`'s split-number rule and the owner's approval of 67 and 68 all return to what `origin/main` has, except that each of the five keeps one Reads list, the union of its parts' lists without repeats. Show by `check_moves.py` against `origin/main`'s manifest that every R- and T- ID is back in its original step with the same text and block hashes, and that frame lines match (CB9).
- **Keep (a) and (b):** the `proofs.md` split and every step's Reads list, and `rules.md`'s and the briefs' reading rule.
- **The window:** set `budget.py` to a 1M-token window (30% is 300k) with the 40% margin, as the owner's choice implies; re-measure every step and put the table in the PR body. If any step is still over, say so as an open question; don't split it. Make `budget.py` pass on the head (CB9).
- **The checker change (choice 6):** with no splits, say whether it's still needed. If not, revert it; if it is, keep it and add CB2's check (a referenced ID must be one the step can read).
- **What still applies from the review:**
  - **CB6:** state in `rules.md` or the budget's notes that the budget leaves room for what a session spends before reading the plan (system prompt, tools, the brief), and that step 03's real session calibrates the token estimate.
  - **CB7:** make `decisions_by_step.py` check per step.
  - **CB8:** let step 03 read INDEX's "Steps" and "Order".
  - **CB9:** remove the committed `.pyc` files.
  - **CB10:** the spares' table's upkeep rule moves back to `proofs.md`, or is dropped if nothing needs it now; say which.
  - CB1 and CB3 to CB5 go away with the splits; confirm each.

Run every check the PR has (`check_proofs_split.py`, `check_moves.py`, `check_coverage.py` plain, with `--code` and per step, `decisions_by_step.py`, `budget.py`) on the final head and put their output in the PR body. Keep the PR body short: a summary, the token table, the checks, your own choices numbered from 12, open questions. CI green on your final head, waited for.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, the token table's summary, one line per CB finding, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file. A full review (it's the last before the owner), graded; nits batched.
2. Then PR #5 to the owner. Never merge without the owner's approval.
