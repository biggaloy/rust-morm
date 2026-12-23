# Brief: step 06, fix round 1 (review 1, the owner's answers)

Done: all items fixed, head `57437c1`, CI green, no new IDs, 2026-12-23. Started 2026-12-18 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #17 (step 06, bases, indexes and constraint names, branch `step-06-bases-indexes`, head `ff380ff`) is in: `plans/reviews/step-06-review-1.md` on origin/main. The owner answered the PR's question and the review's three choices: read INDEX Decisions "Step 06 built", "Step 06's question", "Step 06's review 1" and "Step 06's review 1 choices" on origin/main, and PR #17's body. Work on `step-06-bases-indexes` (`git checkout -B s06-fix1 origin/step-06-bases-indexes`, `git push origin HEAD:step-06-bases-indexes`, no force). Read what step 06 reads, plus the parts of other steps and `contracts.md` the fix touches.

- **Merge main in first** if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). Step 09 (PR #16) may merge before you finish; it touches the same `model_core` helpers and adds a `FEATURES` entry: keep both sides, and take main in again before reporting if it has.
- **The PR's question (b):** every primary key, composite ones included, gets a `UK.pkey` entry and can be an upsert target; the `UK` duplicate check includes it, so a unique key whose name part is `pkey` is refused.
- **S6-1:** a base with an `fk` compiles from another crate or module (R-0139's `Tenanted` example as a test in the cross-crate fixture).
- **S6-2:** the foreign-key type check compares the columns' SQL types as Postgres would, not the Rust types: the review's three cases as tests on a real server.
- **S6-3:** two indexes differing only in sort direction or order of columns are not duplicates; only indexes Postgres would treat as the same are.
- **S6-4:** an explicit index name equal to the table's name, `{table}_pkey` or `{table}_{column}_seq` (and any other name the review lists) is a compile error.
- **S6-5 (a):** step 30's text says it refuses two models whose generated names collide, naming both, before any SQL runs. Plan text only in step 30.
- **S6-6 (a):** `#[col(flatten)]` works in a base, as R-0140 gives a base's fields every `#[col]` option. Tests.
- **S6-7 (a):** a foreign key and a column's `check` take an explicit constraint name, as R-0137 needs; it goes through the same fitting and clash detection.
- **S6-8:** step 06's R-0328, R-0329 and R-1297 say what the build does (every generated constraint name fitted and clash-checked; the clash message says to rename the column or the `checks` entry), with `coverage.md` and `manifest.json` updated.
- **S6-9:** an alias for `Option<T>` with a literal `default` compiles as `Option<T>` written out does.
- **S6-10** is queued; don't fix it, apart from keeping the PR body true.
- **Plan text:** change wording only as far as these require; changed IDs by step; `manifest.json` and `coverage.md` in step. **Add no new IDs** (step 12's fix holds them): fit new tests under existing IDs; if a new ID is truly needed, stop at a clean commit and report it.
- Budget: `contracts.md` is read by every step and step 41 is at about 98% of its cap. Steps 06, 09 and 12 are being fixed side by side and two of them change `contracts.md`: keep additions to the fewest words, run `budget.py` after taking main in, and if a step would go over the cap, stop at a clean commit and report it; don't narrow any step's reads yourself.

Keep the PR body short: a section for this round, your own choices continuing from 16, open questions. Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, `decisions_by_step.py` 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner hasn't made is an open question with options and a recommendation; don't decide it.

Finish everything before you report; if you must hand back early, say exactly what's left.

Report: head, CI, check results, how each finding and decision was fixed, changed IDs by step, the budget's top five, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX (changed IDs).
2. Review 2 (a check under "Review cap", scope `ff380ff`..head, leaving out what merges of main brought in); review 3 only if needed. Nits to `plans/backlog.md`. Then the coordinator merges, marks step 06 done and deletes the branch.
