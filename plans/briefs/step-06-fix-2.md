# Brief: step 06, focused fix 2 (review 2, the owner's answers)

Done: S6-11 to S6-13 and S6-15 fixed, head `738a059`, CI green, no new IDs, one open question, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-06-bases-indexes` after a restart: in the same session, resume it with `SendMessage`; otherwise check the `autosave/` branch and the old worktree under `.claude/worktrees/`, then start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 2 of PR #17 (`plans/reviews/step-06-review-2.md`) is in on origin/main. The owner took every recommendation: read INDEX Decisions "Step 06's review 2" and "Step 06's review 2 choices" (2026-12-23). Work on `step-06-bases-indexes` (`git checkout -B fix origin/step-06-bases-indexes`, `git push origin HEAD:step-06-bases-indexes`, no force; head now `57437c1`). Merge `origin/main` in first if the PR no longer merges cleanly (regenerate `decisions_by_step.md` with its script). This is a focused fix.

- **S6-11 (a):** the foreign-key type check compares a domain through its base type where morm knows it: a new `#[col(sql_base = "..")]` option now, and step 56's text says a `PgDomain` id is compared through its base type. For an `sql` naming a type morm doesn't know and no `sql_base`, the compile-time check is skipped and step 30's scratch build reports Postgres's own error; a loud README notice says so, with a "use this when" line for `sql_base`. The error message no longer advises changing a column's real type. Real-server tests: a text domain to a `text` key, and the reverse.
- **S6-12:** a quoted name that is a plain lowercase identifier is read as the unquoted name in the type comparison.
- **S6-13:** Postgres 18's `{table}_{column}_not_null` names are reserved constraint names (cut to 63 bytes as Postgres cuts them); R-0330 is reworded to say which reserved names apply to indexes and which to constraints. Tests on 18.6 and 17.11.
- **S6-15:** a literal default of the wrong kind on an `Option` field (`true` on `Option<i16>`, `5` on `Option<bool>`, `'x'` on `Option<i16>`) is a compile error, as on the field written without `Option`. trybuild cases.
- **S6-14** is queued; don't fix it.
- **Plan text:** wording only as far as these require (steps 06 and 56); changed IDs listed; `manifest.json` and `coverage.md` in step. **Add no new IDs** (step 12's PR holds the next ones): if one is truly needed, stop at a clean commit and report it. Step 09 (PR #16) may merge before you finish; take main in again if it does, keeping both sides.

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 06 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing (step 41 is at about 99%: keep `contracts.md` additions to the fewest words; if a step would go over, stop at a clean commit and report), CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each item was fixed, changed IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 3 (a check, scope `57437c1`..head, leaving out merges of main); after that, focused checks only. Then the coordinator merges PR #17, marks step 06 done and deletes the branch.
