# Brief: step 29, focused fix 4 (check 4's S29-21, S29-22)

Done: head `3728c59`, CI green, R-0546 and R-0595 changed, 2026-12-25. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-29-schema-ir` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-29-check-4.md` and INDEX Decisions "Step 29's focused check 4" and "Step 29's check 4 choices" (2026-12-24) on origin/main. Work on `step-29-schema-ir` (PR #32, head now `3f8e153`; `git push origin HEAD:step-29-schema-ir`, no force). If step 56's PR #33 has merged into main, take `origin/main` in first (merge, never rebase), resolving `ci.yml`, `repo_policy.rs` and `README.md` by keeping both sides, and regenerate `decisions_by_step.md`. Keep `budget.py` passing. This is a small, focused fix.

- **S29-21 (a):** add `("client_encoding", "UTF8")` to `catalog::PINNED`, restored like the rest; a test that a schema named `Ã©` and one named `café` both read right under a session `client_encoding = LATIN1`, and the session's value is back afterwards; R-0546 lists it (step file and `manifest.json`). Keep choice 20's UTF-8 check as a backstop.
- **S29-22:** R-0595 (step 32) says that on a timeout or Ctrl-C `makemigrations` aborts the spawned task (`JoinHandle::abort()`), awaits its handle, then awaits `Scratch::finish()`; step file and `manifest.json`.
- **S29-23 (nit, cheap):** `Scratch::sweep`'s rustdoc says what can leave a database, as R-0543 now does.

No new IDs. Keep the PR body short: a section for this round, your own choices continuing from 21. Before reporting: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. Don't start subagents of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 4; nothing blocking: the coordinator merges PR #32 (merge commit, full head SHA), marks step 29 done and deletes the branch.
