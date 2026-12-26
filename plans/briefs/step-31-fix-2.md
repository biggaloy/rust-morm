# Brief: step 31, fix round 2 (review 2's S31-15 to S31-20)

Done: head `75e0755`, CI green but the contiguity check, one question (answered (a)), 2026-12-26. Started 2026-12-26 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-31-lint` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-31-review-2.md` and INDEX Decisions "Step 31's review 2" and "Step 31's review 2 choices" (2026-12-26) on origin/main. Work on `step-31-lint` (PR #39, head now `6c92e92`; `git push origin HEAD:step-31-lint`, no force). When step 14's PR #35 merges into main, take `origin/main` in (merge, never rebase), keeping both sides in `coverage.md` and `manifest.json` and regenerating `decisions_by_step.md`. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Fix, with tests on real Postgres 15 to 18:

- **S31-15:** `Sizes::read` records each partition's own size, so `--url` filters a partition by its size and never says a present partition is missing; a test with a small partition.
- **S31-16 (owner: plurals match):** the secret-name rule matches whole words and their plurals (`passwords`, `tokens`, `secrets`, `api_keys`/`apiKeys`) on text-holding columns; the `max_tokens` fixture becomes an `integer` column (quiet by type); R-0263, the README and the tests say so.
- **S31-17 (owner: the loaded `morm.toml`'s folder, always):** a relative `[migrations] dir` resolves against the folder of the `morm.toml` that was loaded, for every command, never through cargo; remove `cargo locate-project` from the path (and `mgr::workspace_root` if nothing else needs it). The empty-chain stderr line stays, naming the absolute folder. `mgr lint`'s Q6 (a) refusal must still fire from a member folder and a nested folder (as the loader finds `morm.toml`), and with `MORM_CONFIG` the folder is that file's; change `contracts.md`'s rule to say this, and check it doesn't contradict step 33 (production hosts with no toolchain).
- **Nits, cheap:** S31-18 (say in choice 19's docs that fillfactor is ignored and over-counts), S31-19 (`mgr lint help` works), S31-20 (the PR body's earlier sections describe the current code).

New IDs, if any, start at R-1316 and T-0349. Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 24. Before reporting: `check_coverage.py --step 31 --code crates tests benches fuzz .github` and plain at 0 problems once PR #35 has merged and main is in (otherwise report the one contiguity problem), `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of fix round 2; nothing blocking and main in: the coordinator merges.
