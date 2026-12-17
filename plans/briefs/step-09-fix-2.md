# Brief: step 09, focused fix 2 (review 2, the owner's answers)

Done: S9-10, S9-11 and the open question fixed, head `b16ba92`, CI green, no ID changes, 2026-12-18. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #16 (step 09, branch `step-09-validation`, head `89823d0`) is in: `plans/reviews/step-09-review-2.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 09's review 2" and "Step 09's review 2 choices" (2026-12-17). Work on `step-09-validation` (`git checkout -B s09-fix2 origin/step-09-validation`, `git push origin HEAD:step-09-validation`, no force). This is a focused fix.

- **S9-10:** every literal `default` the macro reads is checked against the field's own rules as Postgres would store it: quoted literals (`'0'`, `'NaN'`), list literals (`'{}'`, `'{a,b}'`), `bytea` literals (hex and escape forms) and plain numbers on a text field (`5`). Where the macro can't count a list or `bytea` literal for certain, it refuses the pairing at compile time saying why. Keep defaults the macro can't read at all (`now()`) unchecked, as the README already says. trybuild cases for each of the review's examples.
- **S9-11:** a `len` whose lower bound exceeds a `varchar(n)` column's `n` is a compile error.
- **Choice 14:** confirmed by the owner; `len` stays allowed on `citext`. Mark it so in the PR body.
- **The open question (a):** `len` and `choices` on a `String` over types morm knows rewrite text are refused at compile time: `jsonb`, the one-byte `"char"`, and `name` (cut to 63 bytes); kept on `json` and types morm doesn't know, with a README line saying a rule checks the text as the app sends it, and that domains and collations aren't seen without `db_check`. trybuild cases.
- **Plan text:** wording only as far as these require; changed IDs listed; `manifest.json` and `coverage.md` in step; **no new IDs**. Keep `contracts.md` unchanged (step 41 is at 99% of the cap). Merge `origin/main` in if the PR no longer merges cleanly.

Keep the PR body short: a section for this round, own choices continuing from 17. Before reporting: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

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
2. Review 3 (a check, scope `89823d0`..head); after that, focused checks only. Then the coordinator merges PR #16, marks step 09 done and deletes the branch.
