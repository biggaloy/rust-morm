# Brief: step 55, the fortieth review

Done: `plans/reviews/step-55-review-40.md` at `34a330a`, FR1 and FR2 minor, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-55-review-40.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 55, PR #3 (repo `biggaloy/rust-morm`, branch `step-55-enum-proofs`, head `6d9f95c`). You did not write it. Scope: the changes since `ecc3553` (`git diff ecc3553 origin/step-55-enum-proofs`), the fix of the thirty-ninth review (FQ1, FQ2, in `proofs.md` and the PR body only), done as `rules.md` "Independent review" says, while confirming nothing since `9066409` regressed.

Read `rules.md`, `proofs.md` on the PR branch, and on `origin/main` `plans/reviews/step-55-review-39.md` and INDEX Decisions "The thirty-ninth review's fix (2026-12-03)".

Check:

- FQ1 and FQ2 really fixed as recommended: the table's heading and preamble say exactly what it covers, and that claim is true (sample at least a third of its 121 rows against the text they quote, and look for a statement in the steps, or a record that states a rule of a spare, with no row);
- the notes the fix added (FP1 notes, the vacuum note) right, and the vacuum claim on Postgres 17 and 18 (which commands take an xid);
- that no requirement text, manifest entry, `contracts.md` or `coverage.md` changed (`git diff ecc3553 origin/step-55-enum-proofs --stat`);
- CI green and the checker's totals (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain);
- the PR body accurate against the text, including choices 366 to 372.

Don't read or run `plans/models/` or `plans/wip/`. Only raise things that are wrong, missing or contradictory; don't re-litigate settled owner decisions; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-55-review-40.md`, committed to `main` (`git checkout -B review-40 origin/main`, `git push origin HEAD:main`, no force), findings numbered `FR1, FR2, …` with severity, ID, file, what's wrong, evidence and recommended fix. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, findings by severity.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record the review in the state file. If it found anything: bring design choices to the owner with options and a recommendation, record answers in INDEX Decisions, then a fix round with its own brief in `briefs/` (pattern: `briefs/step-55-review-39-fix.md`), then the forty-first review.
2. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
