# Brief: step 06, focused fix 3 (review 3's open question)

Done: the open question built, head `95cd43f`, CI green, R-0367 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #17 (`plans/reviews/step-06-review-3.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 06's review 3" and "Step 06's review 3 choice" (2026-12-23). Work on `step-06-bases-indexes` (head now `738a059`; `git push origin HEAD:step-06-bases-indexes`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **The open question (a), widened:** an integer literal default on an `Option`, `OrDefault` or `db_set` field is checked against its integer column's range at compile time, in every form Postgres reads as an integer (plain, signed, the exponent form such as `1e10`), and against an unsigned field's range CHECK (`-1` on `Option<u8>`). Fractions on integer columns are left to Postgres (it rounds them). trybuild cases for `100000` on `Option<i16>`, `1e10` on `Option<i32>`, `-1` on `Option<u8>` and `100000` on a `db_set` `i16` field; a pass case at each type's bounds.
- **S6-14 and S6-16** are queued; don't fix them.
- **Plan text:** R-0367 (step 04) wording only if this needs it; no new IDs. Step 09 (PR #16) may merge first; take main in if it does, keeping both sides in `expand.rs`, both `lib.rs` files and `model_core.rs`.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (keep `contracts.md` unchanged unless you must), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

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
2. A focused check of this fix; nothing blocking: the coordinator merges PR #17, marks step 06 done and deletes the branch.
