# Brief: step 13, fix round 2 (review 2's S13-15)

Done: head `3618b32`, CI green, no IDs changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-13-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of step 13's PR #24 (`plans/reviews/step-13-review-2.md`) is in on origin/main. Read it and INDEX Decisions "Step 13's review 2" and "Step 13's review 2 choice" (2026-12-23). Work on `step-13-types` (head now `168e64a`; `git push origin HEAD:step-13-types`, no force). If step 06's PR #17 has merged into main by the time you start, or before you finish, merge `origin/main` in (never rebase), resolving the conflicts (about 8 files: `sql_type.rs`, morm's `Cargo.toml`, `lib.rs`, `tests/Cargo.toml`, step 09's `model_rule_len_default_and_column` `.rs` and `.stderr`, and two other `.stderr` files) by keeping both sides in full and making the merged tests agree with both steps' decisions; regenerate `decisions_by_step.md` with its script. This is a focused fix.

- **S13-15:** one full built-in list in morm-core serves both places that need it (step 13's unknown-type check and step 09's array reading). An underscore name of any built-in (`_tstzrange`, `_cid`, `_xid8`, `_tsvector`, `_point`, …) reads as that element's array and is refused or accepted exactly as the element's array would be. The system catalog row types (`pg_class` and the rest) are refused with the same message as other unmapped built-ins. Extend the Postgres test that compares the list with each server (15 to 18) to cover underscore array names and catalog row types, and add `_tstzrange`, `_cid` and `pg_class` to the trybuild case. No requirement text should need to change; if R-1208's text must, change it in the step file and `manifest.json`.
- **S13-17** (nit, cheap): mark open question 2 in the PR body as answered (a).

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how S13-15 was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (focused on fix round 2, and on the merge of main if one was made); then the coordinator merges (step 13 isn't one the owner approves).
