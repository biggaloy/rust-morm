# Brief: step 03, fix round 7 (question 16)

Started 2026-12-09, done 2026-12-09 at `96518c4` (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

PR #7 (branch `step-03-contracts-freeze`, head `96ba57b`) raised question 16 in fix round 6. The owner chose (a): read INDEX Decisions "Step 03's question 16 (2026-12-09)" and "Step 03's question 15 (2026-12-09)" on origin/main, the earlier step 03 entries there, and PR #7's body (question 16's option a as you or your predecessor wrote it). Work on `step-03-contracts-freeze` (`git checkout -B s03-fix7 origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads.

- **Code and `contracts.md`:** build question 16 (a): the hidden per-type trait and `morm::field_value!(T)`; the reference blanket (copy or clone, no allocation for plain keys), `Option` and `&str` impls; writes by key and `.set` go through it; registrations for the types that exist now, with `contracts.md` naming step 13 for morm's other types and the derive's step for derived types; step 13's reference impl for reads brought forward. Tests: the probe's cases (`&i64`, `&&i64`, `&i32` and `i32` on an `i64` key, `&String` and `"a"` on a `String` key, `(&i64, "b")`, `.set` with `None`, `Some(3)`, `3`, `&3`, `&Some(4)` on an `Option<i64>`), the no-allocation test, and a compile-fail case for an unregistered hand-written type with a message naming the macro.
- **Plan text:** the README line for the macro, as a new requirement in step 50 beside the hand-written `SqlType` (R-1218) lines, in the README's style ("use this when"), new IDs from R-1296 and T-0334; any other requirement whose text the decision changes, listed by step; `manifest.json` and `coverage.md` in step. Write question 15's examples into `contracts.md` and remove the two `SPANS` entries that stood in for them.
- **Checks:** `decisions_by_step.py` 0 gaps on the branch and on a copy of the branch's `plans/` with origin/main's `INDEX.md`; `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from 64, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both the push and pull-request runs (waited for). If GitHub reports the PR conflicting with main, say so; don't merge main in. Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what changed, new and changed IDs by step, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX (new and changed IDs; next free T ID).
2. Review 3, the last full review under "Review cap" (scope `f5cf794`..head, including fix rounds 6 and 7, plus anything blocking left). Nits and anything left to `plans/backlog.md`, except what would make the library behave wrongly, lose data or mislead a user, which goes to the owner. Then PR #7 to the owner. Never merge without the owner's approval.
