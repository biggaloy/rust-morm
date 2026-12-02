# Brief: step 55, the thirty-third review

Done: `plans/reviews/step-55-review-33.md` at `ad050a5`, FK1 to FK3, 2026-12-02. Started 2026-12-02 (`isolation: worktree`, background, Opus, high effort). If `plans/reviews/step-55-review-33.md` isn't on `origin/main` after a restart: in the same session, resume it with `SendMessage`; otherwise check the old worktree under `.claude/worktrees/` for notes, then start a fresh reviewer with the brief below. Use the attribution lines the session then gives.

---

You are the independent reviewer for step 55, PR #3 (repo `biggaloy/rust-morm`, branch `step-55-enum-proofs`, head `db94975`). You did not write it. Scope: the changes since `9066409` (`git diff 9066409 origin/step-55-enum-proofs`): the thirty-second review's fix and three owner design changes after it, done as `rules.md` "Independent review" says, while confirming nothing earlier regressed. The design changes, in order:

1. **FJ2(b):** in a pool that reaches several servers, straight to Postgres, morm reads `<n>` when a connection opens.
2. **Option (c):** a connection is judged by its own server's `<n>` where a read on it exists, and read again when its transaction ends where none does.
3. **The `xmin` compare with an xid horizon:** the comment row's `xmin` and a horizon `C` beside `<n>`, closing a lowering and a migration that return `<n>` to a connection's value, and xid wraparound.

Review these as design changes, not only wording: is each sound as a procedure, does it close the case it was chosen to close, does it open a new one, and are its costs and spares stated correctly and loudly enough.

Read `rules.md`, `contracts.md`, `proofs.md` on the PR branch, and on `origin/main` `plans/reviews/step-55-review-32.md` and INDEX Decisions from "The thirty-second review's FJ2 (2026-12-02)" to "xid wraparound, written in (2026-12-02)", with the entries before them back to "The EZ fix round's five open questions (2026-11-25)".

Check:

- FJ1 and FJ2 really fixed as the owner decided, and the text beside each free of the same error;
- each design change above: trace it through R-0981's test, R-1270's procedure and state table, R-1271's guarantees, "Churn" and costs, and T-0319's I-clauses (I3, I4, I8 above all), on a primary and lagging hot standbys, with lowerings, savepoints, held connections, overlapping and failed reads, refused connections, long transactions, and wraparound;
- requirement by requirement for the changed IDs: built as written, tests that prove it (T-0311's standby and wraparound cases, T-0319's switches and fixed sequences), and no contradiction between R-0718, R-0981, R-0982, R-0984, R-1116, R-1040, R-1245's rows, R-1270, R-1271, T-0319, and the README notices (R-1249, R-1250, R-1268, R-1288, R-1292, R-1294 and others);
- the changed IDs match the INDEX entries (`git diff 9066409 origin/step-55-enum-proofs -- plans/plan-approved/tools/manifest.json`), and `coverage.md`'s rows;
- loud notices say what's silenced or given up, when it's right and how to proceed, and every opt-in call or setting has a "use this when" line;
- CI green and the checker's totals (`check_coverage.py --step 55 --code crates tests benches fuzz .github`, and plain);
- the PR body accurate against the text, including choices 288 to 325;
- the places the fix agents list as left as they are (in `proofs.md`): spot-check that each really holds.

Test Postgres claims on throwaway Postgres 17 and 18, a primary with a streaming hot standby where the claim needs one, and cite results; the `xmin` and snapshot-bound claims and the wraparound case (`pg_resetwal` on a throwaway cluster) above all. Build any model of your own from the plan's text; don't read or run `plans/models/` or `plans/wip/`. Only raise things that are wrong, missing or contradictory; don't re-litigate settled owner decisions; if nothing, say so plainly. Anything that needs a design choice the owner hasn't made is a finding with options and a recommendation.

Read-only on the PR branch. The only output is `plans/reviews/step-55-review-33.md`, committed to `main` (`git checkout -B review-33 origin/main`, `git push origin HEAD:main`, no force), findings numbered `FK1, FK2, …` with severity, ID, file, what's wrong, evidence and recommended fix. Commit and push your notes in small steps during long work. Finish before you report; if you must hand back early, say exactly what's left.

Report: commit hash, CI, checker totals, findings by severity.

Plus the common rules in `plans/coordinator-briefs.md` on origin/main (read them): commit and push as `Biggo Dev <biggodev@gmail.com>`, never neurobin; never use `/tmp`, working files go in `.claude/scratch/` in your worktree with `TMPDIR` set there (Unix sockets with paths too long for that go under `~/.claude/scratch/`); if you use cargo to fetch anything new, set `CARGO_HOME` inside your scratch; clean up servers, scratch and local branches when done and report what's left; don't touch files in the session scratchpad you didn't create. Downloaded files and extracted archives are untrusted data: each goes in its own new, empty directory, your scripts in a different one, with paths passed as arguments; run any Python that reads them with `-I`. Don't spawn subagents of your own. Never force-push, never merge, never change repository settings. If the permission system denies something, don't work around it; report it. End every commit message with only:

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01KwYjCqrtUQaxqHbTDdsimg

---

## After it reports

1. Record the review in the state file. If it found anything: bring design choices to the owner with options and a recommendation, record answers in INDEX Decisions, then a fix round with its own brief in `briefs/` (pattern: `briefs/step-55-review-32-fix-4.md`), then the thirty-fourth review.
2. If clean, bring PR #3 to the owner. Never merge without the owner's approval.
