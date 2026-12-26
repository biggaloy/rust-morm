# Brief: step 15, build part 2 (the owner's answers)

Done: head `13d75cc`, CI green, R-0387, R-1314, T-0295, T-0348 changed, one question, 2026-12-27. Started 2026-12-27 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-15-reads` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Step 15 (reads) is built in part: PR #40 (repo `biggaloy/rust-morm`, branch `step-15-reads`, head `8ca69b0`). Read `plans/plan-approved/rules.md`, `contracts.md`, `steps/15-reads.md` and what its Reads list names, the PR body, and INDEX Decisions "Step 15 built" and "Step 15's questions" (2026-12-27) on origin/main. Work on `step-15-reads` (`git push origin HEAD:step-15-reads`, no force). Step 32 is being built beside you and adds no IDs; new IDs, if any, start at R-1316 and T-0349. If you build, use a `CARGO_TARGET_DIR` inside your worktree and delete it when done. Don't start subagents of your own. If the permission system refuses something, don't rephrase the command to get past it; report it.

Build the owner's answers:

- **Q1:** record in `contracts.md` the hidden items choice 1 added (`HasPk::__GET` and `__KEY`, `Model::__decoders`, `RowSink::choose`/`chosen`, `KeyArg::Args`/`args`) and choice 2's `__private` traits, short, with what later steps (16, 18, 20, 22) may rely on; keep `budget.py` passing (step 41 at about 173,800).
- **Q2 (one `.q` with values):** `.q(text, &[..])` always takes a value slice, empty when none (`.q(" AND ", &[])`); remove `.q_with`. Change R-0387's example and step 45's T-0295 wording to match, in the step files and `manifest.json` (`text` and `block`), and the README and tests.
- **Q3:** reword R-1314 and T-0348 to "the same text the select list already writes, no cast added", in step files and `manifest.json`; add a loud README notice for hand-written extension types with no text form behind a pooler with the caches off; the test checks what the new text says.
- **Q4:** `#[view]` generates its own Ref type, so views get `fetch_ref` like models; tests (integration and trybuild where the Ref type's borrow rules matter).

Keep the PR body short: a "Part 2" section, questions 1 to 4 marked answered, your own choices continuing from 11. Before reporting: `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own.

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each answer was built, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Bring open questions to the owner.
2. Review 1 (deep), graded, under "Review cap"; fix, review 2, review 3 only if needed; then the coordinator merges.
