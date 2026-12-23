# Brief: serde minimum off the yanked version

Done: PR #28 merged, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its PR isn't open after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Dependency PRs merged" and "serde minimum" (2026-12-23) on origin/main. From a fresh `origin/main`, on branch `deps/serde-min`: raise `serde`'s minimum from the yanked `1.0.229` to `1.0.230` in every `Cargo.toml` that names it (and serde_derive or serde_core if any `Cargo.toml` names them at a yanked version); check that no other `Cargo.toml` minimum names a yanked version (`cargo` reports yanked versions; the lock file needn't move). Open a PR "Deps: serde minimum 1.0.230". CI green on both runs (waited for); `check_coverage.py` plain, `budget.py` and the `repo_policy` and `workspace` tests pass.

Don't merge anything, don't change repository settings. Anything needing a choice the owner hasn't made is an open question with options and a recommendation.

Report: PR number, head, CI, every `Cargo.toml` change, any other yanked minimums found, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Merge it (merge commit, full head SHA, CI green).
