# Brief: the Dependabot PRs, second batch

Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its report isn't recorded in INDEX after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review Dependabot's open PRs on `biggaloy/rust-morm` (#18 chrono 0.4.46, #19 serde_json 1.0.157, #20 rustls 0.23.49, #21 tokio 1.54.2, #22 toml 1.2.3) against the current `origin/main`, as INDEX Decisions "Dependabot PRs, second batch (2026-12-18)" and "Dependabot PRs (2026-12-16)" say. Steps 06, 09 and 12 have merged since they were opened. Step 13's PR #24 (numbers and special types, which decodes chrono values itself) is open beside you; note anything in chrono's changes that bears on it.

For each PR, in turn:
- Bring it up to date with main without force-pushing: comment `@dependabot rebase` on the PR (in backticks only in this brief; write the bare command in the comment, since it addresses the Dependabot bot, not a person), wait for its new head and CI. If Dependabot doesn't rebase within about 20 minutes, report that PR as stuck.
- Read the changelog between the old and new version for anything that changes behaviour morm relies on (chrono: date and time ranges, parsing, `NaiveTime` and leap seconds; rustls: TLS handshake, certificate checks; tokio: runtime, timers, I/O, cancellation; serde_json and toml: parsing of the config file and JSON values morm writes or reads).
- If CI fails or the update needs code changes: make the port on a branch of your own from the PR's head (`deps/<crate>`), push it, open a PR to `main` titled "Deps: <crate> <version>" that says it replaces Dependabot's PR, and get CI green on it. Don't push to Dependabot's branches.
- Keep `Cargo.lock` consistent; `check_coverage.py` (plain), `budget.py` and the `repo_policy` tests must still pass (allowed-dependency lists included).

Don't merge anything, don't close PRs, don't change repository or Dependabot settings. Anything that needs a choice the owner hasn't made (a breaking change morm must decide about) is an open question with options and a recommendation.

Report, per PR: its state (ready to merge as is, with the head SHA and CI; or replaced by your PR, with number, head and CI; or stuck or failing, with why), what the changelog says that matters, any code changes, and open questions. Push your branches at least every 10 minutes.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Merge each PR that is ready (merge commit, full head SHA, CI green), oldest first, re-checking CI after each merge in case a later one needs a rebase; close a Dependabot PR only when a replacement PR has merged. Anything failing or needing a choice goes to the owner. Step 13's PR #24 then takes main in.
