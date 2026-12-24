# Brief: step 28, fix round 3 (review 2 and the owner's answers)

Done: head `b926dfd`, CI green, R-0046 changed, one question, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of step 28's PR #29 (`plans/reviews/step-28-review-2.md`) is in on origin/main. Read it and INDEX Decisions "Step 28's review 2" and "Step 28's review 2 choices" (2026-12-24). Work on `step-28-manifest` (head now `16529c4`; `git push origin HEAD:step-28-manifest`, no force). If step 07's PR #30 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides, and keep `budget.py` passing (step 41 at 179,953 of 180,000).

Fix, each with tests on real cargo (throwaway projects in your scratch or under `target/mgr-tests/`):

- **S28-10 (a):** morm-mgr's crate list holds every crate in the resolved dependency graph that depends on morm (workspace members, path dependencies outside the workspace, crates of a nested workspace, git and registry crates), each written with its own source so cargo resolves the same crate; any crate whose source morm-admin can't write is refused before building, naming it. Correct the README's "nothing else is needed".
- **S28-11:** each line carries the features `cargo metadata` resolves for that crate in the app's build, so a model behind a feature another crate turns on is in the manifest.
- **S28-12 (a):** examples and bins with `required-features` are built under the cfg with their features, so the binary-crate error fires for them; a library with no rlib (cdylib-only or staticlib-only) that depends on morm is refused, naming it. The README notice, R-0046 and the PR body's choice 15 say exactly what holds.
- **S28-13:** a line between the `# morm-admin: crates` markers that morm-admin wouldn't write itself stops the build with an error naming it, instead of being deleted.
- **S28-14, S28-15 (nits, cheap):** correct choice 15 in the PR body; write `morm-mgr`'s `Cargo.toml` and `crates.rs` to a temporary file and rename it over the original; escape control characters in `toml_str`.

Add no new IDs (step 07 holds the next free range); write any text changes into existing requirements (step files, `manifest.json` `text` and `block`, `coverage.md` if needed). If a new ID is unavoidable, stop at a clean commit and report it.

Keep the PR body short: a section for this round, your own choices continuing from 20. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (focused on fix round 3; the last review); then focused checks only; then the coordinator merges.
