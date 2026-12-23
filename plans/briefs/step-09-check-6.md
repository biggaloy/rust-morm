# Brief: step 09, focused check 6 (fix 5)

Done: `reviews/step-09-check-6.md` at `2b7fc33`, S9-20 and S9-21 block, S9-22 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-09-check-6.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 09's fix 5 on PR #16 (repo `biggaloy/rust-morm`, branch `step-09-validation`, head `17d9c0a`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 5 changed.

Scope: `git diff f243637 origin/step-09-validation`. Read `plans/reviews/step-09-check-5.md`, INDEX Decisions "Step 09's check 5 choices" and `plans/briefs/step-09-fix-5.md` on origin/main, and the PR body's section for this round.

Check, grading every finding *blocks* or *nit*:

- S9-18 (a) as decided: on 18.6 and 17.11, every default Postgres reads as a whole literal or whole cast, however wrapped in parentheses or comments, is checked against the rules; text inside comments is never read; partial parentheses leave a default unchecked as before. Look for a wrapping or comment form that still slips through, and for a false refusal.
- S9-17 as decided: `OPERATOR(..)` counts as an operator.
- The fix's choices 31 to 33 are sound.
- The fix's note: a default ending in a `--` comment would comment out the rest of a line if a later step writes it into DDL on one line. Name the step(s) whose text writes column defaults into DDL and say whether that text already guards against this; if not, say what it must say.
- Checks: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #16 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S9-8, S9-9, S9-19). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-09-check-6.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S9-20`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, the DDL step's answer, and whether PR #16 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. If the DDL step's text lacks a guard, write it into that step's text (a plan edit with an INDEX entry) before merging.
2. Nothing blocking: the coordinator merges PR #16 (merge commit, `--match-head-commit` with the full SHA), marks step 09 done, deletes the branch, regenerates `decisions_by_step.md`; then starts step 13.
