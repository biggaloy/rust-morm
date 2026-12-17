# Brief: step 05, focused check 4 (fix 3)

Done: `reviews/step-05-check-4.md` at `c65d198`, S5-21 blocks, S5-20 nit, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-05-check-4.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 05's fix 3 on PR #14 (repo `biggaloy/rust-morm`, branch `step-05-model-types`, head `fc05530`). You did not write it. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main, not a review: look only at what fix 3 changed.

Scope: `git diff b08d958 origin/step-05-model-types`, leaving out what the merge of main (`38842cb`) brought in. Read `plans/reviews/step-05-review-3.md` and `plans/briefs/step-05-fix-3.md` on origin/main, step 05's file on the branch, and the PR body's "Fix round 3" section.

Check, grading every finding *blocks* or *nit*:

- **S5-16:** every list field gets the shape CHECK whatever its `sql` spelling (`_text`, `"_text"`, `pg_catalog._text`, the earlier spellings), except `Vec<u8>` on `bytea`; on 18.6 and 17.11, the CHECK refuses exactly what morm refuses to read.
- **S5-17:** R-0201's new sentence claims only what step 05 checks.
- **The fix's choice 25:** a `Vec<u8>` on a column that isn't an array or `bytea` (`text`, `jsonb`, a domain over `bytea`) now gets a shape CHECK, so its table fails to create with 42883 until step 13. Say whether that misleads a user or breaks something that worked, and what the clean fix is.
- **The fix's open question** (a `Vec<u8>` on `_int2` gets no range CHECK): confirm the facts and note anything that bears on its three options; don't decide it.
- Checks: `check_coverage.py --step 05 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on the head; whether PR #14 merges cleanly with origin/main.

Don't re-litigate settled owner decisions or raise queued nits (S5-10, S5-11, S5-15, S5-18, S5-19). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-05-check-4.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S5-20`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #14 is ready to merge apart from the open question.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. The open question (and anything blocking that needs a choice) goes to the owner; then a last focused fix if needed, and the coordinator merges PR #14.
