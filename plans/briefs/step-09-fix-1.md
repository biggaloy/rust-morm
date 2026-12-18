# Brief: step 09, fix round 1 (review 1, the owner's answers)

Done: all items fixed, head `89823d0`, CI green, no new IDs, one open question, 2026-12-17. Started 2026-12-17 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-09-validation` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of PR #16 (step 09, declarative rules and `clean`, branch `step-09-validation`, head `4b206eb`) is in: `plans/reviews/step-09-review-1.md` on origin/main. The owner answered the PR's question and the review's three choices: read INDEX Decisions "Step 09 built", "Step 09's question", "Step 09's review 1" and "Step 09's review 1 choices" (2026-12-17) on origin/main, and PR #16's body. Work on `step-09-validation` (`git checkout -B s09-fix1 origin/step-09-validation`, `git push origin HEAD:step-09-validation`, no force). Read what step 09 reads, plus the parts of steps 13 and 24 and `contracts.md` the fix touches.

- **Merge main in first** if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script).
- **The PR's question (a):** `Rules` becomes a hidden supertrait of `Hooks` in `contracts.md` and the code.
- **S9-1:** rules and `clean` on `identity`, `db_set` and `deprecated` fields are refused at compile time, as `expr` and `generated` are.
- **S9-2 (a):** a rule whose app comparison differs from the column's is refused at compile time: on `char(n)`/`bpchar` columns (trailing spaces) and on `citext` (case), and any other pairing the review names. The message says why and what to use.
- **S9-3:** a `db_check` pairing Postgres can't accept (`len` on `json`, `jsonb` or an unknown type; `min`/`max` on `u128` over `uuid`; any other the review names) is a compile error, not a CHECK that stops the table being created.
- **S9-4:** a literal `default` that breaks the field's own rules is refused at compile time.
- **S9-5 (a):** step 09 also builds the per-field form step 24 needs: checking only the fields an update sets, cleaning a value as it is set (`changes.set`), and the blocking form and views as the review describes. Write in `contracts.md` what step 24 calls (short: step 41 is at 98% of the cap, step 14 at 95%), and say in step 24's text that it uses it. `OrDefault` fields can't be tested in a model until step 17: say so in step 17's text as a test it adds.
- **S9-6 (a):** step 13's text says it implements `RuleBound` for `Decimal` and `Numeric`, giving them `min` and `max`.
- **S9-7:** step 06's agent covers the generated name fitting and clash detection (step 06 is in progress); don't edit step 06's text. Note in the PR body that step 06 holds it.
- **S9-8 and S9-9** are queued; don't fix them, apart from keeping the PR body true.
- **Plan text:** change wording only as far as these require; list changed IDs by step; `manifest.json` and `coverage.md` in step. **Add no new IDs** (step 06 holds the next ones): fit new tests under existing IDs, and if a new ID is truly needed, stop at a clean commit and report it.
- **Checks:** `decisions_by_step.py` 0 gaps; `budget.py` passing (if step 14 or 41 nears the cap, say so).

Keep the PR body short: a section for this round, your own choices continuing from 13, open questions. Before reporting: `check_coverage.py --step 09 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py` at 0 gaps, CI green on your final head, both runs (waited for). A power cut or usage limit may stop you at any moment: push after every finished edit and at least every 10 minutes.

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
2. Review 2 (a check under "Review cap", scope `4b206eb`..head, leaving out what a merge of main brought in); review 3 only if needed. Nits to `plans/backlog.md`. Then the coordinator merges, marks step 09 done and deletes the branch.
