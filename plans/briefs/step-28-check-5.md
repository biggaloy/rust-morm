# Brief: step 28, focused check 5 (fix 4)

Done: `reviews/step-28-check-5.md` at `cde71e9`, S28-23 and S28-24 block, S28-25 nit, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 28's fix 4 on PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `98cd85d`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 4 changed.

Scope: `git diff b926dfd origin/step-28-manifest`. Read `plans/reviews/step-28-review-3.md`, INDEX Decisions "Step 28's review 3 choices", `plans/briefs/step-28-fix-4.md` on origin/main, R-0046 on the branch, and the PR body's "Focused fix 4" section (choices 29 to 35).

Check, grading every finding *blocks* or *nit*, on real cargo:

- S28-16 (b): a crate that depends on morm only through another platform's dependency (cfg or triple) is refused before building, naming it and the platform; nothing valid on the host is refused.
- S28-17 (a): crates turned on by binaries' and examples' required features are listed with their features (choices 30 to 32: the workspace-level `--features` list and the extra refusal for a `dep/feature` key that is also a member's name are sound).
- S28-18: the README notice is loud, accurate and complete.
- S28-19: a proc-macro's dependencies aren't followed, and a model crate the app does link through a normal path is still listed even if a proc-macro also depends on it.
- Choice 35 (untested on its own): say whether it needs a test.
- R-0046's text says what the code does and nothing more.
- Checks: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `98cd85d` (both runs). Step 07's PR #30 has merged into main: say whether PR #29 still merges cleanly with origin/main and whether `budget.py` passes on the merged tree (step 41 at about 179,953 of 180,000).

Don't re-litigate settled owner decisions or raise queued nits (S28-8, S28-9, S28-20, S28-21). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S28-23`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: if it merges cleanly, the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done, deletes the branch and starts step 56. If it needs main taken in, a small fix does that first.
