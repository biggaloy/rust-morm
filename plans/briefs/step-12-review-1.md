# Brief: step 12, review 1 (deep)

Done: `reviews/step-12-review-1.md` at `456f785`, S12-1 to S12-6 block, S12-7 and S12-8 nits, 2026-12-18. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-12-review-1.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 12 (`db.hold()`, jobs and PgBouncer), PR #23 (repo `biggaloy/rust-morm`, branch `step-12-hold-pooler`, head `52c0827`). You did not write it. This is review 1 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the deep one. Check everything once, as thoroughly as you can.

Scope: the whole PR (`git diff origin/main...origin/step-12-hold-pooler`). Read `rules.md` (including "Independent review"), `contracts.md` (or the sections step 12's Reads list names), step 12's file and everything its "Reads" list names, on the PR branch; on origin/main, INDEX's Decisions entry "Step 12 built (2026-12-18)" and the step 11 entries the step relies on, and the PR body.

Check, grading every finding *blocks* or *nit* as "Review process" says:

- **Requirement by requirement** for step 12's IDs: built as written, with tests that prove it, on real servers and real PgBouncers: holds (limits, release, drop, a lost connection and its recovery, `on_connect`, `LISTEN` re-run, stats and the age warning, keepalives), the pooler refusals and messages, the zone check, `pooler = "transaction"` behaviour, the standby case. A hold must never be reused after release, leak its slot, or silently run on a new connection without `on_connect`.
- **Changes to step 11's code** (the startup statement's extra column, the socket task keeping its error, client keepalives on every connection, `db.close()`) keep step 11's requirements and tests whole, including the connection budget.
- **The agent's own choices 1 to 14** are sound and don't contradict the plan, `contracts.md` or a decision. Look hard at choice 4 (the plan's RECONNECT paragraph and its config rule disagree on `max_prepared_statements` for 1.20.1: say which the plan text must say) and choice 8 (`Db::release` isn't in `contracts.md`'s `impl Db` list: say what must change).
- **CI:** the pooler job's pinned images, SHA-checked tarballs and per-version skip logic are sound and can't silently skip every version; the standby job is sound; `repo_policy.rs` still guards what it guarded.
- **New dependencies or features** (tokio's `sync`) are justified and allowed.
- **Loud README notices and "use this when" lines.**
- **Checks:** `check_coverage.py --step 12 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py` (step 41 at 99%), `decisions_by_step.py`; CI green on the head; the PR body accurate; whether the PR merges cleanly with origin/main.

Two questions are with the owner (how the app reads notifications from `listen`; the error after `db.close()`); don't decide them, but note anything that bears on them. Don't read or run `plans/models/`. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly.

Read-only on the PR branch. The only output is `plans/reviews/step-12-review-1.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered `S12-1, S12-2, …` with grade, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, check results, findings by grade, and whether PR #23 is ready apart from the open questions.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. One fix round for the blocking findings and the owner's answers (merging main in first if needed, keeping `budget.py` passing); then review 2 (a check), review 3 only if needed; then the coordinator merges (step 12 isn't one the owner approves).
