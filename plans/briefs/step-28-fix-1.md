# Brief: step 28, fix round 1 (review 1 and the owner's answers)

Done: head `efc1df3`, CI green, no new IDs, one question, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 28's PR #29 (`plans/reviews/step-28-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 28 built", "Step 28's question", "Step 28's review 1" and "Step 28's review 1 choices" (2026-12-24). Work on `step-28-manifest` (head now `6c3a7c9`; `git push origin HEAD:step-28-manifest`, no force). If step 07's PR #30 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides.

Fix, each with tests that prove it (real cargo builds where it touches cargo):

- **Objects (a):** write into step 35's text that step 35 adds managed objects to the manifest with an `objects` key and an `object` arm on `__morm_register!`, keeping manifest format 1, with a test; narrow R-0046's objects clause so step 35 owns it.
- **S28-1:** the manifest build gets a directory per workspace (e.g. keyed by a hash of the workspace root) under the target directory, and morm-admin checks the manifest's identity (it came from this workspace's `morm-mgr`) before using it; a test with two workspaces sharing a target directory.
- **S28-2 (a):** morm-admin writes `morm-mgr`'s list of crates from `cargo metadata` on every manifest build (every workspace crate that depends on morm, plus what `morm-mgr` already names), so a crate added later can't be missed; a model in a binary crate is refused at compile time under `cfg(morm_mgr)` with a message to move it into a library; a crate built against a second, incompatible `morm` is refused loudly. Tests for each case. README notice for the binary-crate rule.
- **S28-3:** the `--cfg morm_mgr` flag is joined with target-specific rustflags from cargo config (the review tried a `target.'cfg(all())'.rustflags` override); the advice that silently drops flags goes; a test that runs cargo with such a config.
- **S28-4:** `morm-mgr`'s message when built without the flag is right under morm-admin; a missing `morm-mgr` package names `init`.
- **S28-5:** ties in the manifest's order are broken by a total key, so link order never shows; a test.
- **S28-6:** the strict reader refuses duplicate keys; a test.
- **S28-7:** `contracts.md` records the registration interface steps 35 and 45 build on (`__morm_register!` and its arms, `QueryMeta`/`ParamMeta`, `mgr_main`, `morm_core::manifest`), short.

Add no new IDs (step 07 holds the next free range); write these into existing requirements' text (step files and `manifest.json` `text` and `block`). If a new ID is unavoidable, stop at a clean commit and report it.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 28 isn't one the owner approves).
