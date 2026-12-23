# Step 09, focused check 8 (fix 7)

PR #16, branch `step-09-validation`, head `f9095de`; check 7's head `81104d3`. A focused check under "Review cap" in `coordinator-briefs.md`: only what fix 7 changed (`git diff 81104d3 origin/step-09-validation`: R-0545 in step 29, its `manifest.json` entry, and `decisions_by_step.md` regenerated; plan text only). I read `reviews/step-09-check-7.md`, INDEX Decisions "Step 09's check 7 choices" and "Step 09's focused fix 7", `briefs/step-09-fix-7.md`, R-0545 in step 29 and in `manifest.json` on the branch, and the PR body's "Fix round 7" section.

## Verdict

Nothing blocks, and I found no nits. S9-23 and S9-24 are written into R-0545 as the owner decided, the refusal rule still catches every default that could change the DDL's structure, and the manifest matches the step file. PR #16 is ready to merge.

| ID | Grade | In short |
|---|---|---|
| (none) | | No findings; S9-25 is not used |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py` plain (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap; step 41 at 99% (177,886); step 29 at 24% |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated (worktree clean after the run) |
| `check_coverage.py --step 09 --code ...` | Not rerun, as the brief says; the coordinator ran it on `f9095de`: 0 problems |
| CI on `f9095de` | Green on both runs: push `51297354678` and pull request `51297372822`, both `success` |
| Merge with main | `git merge-tree --write-tree origin/main origin/step-09-validation` (main at `0938b5f`): no conflicts; GitHub says `MERGEABLE`, `CLEAN` |
| Probes | Throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`), each with `standard_conforming_strings = off` in `postgresql.conf`; statements sent through `EXECUTE E'...'` so the newline reaches the server. Both servers stopped and their data removed |

## S9-23: nested `/* */` comments

Fixed as decided. R-0545 now says the default is "read as Postgres's lexer then reads it (`/* */` comments nest)", and its test refuses `/* /* */ ' */ 1), y int DEFAULT (2 -- '`. That default tells the two readings apart: read with nesting, the comment is `/* /* */ ' */` and the `)` after `1` closes below zero, so it's refused; read without nesting, it's a comment, then the closed string `' */ 1), y int DEFAULT (2 -- '`, balanced, and would pass. On both servers, with the session's setting on, Postgres takes the wrapped form as `id, a, y, b`, so this default does reach past its column, and the refusal is what stops it. A builder who ends a comment at the first `*/` fails this test.

## S9-24: `standard_conforming_strings`

Fixed as decided. R-0545 says "Before it writes any DDL, database B's session sets `standard_conforming_strings = on`", and the refusal reads the text "as Postgres's lexer then reads it", which ties the reading of plain strings to that setting. The test runs on a scratch server whose setting is off and expects `'\' -- '), y int DEFAULT (2 -- '` to give database B only the declared columns.

Probe, on 18.6 and 17.11 with the setting off server-wide: after `SET standard_conforming_strings = on` in the session, `create table scs (id int, a text DEFAULT (` + that text + newline + `), b int default 7)` creates `id`, `a` (default `'\'::text`) and `b` only; without the `SET`, the same statement creates `id, a, y, b`. So the session setting is what makes the test pass, and a build that skips the `SET` fails it. The default is balanced and leaves nothing open when read with the setting on, so the refusal passes it, which is what the test needs to reach database B.

## R-0545 as a whole

- **Clear enough to build:** the order is stated (set the session's setting, then check, then write DDL), the wrapping is unchanged, and each test default has one expected outcome (read back, refused with model and field named and nothing written, or written with only the declared columns).
- **The refusal still covers every form:** plain strings (read with standard strings on), escape strings, dollar quotes, quoted names, `--` comments and nested `/* */` comments are each named, and "as Postgres's lexer then reads it" settles anything else the lexer decides, such as `$` inside an identifier (`x$a$` is one name, not a dollar quote). Reading bit and hex strings (`B'...'`, `X'...'`) or `U&'...'` as plain strings puts their ends where Postgres does, so they don't open a gap.
- **The manifest:** `text` and `block` of R-0545 in `manifest.json` match the step file's line word for word (the `text` starts with the list number, as other entries do). `coverage.md` didn't need to change; its row's prefix is the same.
- **`decisions_by_step.md`:** the only changes add step 39 to the steps that carry `standard_conforming_strings` for EG1 to EG8, since step 39 reads step 29; it's the tool's own output, and a rerun changes nothing.
- **PR body:** "Fix round 7" says what changed, accurately.

## What I didn't raise

- The queued S9-8, S9-9, S9-19 and S9-22.
- "database B's session" is singular. If step 29 writes database B's DDL over more than one connection, each one has to set the setting; the text already binds this, since it says the setting is set before *any* DDL is written, and the test (server setting off) fails a build whose DDL connection skips it.

## Cleanup

The PR branch is untouched. The probe script was in `.claude/scratch/` of this checker's worktree and is removed; sockets were under `~/.claude/scratch/c8s-*`, removed with the data directories. Nothing committed but this file.
