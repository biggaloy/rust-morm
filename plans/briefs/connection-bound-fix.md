# Brief: the connection bound with slow server exits (R-0981, R-0650)

Started 2027-01-01 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `fix-connection-bound` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/pr-48-review.md`, "The library bug", INDEX Decisions "Owner answers (2027-01-01)" and R-0981, R-0650 and T-0311 in `plans/plan-approved/steps/` on origin/main. Work on a new branch `fix-connection-bound` from `origin/fix-test-timing-races` (PR #48, stacked on #47; their test helpers are needed) and open a PR to main that says it merges after #47 and #48. Add no new IDs (step 15 holds them): extend the texts of R-0981, R-0650, T-0311 and others; if a new ID is truly needed, stop and report it.

The bug: with slow server exits a pool of `max = 4` reaches 8 server processes, when a call replaces a stale connection (row A2) and when the *replace* action does at checkout. By reading, retiring by `max_lifetime`, `max_queries` or `recycle_when` does the same.

Build the owner's choice (a):
- **Row A2:** the pool's extra and the budget's count stay taken until the old connection's server process has ended, waited for in the background; the caller isn't delayed.
- **At checkout,** the *replace* action and the other retirements: the old process is waited for before the new open.
- Each wait ends at `wait_timeout` at the latest; R-0981 and the README say that the bound holds only for exits quicker than that.
- Settle the four points the review lists (the epoch's own step still happens after the open; the background task keeps the pool's budget share; a pool starting while an extra is taken; the next replacement going in its slot). A checkout's total wait must still respect its own `wait_timeout`.
- The idle and hot paths cost nothing more, and a cancelled call or a closed pool leaks neither the extra nor the budget.

Tests on real Postgres 15 to 18, deterministic (the helpers of PRs #47 and #48), that fail on the old code: the peak in every branch with slow and quick exits, cancellation, pool close, and an exit longer than `wait_timeout`; loom or unit tests where the shared state changes. `a_call_dropped…` expects the extra back at once and needs to wait for it. Behind a pooler, say what "process ended" means there and what the bound covers.

Step 15's PR #40 also changes `exec.rs` (branch `step-15-reads`, being fixed now): keep your change small, and say where the two conflict.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 14 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. An independent review (it's a design change in concurrent code), then the merge after #47 and #48.
