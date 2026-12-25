# Brief: step 14, build part 3 (the owner's answers and what's left)

Done: head `9973fdf`, CI green, new R-1313, one question (answered (a), the same agent writing it in), 2026-12-25. Started 2026-12-25 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-14-statements` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

You are finishing step 14 (statement caches and fragments) of the rust-morm build. Repo `biggaloy/rust-morm`. Two earlier agents built most of it in PR #35 (branch `step-14-statements`, head `020fbfd`, CI green); the PR body lists what's left. Read `plans/plan-approved/rules.md`, `contracts.md` (or the sections step 14's Reads list names), `steps/14-statements.md` and what its Reads list names; on origin/main, INDEX Decisions from "Step 14 built in part" to "Step 14's part 2 questions" (2026-12-25); and the PR body. Work on `step-14-statements` (`git push origin HEAD:step-14-statements`, no force). If step 30's PR #34 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own.

Owner's answers to part 2's questions:

- **Q5 (a):** step 17 depends on step 15 (the coordinator has changed INDEX's step table); write into step 17's text that its `RETURNING` rows use step 15's decoder choice (R-1309).
- **Q6:** T-0152's in-transaction sentence moves to step 20's T-0312, as Q2 did.
- **Q7 (b):** a held connection whose session ends with `transaction_timeout`'s `FATAL 25P04` returns `Error::TransactionTimeout` (still freeing its slot), as the pool does; a test; correct the step 12 rule's text where it says every ended session is `ConnectionLost`.
- **Q8 (a):** a hidden `Db` test hook reports which connection each run used; T-0306's "second run on another idle connection" case uses it, with `max` 1 and nothing waiting as well.

Then build and test everything else the PR body lists as left, on real Postgres 15 to 18, PgBouncer and the standby job where the case says: T-0311's slot rule with the connection budget full and every standby-job case (paused replay, a read at open on a real standby, the `xmin` change, `PREPARE TRANSACTION`, `DROP SCHEMA _morm` and `COMMENT ... IS NULL`, the `pg_resetwal` xid wraparound); T-0306's two processes, another client's `search_path` over ten windows, and 1.20.1's "every call right after the reset". If a case can't be built as written, stop and report it with options; don't drop it.

New IDs, if any, start at R-1313 and T-0348 (step 30, beside you, adds none). Step text changes in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing (step 41 at about 177,964 on your branch and 179,517 on step 30's: the two together must still fit, so add nothing step 41 reads unless you must).

Keep the PR body short: a section for this round, your own choices continuing from 13, and mark the questions answered. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, what you built and tested (against the PR's list of what was left), changed and new IDs, step 41's budget figure, your own choices, open questions, anything still left.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), then the review cap; then the coordinator merges (step 14 isn't one the owner approves).
