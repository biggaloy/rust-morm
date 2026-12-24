# Brief: step 28, focused fix 4 (review 3's S28-16 to S28-19)

Done: head `98cd85d`, CI green, R-0046 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-28-manifest` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read INDEX Decisions "Step 28's review 3 choices" (2026-12-24) and the review it names on origin/main. Work on `step-28-manifest` (head now `b926dfd`; `git push origin HEAD:step-28-manifest`, no force). If the other PR beside you (#29 or #30) has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides, and keep `budget.py` passing (step 41 at 179,953 of 180,000). This is a focused fix.

Review 3 is `plans/reviews/step-28-review-3.md`. Fix, each with tests on real cargo:

- **S28-16 (b):** keep the host graph (`--filter-platform`); a crate that depends on morm and is reached only through another platform's dependency (target-specific `cfg`, or a cross-compile target) is refused before building, naming the crate and the `cfg`.
- **S28-17 (a):** `cargo metadata` is also run with every member binary's and example's `required-features`, and the crates those features turn on are listed with their features.
- **S28-18:** the README's dev-dependency sentence says that features `cargo metadata` unifies from dev-dependencies, build-dependencies and proc-macros can put a model in the manifest that the app's own build lacks, so migrations create a table the app never declares; nothing is lost. Make it a loud notice.
- **S28-19:** a proc-macro's dependencies aren't followed when building the list, so a crate reached only through one isn't listed.
- **S28-22 (nit, cheap):** the PR body's open question records the owner's answer (a).

Add no new IDs (step 07 holds the next free range); write into R-0046 or other existing text; if a new ID is unavoidable, stop at a clean commit and report it. Step text changes in the step files and `manifest.json` (`text` and `block`), and `coverage.md` if needed.

Keep the PR body short: a section for this round, your own choices continuing from 28. Before reporting: `check_coverage.py --step 28 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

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
2. A focused check; nothing blocking: the coordinator merges (merge commit, full head SHA).
