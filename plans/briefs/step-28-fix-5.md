# Brief: step 28, focused fix 5 (check 5's S28-23, S28-24)

Done: head `3cbfb97`, CI green, R-0046 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-28-check-5.md` and INDEX Decisions "Step 28's focused check 5" and "Step 28's check 5 choices" (2026-12-24) on origin/main. Work on `step-28-manifest` (head now `98cd85d`; `git push origin HEAD:step-28-manifest`, no force). Step 07's PR #30 has merged into main and PR #29 still merges cleanly; take `origin/main` in only if that stops being true (merge, never rebase), keeping `budget.py` passing. This is a focused fix, with tests on real cargo.

- **S28-23 (a):** before `cargo metadata` runs with the required features, refuse a binary's or example's required `dep/feature` whose key another member also uses for a different dependency, naming both members, the key and the crates, as choice 31 does for member names. Add to the S28-18 README notice that an optional dependency turned on this way could add an unused crate (or say why the refusal now rules it out). Add both refusals (choice 31's and this) to R-0046. Tests for the conflicting case and the optional case; morm-admin's misleading hint about `morm-mgr`'s marker lines must not appear for a cargo resolver error.
- **S28-24:** a real-cargo test for choice 35: a binary whose package's morm dependency is turned on only by a required feature holds a model, and the manifest build stops with the binary-crate compile error.

Add no new IDs (step 08 holds the next free range); write into R-0046. If a new ID is unavoidable, stop at a clean commit and report it. Step text changes in the step file and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 35. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each change, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 5; nothing blocking: the coordinator merges PR #29 (merge commit, full head SHA), marks step 28 done and starts step 56.
