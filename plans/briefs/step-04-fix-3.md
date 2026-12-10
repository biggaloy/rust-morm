# Brief: step 04, fix round 3 (review 2, question 5)

Started 2026-12-10, done 2026-12-10 at `dfb1e05` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #8 (step 04, branch `step-04-model-core`, head `dc2ddc4`) is in: `plans/reviews/step-04-review-2.md` on origin/main. The owner answered question 5 and the review's two choices: read INDEX Decisions "Step 04's question 5", "Step 04's review 2" and "Steps 04 and 10, review 2 choices" (all 2026-12-10) and the earlier step 04 entries on origin/main, and PR #8's body. Work on `step-04-model-core` (`git checkout -B s04-fix3 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force). Read what step 04 reads, plus the parts of steps 13 and 17 the fix touches.

- **S4-11:** the scale check also catches `dec(p,s)` and a quoted `"pg_catalog".numeric(p,s)` (and any other spelling Postgres accepts for numeric); the float range check compares values, not digits. Compile-fail and compile-pass cases for the review's examples.
- **S4-12 (a):** a quoted default that a `char(n)` or `varchar(n)` (any spelling Postgres accepts) would pad or cut is refused at compile time; R-0775's text as needed; checked on a real server.
- **S4-13:** R-0367, R-1301 and `contracts.md` say what the code does under S4-5 (a): an `OrDefault` field starts as `OrDefault::Default` and is never an argument of `new`.
- **S4-14 (b):** `was = "<old field>"` and `name = "<prefix>"` allowed beside `flatten`; the prefix through the name checks; tests; T-0336's text to match.
- **Question 5 (b):** R-1301's text: a model's `Serialize` leaves an `OrDefault` field's key out while it is `Default`; `OrDefault` gets `Deserialize` (a missing key reads as `Default`, a value as `Set(v)`), so a model reads back what it wrote; a test obligation if needed. This clears the `OrDefault::Default` gaps `decisions_by_step.py` shows with main's INDEX.
- **Plan text:** change wording only as far as these require; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1302 and T-0338; step 10 adds none this round.
- **Checks:** `decisions_by_step.py` with no step 04 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Don't merge PR #9 in. Merge main into the branch only if GitHub reports a conflict with main, and say so. Keep the PR body short: a section for this round, your own choices continuing from 29, open questions. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed and new IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 3, the last full review under "Review cap" (scope `dc2ddc4`..head, plus anything blocking left). Nits and anything left to `plans/backlog.md`, except what would make the library behave wrongly, lose data or mislead a user, which goes to the owner. Then the coordinator merges.
