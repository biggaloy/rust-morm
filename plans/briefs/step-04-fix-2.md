# Brief: step 04, fix round 2 (questions 3 and 4)

Started 2026-12-10, done 2026-12-10 at `9576213` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-04-model-core` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #8 (step 04, branch `step-04-model-core`, head `9576213`) raised questions 3 and 4 in fix round 1. The owner took the recommendations: read INDEX Decisions "Steps 04 and 10, the owner's answers (2026-12-10)" and the earlier step 04 entries on origin/main, and PR #8's body. Work on `step-04-model-core` (`git checkout -B s04-fix2 origin/step-04-model-core`, `git push origin HEAD:step-04-model-core`, no force). Read what step 04 reads, plus step 07's and step 17's parts on `OrDefault` and `WriteOnly`, as far as the fix needs.

- **Question 3 (a):** `#[model]` refuses a `WriteOnly` field with an error naming views (step 07), with a compile-fail case; step 17's text says it gives `OrDefault` what a model field needs (reading from a row, `Serialize`), with a test obligation; `contracts.md` to match if it names these.
- **Question 4 (a):** a literal default with more digits after the point than the column's scale is refused at compile time (R-1299 and R-0775's text as needed), with a compile-fail case.
- **Plan text:** change wording only as far as the decisions need; list changed and new IDs by step; `manifest.json` and `coverage.md` in step. New IDs from R-1300 and T-0337 (step 10 uses R-1350 and T-0370 on).
- **Checks:** `decisions_by_step.py` 0 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

PR #9 (step 10) conflicts with this branch in `Cargo.lock`, two `Cargo.toml` files and `tests/tests/workspace.rs`; don't merge it in. Merge main into the branch only if GitHub reports a conflict with main, and say so. Keep the PR body short: a section for this round, your own choices continuing from 22, open questions. Before reporting: `check_coverage.py --step 04 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what changed, changed and new IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (changed and new IDs).
2. Review 2 (a check under "Review cap": S4-1 to S4-9, both questions' answers and questions 3 and 4 built as decided, scope `d398a2b`..head); review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then the coordinator merges (merge commit, full head SHA), marks step 04 done and deletes the branch.
