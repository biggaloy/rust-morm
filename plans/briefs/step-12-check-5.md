# Brief: step 12, focused check 5 (fix 4)

Done: `reviews/step-12-check-5.md` at `434ff98`, nothing blocks; PR #23 merged at `5cedfcb`, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 12's fix 4 on PR #23 (repo `biggaloy/rust-morm`, branch `step-12-hold-pooler`, head `cac4497`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 4 changed.

Scope: `git diff 41b2551 origin/step-12-hold-pooler`. Read `plans/reviews/step-12-check-4.md`, INDEX Decisions "Step 12's check 4 choice" and `plans/briefs/step-12-fix-4.md` on origin/main, R-1303 on the branch, and the PR body's "Fix round 4" section.

Check, grading every finding *blocks* or *nit*:

- S12-16 (a) as decided: on 18.6 and 17.11, a listener following the README's order (reconnect with `listen()`, reload, read) never takes a worker's `ConnectionLost`; the worker's next statement after an unreported loss always returns `ConnectionLost`; a held advisory lock or session state is never lost silently, in any order of listener, `listen()`, worker and cut-offs you can find. Rerun probes H, I and J.
- No notification is missed when following the README's order, and a listen-only hold no longer gets an extra `ConnectionLost`.
- The fix's choices 23 and 24 are sound.
- R-1303's wording and the README say what the code does.
- Checks: `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); PR #23 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S12-7, S12-8, S12-15). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. Don't work around the worktree guard or any denial; report it.

Read-only on the PR branch. The only output is `plans/reviews/step-12-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S12-18`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #23 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #23 (merge commit, `--match-head-commit` with the full SHA), marks step 12 done and deletes the branch.
