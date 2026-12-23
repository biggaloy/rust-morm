# Brief: step 06, focused fix 7 (check 7's S6-21)

Done: head `3a2cb9a`, CI green, R-0140 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Focused check 7 of PR #17 (`plans/reviews/step-06-check-7.md`) is in on origin/main. Read INDEX Decisions "Step 06's focused check 7" and "Step 06's check 7 choice" (2026-12-23). Work on `step-06-bases-indexes` (head now `9c7b267`; `git push origin HEAD:step-06-bases-indexes`, no force). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a small, focused fix.

- **S6-21 (a):** every rule key (`len`, `min`, `max`, `choices`, `clean`, `db_check` and any other step 09 accepts on a model field) works on a field of a `#[morm::base]` model exactly as on a model's own field: it compiles, `clean` and the write-time checks apply, and `db_check` writes its CHECK. The check found the cause in hygiene: the identifiers the rules code makes are respanned to the rule's tokens, which carry the base macro's hygiene; its suggestion is to keep them at call-site hygiene, e.g. `Span::call_site().located_at(rule_span)`, keeping error spans on the rule. Tests for every rule key on a base field, with the base in the same crate and in another crate (a dependency crate of the tests, as step 06's cross-crate base tests do), including a trybuild case showing a broken rule on a base field still points at the rule with its normal message.
- If a step's text says rules can't be used on bases or is silent where it should say they can, change it to match (step file and `manifest.json` `text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (keep `contracts.md` unchanged unless you must), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how S6-21 was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix 7 only; nothing blocking: tell the owner PR #17 is ready; the owner merges it themselves.
