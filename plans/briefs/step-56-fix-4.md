# Brief: step 56, focused fix 4 (review 3's S56-15, S56-16)

Done: head `4e62008`, CI green, R-1308, T-0343, T-0346 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-56-enum-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-56-review-3.md` and INDEX Decisions "Step 56's review 3" and "Step 56's review 3 choice" (2026-12-24) on origin/main. Work on `step-56-enum-types` (PR #33, head now `f738ee5`; `git push origin HEAD:step-56-enum-types`, no force). If step 29's PR #32 has merged into main, take `origin/main` in first (merge, never rebase), resolving `ci.yml` and `repo_policy.rs` by keeping both sides, and regenerate `decisions_by_step.md`. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Keep `budget.py` passing (step 41 at about 179,985 of 180,000). This is a focused fix.

- **S56-15:** the shared check (`model_types::sql_fits`) takes a composite flag; in a composite it refuses `uuid` (and any other attribute whose text form of the field's type Postgres reads differently, e.g. any integer type on `uuid`); a trybuild case; the README notice no longer calls a field without `sql` "right" where its text form isn't what the attribute reads; R-1308 says it.
- **S56-16:** with the same flag, every message is worded for a composite attribute: never "leave `sql` out" (which turns the check off), never advice to write a type that isn't the attribute's; update the trybuild `.stderr`; correct choice 17 in the PR body.
- **Nits S56-17, S56-18 (cheap):** T-0343's chrono clause says only what its test does (or the test does what it says); the notice's "How to proceed" describes the check the right way round.

No new IDs. Keep the PR body short: a section for this round, your own choices continuing from 19. Before reporting: `check_coverage.py --step 56 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. Don't start subagents of your own.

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
2. A focused check of fix 4; nothing blocking: the coordinator merges PR #33 (merge commit, full head SHA), marks step 56 done and starts step 14.
