# Brief: step 28, review 3 (fix round 3)

Done: `reviews/step-28-review-3.md` at `af998cd`, S28-16 to S28-19 block, three nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 28 (registration and `morm-mgr`), PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `b926dfd`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review, focused on fix round 3.

Scope: `git diff 16529c4 origin/step-28-manifest`. Read `plans/reviews/step-28-review-2.md`, INDEX Decisions from "Step 28's review 2" to "Step 28's fix 3 question", `plans/briefs/step-28-fix-3.md` on origin/main, R-0046 on the branch, and the PR body's "Fix round 3" section (choices 21 to 28).

Check, grading every finding *blocks* or *nit*, on real cargo builds:

- S28-10 to S28-15 fixed as decided. Above all: no model can still silently miss the manifest. Try what the tests don't: a crate reached only through a target-specific dependency of another platform (choice 22's `--filter-platform`), a renamed dependency (`package = ...`), two versions of one crate (choice 24), a workspace `[patch]` or `[replace]`, a crate turned on only by an optional dependency, a build-dependency that defines models, a proc-macro crate (choice 27).
- The source lines (choice 23): path, crates.io `=x.y.z`, git with branch, tag or rev; each resolves to exactly the crate the app builds (same version, same source); anything else refused naming the crate.
- S28-13's hash (choice 25): a hand-written line is never lost; a stale morm-admin line is dropped only when it really is morm-admin's.
- The owner chose (a) on features only a dev-dependency turns on: `cargo metadata`'s features stay, with the README saying so; check the README sentence is clear and loud.
- The examples and `required-features` build (choice 26) can't change `morm-mgr`'s own build or the manifest.
- R-0046's new text says what the code does and nothing more; the README notices are accurate.
- Checks: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 179,953), `decisions_by_step.py`; CI green on `b926dfd` (both runs); PR #29 merges cleanly with origin/main (step 07's PR #30 may merge first); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S28-8, S28-9). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S28-16`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done and deletes the branch. Otherwise focused fixes and focused checks only.
