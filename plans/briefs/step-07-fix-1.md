# Brief: step 07, fix round 1 (review 1 and the owner's answers)

Done: head `fcc8d21`, CI green, new R-1307, T-0341, T-0342, two questions, 2026-12-24. Started 2026-12-24 (`isolation: worktree`, background, Opus, high effort). If its work isn't on `step-07-views` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh agent with the brief below. Use the attribution lines the session then gives.

---

Review 1 of step 07's PR #30 (`plans/reviews/step-07-review-1.md`) is in on origin/main. Read it and INDEX Decisions "Step 07 built", "Step 07's questions", "Step 07's review 1" and "Step 07's review 1 choices" (2026-12-24). Work on `step-07-views` (head now `5b028a1`; `git push origin HEAD:step-07-views`, no force). If step 28's PR #29 merges into main before you finish, take `origin/main` in (merge, never rebase), keeping both sides.

Fix, each with tests that prove it (on real Postgres 15 to 18 where it touches the database):

- **Question 1 (b):** `#[morm::columns]` sets get a macro-written `Deserialize` that refuses unknown fields; a flattened set in an `input` view or under `#[model(deserialize)]` parses as a nested object, whole, and in a `patch` view as `Patch<Set>`. Secrets inside a set keep every secret rule.
- **Question 2:** find the step that first writes a JSON schema and write into its text that `secret` fields are left out, with a test obligation; if no step writes schemas, narrow R-0175's schema clause to say so.
- **S7-1:** a secret field parses through a hidden seed whose error names the field but never echoes the value, in `input`, `patch` and `#[model(deserialize)]`, for every wrong shape.
- **S7-2:** `parse_rfc3339` refuses non-ASCII text before slicing; a test with the review's input and a fuzz-style sweep of short strings.
- **S7-3:** a `#[col(not_null)] Option<T>` field is `Patch<T>` in a patch view, so `null` is refused while parsing (R-0251).
- **S7-4:** a `Decimal` field refuses JSON floats, as `Numeric` does, taking a string or an integer only.
- **S7-5:** the `Deserialize` probe also catches `impl Deserialize<'static>`; check on the MSRV.
- **S7-6:** a new T- obligation in step 18's text for R-0243's `version` check (patch can't list it); step 17's R-1301 and T-0337 extended to an `input` and `patch` view's `OrDefault` field.
- **`OrDefault` in a patch view (a):** the field is `Patch<T>`, following `T`'s nullability (R-0247's three states, no new JSON form). Write it into step 07's or step 17's text, whichever owns it.

New IDs start at R-1307 and T-0341 (step 28, beside you, adds none). Step text changes in the step files and `manifest.json` (`text` and `block`).

Keep the PR body short: a section for this round, your own choices continuing from the last number. Before reporting: `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain at 0 problems, `check_step_refs.py`, `decisions_by_step.py` 0 gaps, `budget.py` passing, CI green on your final head, both runs (waited for; cancel your own superseded runs). Push after every finished edit and at least every 10 minutes. Use a local branch name of your own (others may be taken by other worktrees).

Anything needing a choice the owner has not made is an open question with options and a recommendation; do not decide it.

Report: head, CI, check results, how each finding was fixed, changed and new IDs, your own choices, open questions, leftovers.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

and keep the PR body ending with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX.
2. Review 2 (a check of the fix round), review 3 only if needed; then the coordinator merges (step 07 isn't one the owner approves).
