# Brief: step 08, fix round 1 (review 1 and the owner's answers)

Done: head `7bca89d`, CI green, T-0336 changed, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-08-groups` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 08's PR #31 (`plans/reviews/step-08-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 08 built", "Step 08's questions", "Step 08's review 1" and "Step 08's review 1 choices" (2026-12-24). Work on `step-08-groups` (head now `0aa01ff`; `git push origin HEAD:step-08-groups`, no force). If step 28's PR #29 has merged into main, take `origin/main` in first (merge, never rebase), keeping both sides.

Fix, each with tests that prove it:

- **Questions 1 (a) and 2 (a):** a model with only scoped groups needs `G` in scope; narrow proof 3's sentence to match. `Mask::from_names` returns `morm::UnknownGroup`.
- **S8-1 (a):** `Mask::<M>::from_names` accepts `sudo` on every model, including one with no groups, and refuses other unknown names with a clear `UnknownGroup`.
- **S8-2 (b):** a hidden trait lets `Mask::<M>::with` accept a global group on a model with only scoped groups, setting no bit, so `with(G.staff)` and `from_names(["staff"])` agree and R-0281's `G.staff | User::G.billing` compiles for such a model.
- **S8-3:** emit `G::from_names` beside `Mask::from_names`; refuse `from_names` as a group name in `groups!`.
- **S8-4:** record in `contracts.md`, briefly, what step 26 builds on: the new `Mask` calls, what `groups!` emits, `UnknownGroup`, the hidden per-model group table (keyed by field name, a grouped `flatten` field as one entry), `field_open`, a view's mask type, answer 1 (a) and the 65,536-groups-per-kind limit. To make room, switch step 41's reading set to the `contracts.md` sections it needs (the plan's `write_reads.py`, see `rules.md` and the tools); `budget.py` must pass with PR #29 merged too (step 41 at 179,953 there). If step 41 needs a section whose growth still breaks the cap, stop at a clean commit and report the options.
- **S8-5 (a):** keep `groups` and `sudo` beside `flatten` (choice 6) and change step 04's T-0336 text to allow it (step file, `manifest.json`, `coverage.md`); call it step 04's in the PR body.
- **S8-6:** a loud README line that a field's groups aren't enforced until the step that checks them (and never by plain `db`), saying what to use until then.
- **S8-7:** "use this when" lines for `Mask::contains` and `Mask::<M>::intersects`.

New IDs, if any, start at R-1308 and T-0343. Step text changes in the step files and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from 10. Before reporting: `check_coverage.py --step 08 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (also on the tree merged with PR #29's head if it hasn't merged), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 08 isn't one the owner approves).
