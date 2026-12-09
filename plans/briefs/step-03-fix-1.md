# Brief: step 03, the owner's answers (fix round)

Done: at `1c2c54c`, 2026-12-09, six new questions. Started 2026-12-09 (`isolation: worktree`, background, Opus, high effort). If its commits aren't on `origin/step-03-contracts-freeze` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` and the `autosave/` branches, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Step 03's PR #7 (branch `step-03-contracts-freeze`, head `303682c`) raised three open questions and a budget issue. The owner took every recommendation: read INDEX Decisions "Step 03's questions (2026-12-09)" on origin/main, and PR #7's body. Work on `step-03-contracts-freeze` (`git checkout -B s03-fix origin/step-03-contracts-freeze`, `git push origin HEAD:step-03-contracts-freeze`, no force). Read what step 03 reads (`rules.md`, `contracts.md`, `steps/03-contracts-freeze.md` and its Reads list), plus what this brief adds.

1. **Freeze the public query API.** Find the parts of steps 15 to 27 that define public entry points on `Conn`, `Db` and `Tx` (and the types they take and return), and add exactly those parts to step 03's Reads list (the `NN-name.md › <heading>` form). Then freeze their signatures in `contracts.md` and in the code, with stubs that name the step that fills them, and compile-time tests where a signature's shape matters. Don't build behaviour. If two steps define the same entry point differently, that's an open question with options and a recommendation.
2. **`PoolStats`** gets the four stale-session settings; find their names in the text that defines them (add that part to step 03's Reads).
3. **Stubs:** widen `rules.md`'s stub exception to cover the helper functions step 03 stubbed; check every `unimplemented!("step NN")` against INDEX's Steps and the step texts, and correct wrong numbers.
4. **Budget:** `contracts.md` grows, and every step reads it. Narrow step 14's Reads list to only the parts of steps 10 and 12 it relies on (keep `check_step_refs.py` at 0 gaps), and run `budget.py`: every step must stay under the cap. If one can't, stop and report it as an open question.

Keep the PR body short: add a section for this round, your own choices continuing from 22, open questions. Before reporting: `check_coverage.py --step 03 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, `budget.py` passing, CI green on your final head (waited for). Push at least every 15 minutes and before anything long.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, what was frozen (entry points by step), the budget table's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record it in the state file and INDEX. Then review 1 (deep) under "Review cap", graded; nits to `plans/backlog.md`. Fix, review 2, review 3 only if needed.
2. Then PR #7 to the owner. Never merge without the owner's approval.
