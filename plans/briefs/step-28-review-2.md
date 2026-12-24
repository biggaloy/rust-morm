# Brief: step 28, review 2

Done: `reviews/step-28-review-2.md` at `fe4943f`, S28-10 to S28-13 block, two nits, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-28-review-2.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 28 (registration and `morm-mgr`), PR #29 (repo `biggaloy/rust-morm`, branch `step-28-manifest`, head `16529c4`). You did not write it. This is review 2 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: a check, not a second deep review.

Scope: the changes since review 1's head (`git diff 6c3a7c9 origin/step-28-manifest`). Read `rules.md`, `contracts.md` (or the sections step 28's Reads list names), step 28's file and its Reads list on the PR branch; on origin/main, `plans/reviews/step-28-review-1.md`, INDEX's step 28 Decisions entries (from "Step 28 built" to "Step 28's fix 1 questions"), `plans/briefs/step-28-fix-1.md` and `-fix-2.md`, and the PR body.

Check, grading every finding *blocks* or *nit*:

- Review 1's S28-1 to S28-7 and the owner's answers (objects (a); S28-2 (a); queries in binary crates (a)) fixed as decided, on real cargo builds. Above all: no model or query can silently miss the manifest (a crate added later, a crate in a nested workspace or path dependency outside the workspace, a renamed crate, a crate with only a `[lib] name` override, a crate under a feature, examples, a binary crate), and morm-admin can never read another project's manifest.
- The crate-list rewrite (choice 12's separate fixture project, choice 16's stale line): it never loses a hand-written line, can't corrupt `morm-mgr`'s `Cargo.toml`, and is safe when two morm-admin runs race.
- The rustflags fallback (choices 13 and the `NO_CFG_EXIT` retry): every source of rustflags still reaches the build; nothing the developer set is dropped silently.
- The fix rounds' choices 12 to 20 are sound; the changed R-0045, R-0046, R-0058, R-0530, R-0431 and `contracts.md` say what the code does and nothing more (step 41 at 179,953 of 180,000).
- CI time: morm-admin's tests now do about six full dependency builds; say whether that is reasonable or should be trimmed.
- Nothing earlier regressed; anything blocking that remains in what changed.
- Checks: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; PR #29 merges cleanly with origin/main (step 07's PR #30 may merge first); the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S28-8, S28-9). Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-28-review-2.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S28-10`. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #29 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. A fix round for anything blocking, then review 3 only if needed; then the coordinator merges (step 28 isn't one the owner approves).
