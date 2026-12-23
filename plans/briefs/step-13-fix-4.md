# Brief: step 13, focused fix 4 (fix 3's open questions; nightly runs chrono's tests)

Done: head `4d6c47b`, CI green, R-0201 and R-0050 changed, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-13-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Fix round 3 of step 13's PR #24 is done (head `199ba48`). Read INDEX Decisions "Step 13's fix round 3" and "Step 13's fix 3 choices" (2026-12-23) and the PR body's fix round 3 section. Work on `step-13-types` (`git push origin HEAD:step-13-types`, no force). Take `origin/main` in first if the PR no longer merges cleanly (merge, never rebase). This is a small, focused fix.

- **Open question 3, the owner chose (b):** a `Vec<u8>` on `_int2`, `_int4` or `_int8` (any spelling the S13-18 fix reads: quoted, `pg_catalog.`-qualified) is accepted exactly as on `int2[]`, `int4[]`, `int8[]`. First prove with a Postgres round trip (15 to 18 in CI; 18.6 and 17.11 locally) that it writes and reads each value at the element type's limits, NULL elements as the plan says, and an out-of-range value refused loudly naming the field. Change R-0201's text (step 05) to match, in the step file and `manifest.json` (`text` and `block`). Drop the hidden `SqlColumn::underscore` flag if nothing else needs it. If the round trip shows a real problem, stop and report it with options instead of accepting.
- **Open question 4, the owner chose (a):** `uuid` stays an opt-in feature, on by default, as built (choice 19). Nothing to change; make sure R-0050's text says that a UUID base without the feature is a compile error naming the feature.
- **Nightly:** nightly's `cargo test --locked --workspace` no longer runs `tests/types.rs` (now `required-features = ["chrono"]`). Make nightly's property job (and release's test job, if it has the same gap) also run the chrono tests, e.g. `--features morm-tests/chrono`, keeping `MORM_TEST_RESTART` on every step that needs it (the `repo_policy` restart guard must still pass and still match the jobs).

Keep the PR body short: a section for this round, your own choices continuing from 27. Before reporting: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (step 41 is at 179,534 of 180,000), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, the round-trip evidence, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix rounds 3 and 4 together (the merges of main, S13-18, S13-19's new text, chrono opt-in, uuid, Vec<u8>, nightly); nothing blocking: PR #24 changes workflow files, so the owner merges it.
