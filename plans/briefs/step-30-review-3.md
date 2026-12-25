# Brief: step 30, review 3 (fix rounds 5 and 6)

Done: `reviews/step-30-review-3.md` at `457438e`, S30-25 to S30-28 block, S30-29 nit, 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-30-review-3.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 30 (diff and typed ops), PR #34 (repo `biggaloy/rust-morm`, branch `step-30-schema-diff`, head `09a9041`). You did not write it. This is review 3 under "Review cap" in `plans/coordinator-briefs.md` on origin/main: the last review, focused on fix rounds 5 and 6.

Scope: `git diff b205301 origin/step-30-schema-diff`. Read `plans/reviews/step-30-review-2.md`, INDEX Decisions from "Step 30's review 2" to "Step 30's fix 5 question and step 41's room" on origin/main, `plans/briefs/step-30-fix-5.md` and `-fix-6.md`, and the PR body's fix round 5 and 6 sections (choices 35 to 41).

Check, grading every finding *blocks* or *nit*, on real Postgres 15 to 18:

- S30-17 to S30-24 and Q6 (a) as decided. Above all: no sequence of migrate and rollback (including `rollback --to` across a chain, and a re-up after a down) hands out a deleted key or loses a grant or comment; the partitioned identity down on 15 and 16 really restores the earlier state; the foreign keys dropped and re-added around a rebuilt column are restored exactly (name, `ON DELETE`/`ON UPDATE`, deferrable, `NOT VALID`) and their locks are declared; the stored `Preflight` and `StoredValue::new` refuse every bad form and can't be used to inject SQL.
- **Step 41's narrowed Reads (choice 41):** read step 41's whole text and say whether it relies on anything in step 12 or step 30 beyond the two parts it now reads ("Performance and memory / Behind a pooler", "Migrations / Typed operations"); if it does, that's a blocking gap. Step 41 is at 172,590 here, about 172,781 with step 14's PR #35.
- The changed text in steps 29, 30, 32, 33 and 34 tells those steps exactly what to build.
- Checks: `check_coverage.py --step 30 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `09a9041` (both runs); PR #34 merges cleanly with origin/main and beside PR #35; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits. Don't read or run `plans/models/`. Don't start subagents of your own. Only raise things that are wrong, missing or contradictory; if nothing, say so plainly. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done.

Read-only on the PR branch. The only output is `plans/reviews/step-30-review-3.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S30-25`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #34 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`. Design questions go to the owner.
2. Nothing blocking: the coordinator merges PR #34 (merge commit, full head SHA) if it merges cleanly, marks step 30 done and deletes the branch. Otherwise focused fixes and focused checks only.
