# Brief: step 05, focused fix 5 (check 4, the owner's answer)

Done: option (a) built, head `f1eb18d`, CI green, R-0201 reworded, no new IDs, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-05-model-types` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 4 of PR #14 (step 05, branch `step-05-model-types`, head `fc05530`) is in: `plans/reviews/step-05-check-4.md` on origin/main. The owner chose option (a) for the open question: read INDEX Decisions "Step 05's focused check 4" and "Step 05's check 4 choice" (2026-12-17). Work on `step-05-model-types` (`git checkout -B s05-fix5 origin/step-05-model-types`, `git push origin HEAD:step-05-model-types`, no force). This is a small, focused fix.

- **S5-21 and S5-20 (option a):** a `Vec<u8>` (and `Option<Vec<u8>>`) compiles only on `bytea` in any spelling, a domain over `bytea` if step 05 can tell one apart (if it can't from the `sql` text alone, say so and treat an unrecognised `sql` as refused), or an integer array the integer rules recognise; any other `sql` is a compile error naming the field and saying what to write instead (for example "use `int2[]` or `bytea`"). A `Vec<u8>` on `bytea` keeps no shape CHECK; one on an integer array keeps its range and shape CHECKs. trybuild cases for `_int2`, `_int4`, `text`, `jsonb`; a real-server test (18.6 and 17.11) that each accepted form reads `{1,2}`/`\\x0102` and `{}` back.
- **Plan text:** reword R-0201 (or whichever ID holds the `Vec<u8>` rule) to say this; changed IDs listed; `manifest.json` and `coverage.md` in step; no new IDs. Merge `origin/main` in if the PR no longer merges cleanly (take main's `decisions_by_step.md` and regenerate).

Keep the PR body short: a section for this round, own choices continuing from 27. Before reporting: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of this fix only; nothing blocking: the coordinator merges PR #14, marks step 05 done, deletes the branch.
