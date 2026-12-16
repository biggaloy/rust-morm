# Brief: step 04, fix round 4 (review 3, question 6)

Started 2026-12-10, done 2026-12-10 at `7d7861a` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 3 of PR #8 (step 04, branch `step-04-model-core`, head `dfb1e05`) is in: `plans/reviews/step-04-review-3.md` on origin/main. The owner took every recommendation: read INDEX Decisions "Step 04's review 3" and "Steps 04 and 10, review 3 choices" (2026-12-10) and the earlier step 04 entries on origin/main, and PR #8's body. Work on `step-04-model-core` (`git checkout -B s04-fix4 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force). Read what step 04 reads, plus the parts of steps 13 and 17 the fix touches.

- **Question 6 (b):** a bare number on a text column, or a quoted literal on a numeric column, refused at compile time; compile-fail cases.
- **S4-16 (a):** a quoted default is read as a literal only on the column types the decision lists; elsewhere it counts as a non-literal default under R-0367; tests for `jsonb`, `hstore`, `"char"` and a domain; correct choice 31's record in place.
- **S4-17:** read the column's float type; an `f32` field on `double precision` refuses a literal whose `f32` and `f64` roundings differ; tests with the review's examples.
- **S4-19:** R-1301 and T-0337 cover an `OrDefault` field inside a `#[morm::columns]` set (its key left out while `Default`, read back as `Default`).
- **S4-18:** step 10's fix writes it into step 41's text; don't touch step 41.
- **Plan text:** change wording only as far as these require; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1302 and T-0338; step 10 adds none.
- **Checks:** `decisions_by_step.py` with no step 04 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Don't merge PR #9 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. S4-15 and S4-20 are queued; don't fix them. Keep the PR body short: a section for this round, your own choices continuing from 39, open questions. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each item was fixed, changed and new IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check ("Focused check" brief) of `dfb1e05`..head against S4-16 to S4-19 and question 6; output `plans/reviews/step-04-check-1.md`. Anything that would make the library behave wrongly, lose data or mislead a user goes to the owner; nits to `plans/backlog.md`.
3. The coordinator merges (merge commit, full head SHA; the second of PRs #8 and #9 takes main in first), marks step 04 done and deletes the branch.
