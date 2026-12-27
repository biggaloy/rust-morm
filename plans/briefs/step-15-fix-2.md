# Brief: step 15, focused fix 2 (review 2's S15-13 to S15-18)

Done: head `ffb7e93`, CI green, R-0716, R-1314, R-0392 changed, new T-0349, one question (answered (a)), 2026-12-28. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-15-reads` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Read `plans/reviews/step-15-review-2.md` and INDEX Decisions "Step 15's review 2" and "Step 15's review 2 choices" (2026-12-27) on origin/main. Work on `step-15-reads` (PR #40, head `c9d7256`; `git push origin HEAD:step-15-reads`, no force). If main moves, take it in (merge, never rebase). New IDs, if any, start at R-1316 and T-0349. This is a focused fix.

- **S15-13 (a):** a capped count is `least(count(*), $n)` over the plain filtered read, so it keeps the uncapped count's plan; show with `EXPLAIN (ANALYZE, BUFFERS)` after six runs that an index range count stays on the index, and that answers still agree with `fetch` for every limit.
- **S15-14 (a):** each connection looks up the types of every registered model's and enum's columns when it opens, so a mid-result lookup never happens on an unnamed run; for types it can't know ahead (raw SQL, step 16), the unnamed run looks up any unknown result type before reading rows (via a describe or `pg_type`), never mid-result. Behind a caches-off pooler, a model with a type that has no text form (`READ_AS = ""`) is refused at pool start with a clear error. Fix R-1314's README notice. Test: an unnamed read of 20,000 rows with a never-seen enum type (and a hand-written `READ_AS = ""` type) returns, straight to Postgres and behind both PgBouncers, and fails (hangs, bounded by a test timeout) on the old code. This changes step 14's run path: change step 14's text (the requirement that owns the unnamed path) and `manifest.json` to say it.
- **Nits:** S15-15 (the PR body's CI and budget lines), S15-16, S15-17 (README and R-0392 say a flattened field sorts by its path), S15-18 (the None-key message quotes the column name as Postgres needs).

Keep the PR body short: a section for this round, your own choices continuing from the last. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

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
2. A focused check of fix 2; nothing blocking: the coordinator merges PR #40 (merge commit, full head SHA), marks step 15 done, tells step 32 to take main in, and starts steps 16 and 17 (one at a time adding IDs).
