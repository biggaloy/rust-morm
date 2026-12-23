# Brief: step 09, focused fix 3 (review 3, the owner's answers)

Done: S9-12 to S9-14 fixed, head `1874312`, CI queued at hand-back, no ID changes, 2026-12-18. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #16 (step 09, branch `step-09-validation`, head `b16ba92`) is in: `plans/reviews/step-09-review-3.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 09's review 3" and "Step 09's review 3 choices" (2026-12-18). Work on `step-09-validation` (`git checkout -B s09-fix3 origin/step-09-validation`, `git push origin HEAD:step-09-validation`, no force). This is a small, focused fix.

- **S9-12 (a):** a default that casts a literal to the column's own type (`'x'::T`, `CAST('x' AS T)`, `T 'x'`, in any spelling of T the rules read) is read as the literal inside and checked as S9-10 does; any other cast beside a rule is refused at compile time saying why. trybuild cases, and the Postgres test gains `'{}'::text[]` and `'0'::integer`.
- **S9-13:** the `varchar(n)` length check reads `n` when a `COLLATE` clause follows. trybuild case.
- **S9-14:** a `min`/`max` bound finer than a `numeric(p,s)` column's scale (including a negative scale) is a compile error. trybuild cases for `numeric(5,1)` with `0.25` and `numeric(5,-1)` with `5.0`.
- **Plan text:** wording only if these need it; no new IDs; `contracts.md` unchanged. Merge `origin/main` in if the PR no longer merges cleanly.

Keep the PR body short: a section for this round, own choices continuing from 23. Before reporting: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, how each item was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of this fix; nothing blocking: the coordinator merges PR #16, marks step 09 done and deletes the branch.
