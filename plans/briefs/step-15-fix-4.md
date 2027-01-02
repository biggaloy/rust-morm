# Brief: step 15, fix 4 (focused check 4)

Started 2027-01-02 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-15-reads` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below, from the branch's newest commit.

---

Read `plans/reviews/step-15-check-4.md` and INDEX Decisions "Owner answers (2027-01-01)", "Step 15's fix 3 (2027-01-01)" and "Step 15's focused check 4 (2027-01-02)" on origin/main. Work on `step-15-reads` (PR #40, head `2f623d95`; `git push origin HEAD:step-15-reads`, no force). You hold the next free IDs, R-1317 and T-0352; no other agent adds any.

Fix, as the check recommends, each with tests through real PgBouncers (1.20.1 and 1.26.1, prepared statements kept and not) on Postgres 15 to 18 that fail on `2f623d95`:

- **S15-28:** with the caches off behind a PgBouncer that keeps prepared statements, raw SQL survives an `ALTER TABLE`; its round trips come down to what the README's table says if that can be done soundly, otherwise the table says the true number for each setup.
- **S15-29:** raw runs don't push the app's cached statements out of PgBouncer, with many different raw texts too if it can be done; if not, say so in the README with the setting that helps. Never a wrong value because of morm's own raw runs.
- **S15-30:** the prepare and the run can't meet two server sessions with different types and decode wrongly: closed, not made rarer. If closing it costs a round trip or a transaction, stop on it and report options with costs.
- **S15-31:** a statement that may have committed is never run twice: `CALL`, `DO`, and anything else the retry can meet.
- **S15-32, S15-33:** every text the check names, R-1316's savepoint guard included, with its test obligation.
- **Nits S15-34 and S15-35.**

**S15-36** (the same wrong decoding with no raw SQL, on main) has its own design pass running now, `plans/reviews/cached-types-design.md`: don't build it, and don't let your fixes get in its way; say where they overlap.

Step text changes go in the step files and `manifest.json` (`text` and `block`); keep `budget.py` passing.

Keep the PR body short: a section for this round, your own choices continuing from the last, and a true CI line. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't print environment variables: some hold tokens. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed with evidence, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only the attribution lines the session currently gives.

End the PR body with the PR attribution lines the session gives.

---

## After it reports

1. Record it in the state file and INDEX.
2. A focused check; nothing blocking: merge PR #40, unless the owner wants S15-36 first; delete `wip/pooler-c2-panic`; start step 16.
