# Brief: step 03, fix round 5 (question 14)

Started 2026-12-09, done 2026-12-09 at `f5cf794` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #7 (branch `step-03-contracts-freeze`, head `d2ea6d0`, main merged in) raised question 14 in fix round 4. The owner chose (a): read INDEX Decisions "Step 03's question 14 (2026-12-09)" on origin/main, the earlier step 03 entries there, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix5 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads.

- **Code and `contracts.md`:** `db.hold()` and `HoldOptions::hold()` become `#[track_caller]` functions returning `impl Future<Output = Result<Held>> + Send` (no boxing, no `IntoFuture`); `HoldStat` gains the creation location; a test that the location recorded is the caller's line, as far as this step can test it (the stub can capture it before returning); the no-allocation test still holds.
- **Plan text:** none expected; if any changes, list the IDs and keep `manifest.json` and `coverage.md` in step.
- **Checks:** `decisions_by_step.py` 0 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 58, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both the push and pull-request runs (waited for). If GitHub reports the PR conflicting with main, say so; don't merge main in. Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what changed, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check under "Review cap"): S3-1 to S3-5, question 13, S3-2 and question 14 built as decided, and anything blocking left, scope `6a2f400`..head. Review 3 only if review 2 finds something blocking. Nits to `plans/backlog.md`. Then PR #7 to the owner. Never merge without the owner's approval.
