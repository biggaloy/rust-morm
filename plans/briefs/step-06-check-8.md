# Brief: step 06, focused check 8 (fix 7)

Done: `reviews/step-06-check-8.md` at `cd963c5`, nothing blocks, S6-23 nit, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-06-check-8.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 06's fix 7 on PR #17 (repo `biggaloy/rust-morm`, branch `step-06-bases-indexes`, head `3a2cb9a`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what fix 7 changed.

Scope: `git diff 9c7b267 origin/step-06-bases-indexes`. Read `plans/reviews/step-06-check-7.md` (S6-21), INDEX Decisions "Step 06's check 7 choice" and `plans/briefs/step-06-fix-7.md` on origin/main, R-0140 on the branch, and the PR body's "Fix 7" section (choices 33 to 36).

Check, grading every finding *blocks* or *nit*:

- S6-21 (a) as decided: every rule key step 09 accepts on a model field works on a base field exactly as on a model's own field (compiles, `check_rules`, `clean` and `clean_blocking`, `db_check`'s CHECK), with the base in the same crate and in another crate, including an inherited base; and a rule on a model's own field works when the model uses a base (choice 34). Try a case the tests don't: a base used by models in two crates, a `clean` on a field the model overrides or that two bases share, `db_check` names on a base field still fitting step 06's name fitting and clash detection.
- The hygiene change (choice 35: only `value` and `self` move to call-site hygiene) can't let user code capture or shadow them, and error spans still point at the rule.
- `BaseClean<I>` (choice 33): hidden, resolves where the base is written, and a private `clean` function next to the base works from another crate without becoming public API.
- R-0140's new wording says what the code does. The CI and `repo_policy.rs` test count change is right.
- Checks: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `3a2cb9a` (both runs); PR #17 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S6-10, S6-14, S6-16, S6-20, S6-22; S9-8, S9-9, S9-19, S9-22). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-06-check-8.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S6-23`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #17 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: tell the owner PR #17 is ready (head `3a2cb9a`); the owner merges it themselves. Then mark step 06 done, delete the branch, and start the Dependabot PRs #18 to #22.
