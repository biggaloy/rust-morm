# Brief: step 13, fix round 3 (take main in; S13-18, S13-19, chrono opt-in)

Done: head `199ba48`, CI green, new R-1305, R-1306, T-0339, T-0340, two open questions, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-13-types` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of step 13's PR #24 (`plans/reviews/step-13-review-3.md`) is in on origin/main: nothing blocks, but step 06's PR #17 has merged, so PR #24 conflicts with main. Read the review and INDEX Decisions "Step 13's review 3" and "Step 13's review 3 choice" (2026-12-23). Work on `step-13-types` (head now `3618b32`; `git push origin HEAD:step-13-types`, no force).

1. **Take main in:** merge `origin/main` into the branch (a merge commit, never a rebase). The conflicts are in 8 files (`sql_type.rs`, morm's `Cargo.toml` and `lib.rs`, `tests/Cargo.toml`, step 09's `model_rule_len_default_and_column` `.rs` and `.stderr`, `model_numeric_default_must_fit.stderr`, `model_usize_and_isize.stderr`). Keep both sides in full; where a test or expected output must change, make it agree with both steps' decisions (step 06's S6-15 and S6-21, step 13's S13-4 and S13-15) and say why in the PR body. Anything git merged without a conflict must still build and pass: run the whole suite. If a conflict can't be resolved by keeping both sides, stop at a clean state and report it. Regenerate `decisions_by_step.md` with its script. If Dependabot's PRs merge into main while you work, take main in again the same way.
2. **S13-18:** step 05's integer check (`int_column` in `crates/morm-macros/src/model_types.rs`) reads `_` array names through `morm_core::cast::array_element`, so `Vec<i32>` on `_int4` (and `_int2`, `_int8`, `_numeric`, `_uuid`) is accepted exactly as on `int4[]`. Add a passing trybuild case.
3. **S13-19, the owner chose both:**
   - **(b)** Step 41's startup check (in step 41's file) also refuses any model column whose type the live server has in `pg_catalog` but morm's built-in and catalog-row lists don't hold, naming the model and the field, so a String can't sit on a type a newer Postgres added. Write it as a requirement in step 41's text with its test obligation (new IDs from R-1305 and T-0339), short: step 41's reading set is at 99% of its budget, and `budget.py` must still pass. If it can't fit, stop and report with options (where else it could live, or which text in step 41's reading set could move) rather than splitting the step yourself.
   - **(a)** A plan rule that each new Postgres major joins CI's matrix (and morm's type lists are updated from it) before any release claims to support it. Put it where release and CI support are governed (the step or rules section that owns the supported-version list or the release checklist), with a new ID if it's a requirement.
   - Both in the step files and `manifest.json` (`text` and `block`), and `coverage.md` if the checker needs it.
4. **chrono, the owner chose (b)** (INDEX Decisions "chrono unmaintained"): chrono is now deprecated and unmaintained upstream (RUSTSEC-2026-0543). Make `chrono` an opt-in cargo feature, off by default, with tokio-postgres's `with-chrono-0_4` only behind it; make `time` a default feature in its place. `deny.toml` and the audit job ignore RUSTSEC-2026-0543 only for builds that opt in to `chrono` (with a stated reason); default builds must pass `cargo deny` and `cargo audit` with no ignore for it. A loud README notice says chrono is unmaintained upstream and opt-in, with a "use this when" line. Change step 13's text (R-0049 and wherever chrono is named a default) and any other step's text that assumes chrono is on by default, in the step files and `manifest.json`; the R-0186 default-column list and the tests follow (the default build's tests use `time` types; chrono's tests run under the feature). CI's feature step covers chrono on and off.

Keep the PR body short: a section for this round, your own choices continuing from 18. Before reporting: `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs); GitHub shows PR #24 mergeable. Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, each conflict and its resolution, how S13-18, S13-19 and the chrono change were done, changed and new IDs, step 41's budget figure, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check of the merge and the fixes (review cap: focused checks only from here); nothing blocking: the coordinator merges PR #24 (merge commit, full head SHA), marks step 13 done and deletes the branch.
