# Brief: step 28, focused check 6 (fix 5)

Done: `reviews/step-28-check-6.md` at `f484175`, S28-26 and S28-27 block, no nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-check-6.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 28's fix 5 on PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `3cbfb97`). You did not write it. This is a short focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 5 changed.

Scope: `git diff 98cd85d origin/step-28-manifest`. Read `plans/reviews/step-28-check-5.md`, INDEX Decisions "Step 28's check 5 choices", `plans/briefs/step-28-fix-5.md` on origin/main, R-0046 on the branch, and the PR body's "Focused fix 5" section (choices 36, 37).

Check, grading every finding *blocks* or *nit*, on real cargo:

- S28-23 (a): a required `dep/feature` whose key another member uses for a different crate is refused before cargo runs, naming both members, the key and the crates; the same crate under the same key (including different but compatible version requirements, choice 36's untested claim: try `serde = "1"` beside `serde = "1.0.200"`) is not refused; the misleading marker-lines hint no longer appears for a resolver error.
- S28-24: the new test proves choice 35.
- The README notices and R-0046 say what the code does and nothing more.
- Checks: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `3cbfb97` (both runs); PR #29 merges cleanly with origin/main and `budget.py` passes on the merged tree.

Don't re-litigate settled owner decisions or raise queued nits (S28-8, S28-9, S28-20, S28-21, S28-25). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-check-6.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S28-26`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done, deletes the branch and starts step 56.
