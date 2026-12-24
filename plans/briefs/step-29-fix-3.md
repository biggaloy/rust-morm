# Brief: step 29, focused fix 3 (review 3's S29-17, S29-18)

Done: head `3f8e153`, CI green, R-0543 and R-0595 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-29-schema-ir` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-29-review-3.md` and INDEX Decisions "Step 29's review 3" and "Step 29's review 3 choice" (2026-12-24) on origin/main. Work on `step-29-schema-ir` (PR #32, head now `6bf52ae`; `git push origin HEAD:step-29-schema-ir`, no force). If step 56's PR #33 has merged into main, take `origin/main` in first (merge, never rebase), resolving `ci.yml`, `repo_policy.rs` and `README.md` by keeping both sides, and regenerate `decisions_by_step.md`. Keep `budget.py` passing. This is a focused fix, mostly text.

- **S29-17:** R-0595 (step 32) tells `makemigrations` to use one `Scratch` for the whole run, call `Scratch::sweep()` at start, and await `Scratch::finish()` on every exit path including a panic (e.g. run the work in a spawned task, await its handle, then `finish`); R-0543 drops "which only a killed process leaves" and says what can leave one (a kill, a failed drop, a panic outside such a task) and that the sweep clears them. Step files and `manifest.json` (`text` and `block`).
- **S29-18 (docs):** `read_in`'s doc and its "use this when" line say a cancel (timeout, `select!`) leaves the pinned settings in force in the caller's transaction until it ends, so roll it back after a cancel.
- **Nits S29-19, S29-20 (cheap):** the reader returns an error instead of panicking on a non-ASCII name when the session's own `client_encoding` isn't UTF8; the test helper's doc says the reader test needs the `de_DE.UTF-8` locale.

No new IDs. Keep the PR body short: a section for this round, your own choices continuing from 19. Before reporting: `check_coverage.py --step 29 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. Don't start subagents of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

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
2. A focused check of fix 3; nothing blocking: the coordinator merges PR #32 (merge commit, full head SHA), marks step 29 done and deletes the branch.
