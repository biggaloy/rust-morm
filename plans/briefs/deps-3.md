# Brief: dependency fixes after the second Dependabot batch

Done: #25 and #26 merged, #19 and #22 closed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its PRs aren't open after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Dependabot second batch reviewed" and "serde_json minimum" (2026-12-23) on origin/main. Dependabot's #18 (chrono), #20 (rustls) and #21 (tokio) have merged; #19 (serde_json 1.0.157) and #22 (toml 1.2.3) are stuck, many commits behind main, and Dependabot didn't rebase them.

1. **`deps/serde_json`**, from a fresh `origin/main`: raise `serde_json`'s minimum to `1.0.157` in every `Cargo.toml` that names it, and update `Cargo.lock`. Open a PR titled "Deps: serde_json 1.0.157" that says it replaces Dependabot's #19 and why (RUSTSEC-2026-0650, -0649, -0659; morm reads jsonb into `serde_json::Value`).
2. **`deps/toml`**, from a fresh `origin/main`: update `toml` to 1.2.3 in `Cargo.lock` (the lockfile only, as #22 did). PR "Deps: toml 1.2.3", replacing #22.
3. **Yanked versions** the nightly `audit` and `deny` jobs warn about (serde, serde_core, serde_derive 1.0.229; pin-project-lite 0.2.17): move `Cargo.lock` to the nearest non-yanked versions, in the serde_json PR (say so in its body). If a yanked version can't be left without a change morm must decide about, it's an open question.

On each PR: CI green on both runs (waited for); `check_coverage.py` plain, `budget.py` and the `repo_policy` tests pass (allowed-dependency lists included). Run `cargo audit` and `cargo deny check` locally (tools in your scratch `CARGO_HOME`) on the serde_json branch and report what's left: the chrono advisory (RUSTSEC-2026-0543) will still fail on main until step 13's PR #24 makes chrono opt-in; anything else left is a finding.

Don't merge anything, don't close PRs, don't change repository or Dependabot settings. Anything needing a choice the owner hasn't made is an open question with options and a recommendation.

Report: each PR's number, head and CI, what changed in each `Cargo.toml` and `Cargo.lock`, `cargo audit` and `cargo deny` results, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Merge each ready PR (merge commit, full head SHA, CI green), then close #19 and #22 with a comment naming their replacements. Step 13's PR #24 takes main in again if needed.
