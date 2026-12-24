# Brief: step 28, focused check 7 (fix 6)

Done: `reviews/step-28-check-7.md` at `f355fc5`, nothing blocks, S28-28 and S28-29 nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-check-7.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 28's fix 6 on PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `da69007`). You did not write it. This is a short focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 6 changed.

Scope: `git diff 3cbfb97 origin/step-28-manifest`. Read `plans/reviews/step-28-check-6.md`, INDEX Decisions "Step 28's check 6 choices" and "Step 28's fix 6 questions", `plans/briefs/step-28-fix-6.md` on origin/main, R-0046 on the branch, and the PR body's "Focused fix 6" section (choices 38, 39).

Check, grading every finding *blocks* or *nit*, on real cargo:

- S28-26: the same package from the same source is the same crate whatever the requirement or optionality; a different crate under the key is still refused; incompatible exact requirements stop on cargo's error with the right hint.
- S28-27 and the owner's answers on fix 6's questions (both (a): semver-incompatible pairs and a patched dependency beside its path kept as they are, with the README describing them): the README notices and R-0046 are accurate and complete; nothing silently loses a model.
- Checks: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `da69007` (both runs); PR #29 merges cleanly with origin/main and `budget.py` passes on the merged tree.

Don't re-litigate settled owner decisions or raise queued nits (S28-8, S28-9, S28-20, S28-21, S28-25). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-check-7.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S28-28`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done, deletes the branch and starts step 56.
