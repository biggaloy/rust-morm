# Brief: step 13, focused check 5 (fix rounds 3 and 4)

Done: `reviews/step-13-check-5.md` at `8f1d531`, S13-20 and S13-21 block (plan text), three nits, 2026-12-23. Started 2026-12-23 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-13-check-5.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise start a fresh checker with the brief below. Use the attribution lines the session then gives.

---

You are the independent checker for step 13's fix rounds 3 and 4 on PR #24 (repo `biggaloy/rust-morm`, branch `step-13-types`, head `4d6c47b`). You did not write them. This is a focused check under "Review cap" in `plans/coordinator-briefs.md` on origin/main: look only at what those rounds changed.

Scope: `git diff 3618b32 origin/step-13-types`, including the three merge commits of main (`5501310`, `18d19a6`, `199ba48`; look at their conflict resolutions, e.g. `git show --remerge-diff`). Read INDEX Decisions from "Step 13's review 3" to "Step 13's fix 3 choices" and "chrono unmaintained" on origin/main, `plans/briefs/step-13-fix-3.md` and `-fix-4.md`, and the PR body's fix round 3 and fix 4 sections (choices 19 to 30).

Check, grading every finding *blocks* or *nit*:

- **The merges:** every conflict keeps both steps' behaviour (step 06's bases, indexes, S6-15, S6-21 rules on bases; step 13's types); the regenerated `.stderr` files show what each case was written to show; choice 20 (`serial` kin cast as `int4`, `int8`, `int2`) is right and R-1212 says it.
- **S13-18 and the `Vec<u8>` answer (b):** integer and byte lists on underscore arrays work exactly as on the bracket spellings, with R-0201 matching; the round-trip test proves it on 15 to 18.
- **S13-19 (both):** R-1305 and T-0339 in step 41 and R-1306 and T-0340 in step 50 are clear, buildable, say what was decided, and fit (step 41 at 179,534 of 180,000; say whether the text could be shorter). R-1305's test-only switch (choice 25) can't leak into a user build.
- **chrono opt-in:** default features are `time`, `uuid`, `decimal`; tokio-postgres's chrono support is only behind `chrono`; `deny.toml` ignores nothing and `deny-chrono.toml` is exactly it plus the one ignore; nightly's deny job checks both builds; the README notice is loud with a "use this when" line; choice 23 (no `cargo audit` ignore, since audit only warns on unmaintained) holds for the pinned cargo-audit version. Every step text that assumed chrono by default is changed (search all step files on the branch for chrono types and `NaiveDate`, `DateTime<Utc>` and the like).
- **uuid (a):** without the feature, a UUID base is a compile error naming it; R-0050 says so.
- **Workflows:** nightly's property job and release's test job run the chrono type tests; the restart guard still matches; nothing else in the workflows changed beyond what the PR body says.
- **Checks:** `check_coverage.py --step 13 --code crates tests benches fuzz .github` and plain, `check_step_refs.py`, `budget.py`, `decisions_by_step.py`; CI green on `4d6c47b` (both runs); PR #24 merges cleanly with origin/main; the PR body accurate.

Don't re-litigate settled owner decisions or raise queued nits (S13-12 to S13-14, S13-16; the S6 and S9 nits). Don't read or run `plans/models/`. Say for each blocking finding whether it would make the library behave wrongly, lose data or mislead a user.

Read-only on the PR branch. The only output is `plans/reviews/step-13-check-5.md`, committed to `main` from a fresh `origin/main` (see the common rules on pushing to `main`), findings numbered from `S13-20`. Finish before you report.

Report: commit hash, CI, check results, findings by grade, and whether PR #24 is ready to merge.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCnP7obwgdCBB1DGo43

---

## After it reports

1. Record it in the state file and INDEX. Nits go to `plans/backlog.md`.
2. Nothing blocking: the coordinator merges PR #24 (merge commit, full head SHA; the token has the `workflow` scope), marks step 13 done and deletes the branch.
