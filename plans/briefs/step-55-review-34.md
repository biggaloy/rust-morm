# Brief: step 55, the thirty-fourth review

Done: `plans/reviews/step-55-review-34.md` at `42fc6f3`, FL1 to FL3 minor, 2026-12-03. Started 2026-12-03 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-55-review-34.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 55, PR #3 (repo `biggaloy/rust-morm`, branch `step-55-enum-proofs`, head `7743813`). You did not write it. Scope: the changes since `db94975` (`git diff db94975 origin/step-55-enum-proofs`), the fix of the thirty-third review (FK1 as the owner decided, option (a); FK2; FK3), done as `rules.md` "Independent review" says, while confirming nothing since `9066409` regressed.

Read `rules.md`, `contracts.md`, `proofs.md` on the PR branch, and on `origin/main` `plans/reviews/step-55-review-33.md` and INDEX Decisions "The thirty-third review's FK1 (2026-12-02)" and "The thirty-third review's fix (2026-12-03)", with the entries before them back to "The thirty-second review's FJ2 (2026-12-02)".

Check:

- each of FK1 to FK3 really fixed as decided and recommended, read literally, and the text beside each free of the same error; FK1(a) as a procedure: sound, closing the missing-row case at every read that can find no row, and opening no new one;
- requirement by requirement for the changed IDs: built as written, tests that prove it, and no contradiction between R-0981, R-1270, R-1271, T-0311, T-0319's I-clauses, R-1116, and the README notices (R-1288 and the rest);
- the changed IDs match the INDEX entry (`git diff db94975 origin/step-55-enum-proofs -- plans/plan-approved/tools/manifest.json`), and `coverage.md`'s rows;
- loud notices say what's silenced or given up, when it's right and how to proceed, and every opt-in call or setting has a "use this when" line;
- CI green and the checker's totals (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain);
- the PR body accurate against the text, including choices 326 to 336;
- the places the fix agent lists as left as they are (in `proofs.md`): spot-check that each really holds.

Test Postgres claims on throwaway Postgres 17 and 18, a primary with a streaming hot standby where the claim needs one, and cite results. Build any model of your own from the plan's text; don't read or run `plans/models/` or `plans/wip/`. Only raise things that are wrong, missing or contradictory; don't re-litigate settled owner decisions; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-55-review-34.md`, committed to `main` (`git checkout -B review-34 origin/main`, `git push origin HEAD:main`, no force), findings numbered `FL1, FL2, …` with severity, ID, file, what's wrong, evidence and recommended fix. Commit and push your notes in small steps during long work. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, findings by severity.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record the review in the state file. If it found anything: bring design choices to the owner with options and a recommendation, record answers in INDEX Decisions, then a fix round with its own brief in `briefs/` (pattern: `briefs/step-55-review-33-fix.md`), then the thirty-fifth review.
2. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
