# Brief: step 28, review 1 (deep)

Done: `reviews/step-28-review-1.md` at `ecf9731`, S28-1 to S28-7 block, two nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 28 (registration and `morm-mgr`), PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `6c3a7c9`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-28-manifest`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 28's Reads list names), step 28's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entries "Step 28 built (2026-12-24)" and "Step 28's question (2026-12-24)", and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 28's IDs: built as written, with tests that prove it. Above all: a model or query in any crate the app links (or that `morm-mgr` names) is never silently missing from the manifest; an app built without `--cfg morm_mgr` carries none of the registration code, data or dependency; the manifest round-trips exactly and a malformed or wrong-format manifest is refused with a clear error.
- **morm-admin's build of `morm-mgr`:** the flag reaches every crate (including through user `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `build.rustflags` and target-specific rustflags in cargo config, choice 6), the separate target directory can't corrupt or be corrupted by the user's normal build, and failures are loud and say what to do.
- **The agent's own choices 1 to 11** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 2 (hand-written JSON in morm-core instead of serde_json: escaping, Unicode, numbers, depth limits, every field type the manifest holds) and choice 4 (strict reading).
- **New dependency** `inventory` 0.3.25: justified, only under the cfg, licence and `ALLOWED_DEPS` right; `cargo deny` still passes for the default and chrono builds.
- **Loud README notices and "use this when" lines** where the step adds anything a user sees.
- **Checks:** `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head (both runs); the PR body accurate; whether the PR merges cleanly with origin/main (step 07's PR is being built beside it).

The owner has answered the PR's open question (a: step 35 adds managed objects to the manifest, with an `objects` key and an `object` arm, keeping format 1; step 28's fix round writes this into step 35's text and narrows R-0046). Don't re-decide it. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S28-1, S28-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready apart from the owner's answer.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answer (a) on objects (merging main in first if needed, keeping `budget.py` passing); then review 2, review 3 only if needed; then the coordinator merges (step 28 isn't one the owner approves).
