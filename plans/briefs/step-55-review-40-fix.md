# Brief: step 55, the fortieth review's fix

Done: fixed at `8915697`, 2026-12-04. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-55-enum-proofs` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

The fortieth review of PR #3 is in: `plans/reviews/step-55-review-40.md` on origin/main (`34a330a`). It found FR1 and FR2, both minor, both in the records (`proofs.md` and the PR body), none needing an owner choice. Fix both on `step-55-enum-proofs` (head `6d9f95c`; `git checkout -B fix-review-40 origin/step-55-enum-proofs`, `git push origin HEAD:step-55-enum-proofs`, no force), as the review recommends, read literally. No requirement text, manifest entry or model should change; if you find one must, say why.

- **FR1:** the PR body's FN model paragraph and choice 349 get a row (or are folded into row 60); the `proofs.md` record and both PR body records get an FO1 note; row 60's Result becomes "Right, as noted". Then check the table's claim both ways once more for any other record with a twin in the other file and no row.
- **FR2:** the vacuum note, in `proofs.md`'s "Vacuums and freezing never change it", the PR body's "One record the horizon made too broad" and the table's row 77, says what takes an xid by what the command does, as the review gives: a vacuum (`FREEZE` or not) that truncates a table's end at `wal_level` replica or logical, an `ANALYZE` that writes statistics, `VACUUM FULL`, `CLUSTER`. Check it with your own probe on 17 and 18 at both `wal_level`s, and keep the probe beside probe 10 on a `wip/step-55-review-40` branch based on `main` under `plans/models/step-55/` (only new files), reporting its commit.

Read first: `plans/plan-approved/rules.md`, `proofs.md` on the branch; the review file; on origin/main INDEX Decisions "The thirty-ninth review's fix (2026-12-03)".

Record the round in `proofs.md`. Anything needing a design choice the owner hasn't made is an open question with options and a recommendation, never decided by you. No new IDs; no INDEX Decisions edits. Run the checker (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain) to 0 problems, push, CI green, PR body (222,679 bytes; if your edits would take it past about 240,000, first move older round sections word for word to `plans/reviews/step-55-pr-history.md` on `main`) re-read before `gh pr edit` and read back after (a section for this review's fix; word INDEX lines so they don't depend on what INDEX has recorded yet; number your own choices from 373). In `proofs.md` and the PR body, name the kept model as `plans/models/step-55/` on `main`.

Finish everything before you report: the PR body posted and read back, and CI green on your final head, waited for (make the record in `proofs.md` before the last push, so the final head's run is the one you cite); if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, PR body size, one bullet per finding, the probe's results, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record its own choices in INDEX Decisions, as a new entry "The fortieth review's fix (2026-12-0x)", and correct the thirty-ninth entry's vacuum line to match. Copy the probe to `plans/models/step-55/` on `main`, then delete the wip branch. Update the state file.
2. Bring any open question to the owner, with options and a recommendation.
3. Then the forty-first review (pattern: `briefs/step-55-review-40.md`): PR #3, scope since `6d9f95c`, findings `FS1, …` to `plans/reviews/step-55-review-41.md`.
4. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
