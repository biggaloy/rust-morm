# Brief: step 07, focused fix 3 (review 2's S7-11)

Done: head `6afd174`, CI green, no IDs changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-07-views` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of step 07's PR #30 (`plans/reviews/step-07-review-2.md`) is in on origin/main: one finding blocks. Read it and INDEX Decisions "Step 07's review 2" and "Step 07's review 2 choice" (2026-12-24). Work on `step-07-views` (head now `6e2f104`; `git push origin HEAD:step-07-views`, no force). If step 28's PR #29 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides, and keep `budget.py` passing. This is a small, focused fix.

- **S7-11, the owner chose "cover every shape":** every field type that contains a `Decimal`, at any depth of `Option`, `Vec`, `Range`, `Patch` or a column set, parses through the strict path by construction (a trait or generic impl, not a hand-kept list of shapes), so no shape can fall back to rust_decimal's own `Deserialize` and a JSON float is always refused. Test all six `numeric` and six `numrange` shapes (including `Vec<Option<Range<Decimal>>>` and `Option<Vec<Option<Range<Decimal>>>>`) in an `input` view, a `patch` view and `#[model(deserialize)]`, each refusing the review's float and taking a string read exactly. Add a compile-time or test guard that would fail if a new `Decimal`-holding shape bypassed the strict path. Correct choice 14 in the PR body. No plan text should need to change; if it does, change it in the step file and `manifest.json`.

Keep the PR body short: a section for this round, your own choices continuing from 23. Before reporting: `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how S7-11 was fixed, the guard, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 3 (review 3 only if needed); then the coordinator merges.
