# Step 09, focused check 7 (fix 6)

PR #16, branch `step-09-validation`, head `81104d3`; check 6's head `17d9c0a`. A focused check under "Review cap" in `coordinator-briefs.md`: only what fix 6 changed (`git diff 17d9c0a origin/step-09-validation`: `mask` in `rules.rs` and its doc comment, a unit case each in two tables, a field in the ui fail case `model_rule_default_wrapped.rs` and its `.stderr`, two fields in the ui pass case `rule_default_cast_postgres_reads.rs`, and R-0545 in step 29 with its `manifest.json` and `coverage.md` rows). I read `reviews/step-09-check-6.md`, INDEX Decisions "Step 09's focused check 6", "Step 09's check 6 choices" and "Step 09's fix 6", `briefs/step-09-fix-6.md`, R-0545 on the branch, and the PR body's "Fix round 6" section.

## Verdict

S9-20 is fixed as decided and matches Postgres on 18.6 and 17.11. S9-21 (a) is written into R-0545 as decided, and the wrapping holds for every default a reader that reads as Postgres reads will pass. But the text doesn't say two things about *how* the refusal reads a default, and a builder who misses either lets a default through that adds a column to database B, the harm S9-21 was raised for: `/* */` comments nest in Postgres (S9-23), and a plain string's backslash depends on `standard_conforming_strings` (S9-24). Both are one-clause additions to R-0545 and its test. Choices 34 and 35 are sound.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-23 | blocks (plan text, step 29) | R-0545 | R-0545 doesn't say `/* */` comments nest. A refusal that ends a comment at the first `*/` passes `/* /* */ ' */ 1), y int DEFAULT (2 -- '`, and wrapped as R-0545 says, Postgres adds a column `y` |
| S9-24 | blocks (plan text, step 29) | R-0545 | R-0545 doesn't fix `standard_conforming_strings`. With it off on the scratch server, `'\' -- '), y int DEFAULT (2 -- '` passes a reader that takes `'\'` as a whole string, and Postgres adds a column `y` |

PR #16's code is ready: nothing blocks in `rules.rs` or the tests. S9-23 and S9-24 are R-0545's text, which this PR carries, so it isn't ready to merge until they're written in. That's a wording fix to one requirement, fit for a focused fix.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap; step 41 at 99% (177,789) |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated |
| CI on `81104d3` | Green on both runs: push `51293582091` and pull request `51293594367`, both `success` |
| Merge with main | `git merge-tree --write-tree origin/main origin/step-09-validation`: no conflicts; GitHub says `MERGEABLE`, `CLEAN` |
| Probes | SQL through `psql` on throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`), each statement sent through `EXECUTE E'...'` so the control characters reach the server. Both servers stopped and their data removed; nothing committed but this file |

## S9-20: a `--` comment ends at `\n` or `\r`

Built as decided. `mask` now runs a `--` comment while the character isn't `\n` or `\r`, which is Postgres's `non_newline [^\n\r]`; it's the only place in `rules.rs` that finds a comment's end, and `as_postgres_reads` takes its comments from `mask`. On both servers, `integer DEFAULT 5 -- c\r+ 100` stores `(5 + 100)`, `50 -- c\r- 45` stores `(50 - 45)` and `5 -- c\r` stores `5`, as the unit tables and the ui cases now expect (unchecked, unchecked, refused). No other character ends one: `5 -- c\x0b+ 100` and `5 -- c\x0c+ 100` store `5` on both, so a vertical tab or form feed stays inside the comment, as `mask` reads it. `\r\n` ends at the `\r`, and the `\n` is then space, which `trim` and `pg_space` take. A `--` inside a `/* */` comment or a string isn't a comment, and a `/*` inside a `--` comment isn't one, in `mask` as in Postgres. The doc comment and the ui case comments are true to the code.

## S9-21 (a): R-0545's text

The wrapping, `DEFAULT (` + text + newline + `)`, is safe for any text that leaves nothing open and whose parentheses, read as Postgres reads, never close below zero and end at zero: such a text is a balanced run of tokens inside one pair of parentheses, so it can't end the column; anything inside that isn't one expression (`1, y int`, a `;`) is a syntax error, and a whole `CREATE TABLE` that fails writes nothing. The trailing newline ends a final `--` comment, and a `\r` ends one too, so a comment can't reach the `)`. The test R-0545 names pins the "never below zero" reading, since `1), y int DEFAULT (2` has as many `(` as `)` and must still be refused; a count-only check would fail it. Line comments, escape strings, dollar quotes and quoted names are each named.

What the text leaves to the builder is how two of those forms are read, and in both the wrong reading lets an injection through (S9-23, S9-24).

## Choices 34 and 35

- **34** (the test written into R-0545, no T- ID): acceptable. `rules.md` asks that every `code` requirement end with a test tagged with its ID; R-0545 is `code`, and a test tagged `covers: R-0545` meets that without a T- obligation. None of step 29's T-0259, T-0265 and T-0327 is about defaults in DDL. The fix added no ID, as its brief asked.
- **35** (escape and dollar-quoted strings count as strings): sound; Postgres reads a `)` inside either as text, and a reader that didn't would refuse safe defaults such as `$$)$$`.

## Findings

### S9-23 (blocks, plan text): R-0545 doesn't say `/* */` comments nest

- **IDs:** R-0545 (step 29); S9-21.
- **File:** `plans/plan-approved/steps/29-schema-ir.md`, R-0545: "read outside strings (escape and dollar-quoted strings too), quoted names and comments", and "leaves ... a `/* */` comment open".
- **What's wrong:** Postgres nests block comments (`/* a /* b */ c */` is one comment); most SQL dialects and most hand-written scanners don't. The text doesn't say which, and the two readings disagree on where code starts. A reader that ends a comment at the first `*/` sees code that Postgres sees as comment, and the reverse; a quote in that stretch then hides Postgres's real code from the reader. The default `/* /* */ ' */ 1), y int DEFAULT (2 -- '` (one line) is, to such a reader, a comment, a closed string `' */ 1), y int DEFAULT (2 -- '`, and nothing else: balanced, nothing open, passed. To Postgres it's the comment `/* /* */ ' */`, then `1), y int DEFAULT (2`, then a line comment.
- **Evidence:** on 18.6 and 17.11, `create table nest (id int, a int DEFAULT (` + that text + newline + `), b int default 7)`, R-0545's wrapping, succeeds and creates columns `id`, `a` (default `1`), `y` (default `2`) and `b`: a column no model declares. The macro takes any default text without a rule beside it (check 6: `1), y int DEFAULT (2` compiles), so a model can carry this one.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behaves wrongly, as S9-21 did: database B holds a column no model has, the IR is wrong, and the diff plans to add it to the live database (or, with a default that drops a column instead, to drop one). Reaching it takes a default written to do it, but R-0545's refusal exists to catch exactly that.
- **Fix (R-0545's text):** say the default is read as Postgres's lexer reads it, with `/* */` comments nesting, and add to the test a default with a nested comment that hides a quote, such as the one above, refused. (`mask` in `rules.rs` already nests them; step 29 may reuse that reading.)

### S9-24 (blocks, plan text): R-0545 doesn't fix `standard_conforming_strings`

- **IDs:** R-0545 (step 29); S9-21.
- **File:** as S9-23.
- **What's wrong:** whether a backslash escapes a quote in a plain `'...'` string depends on the session's `standard_conforming_strings`: on (Postgres's default since 9.1), `'\'` is a whole string; off, `\'` is an escaped quote and the string runs on. R-0545 says to read escape strings as strings but not which way plain strings are read, nor that database B's session sets the setting. The scratch server comes from the user (`MORM_SCRATCH_URL`), and the setting can be off in its `postgresql.conf`, for its database or for its role. With it off, `'\' -- '), y int DEFAULT (2 -- '` is, to a reader that takes `'\'` as whole, a string and a line comment to the end: passed. To Postgres it's the string `'\' -- '`, then `), y int DEFAULT (2`, then a comment.
- **Evidence:** on 18.6 and 17.11, after `SET standard_conforming_strings = off`, `create table scs_off (id int, a text DEFAULT (` + that text + newline + `), b int default 7)` succeeds (with only a "nonstandard use of \'" warning) and creates `id`, `a` (default `''' -- '::text`), `y` (default `2`) and `b`. With the setting on, the same statement creates `id`, `a` (default `'\'::text`) and `b` only.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behaves wrongly, as S9-23, on a scratch server with the setting off.
- **Fix (R-0545's text):** say database B's session sets `standard_conforming_strings = on` before it writes DDL, and the refusal reads plain strings that way. (Making the reader follow the server's setting instead is the other choice; setting it is simpler and is the only reading the macro's own `mask` has.) Add to the test the default above, on a scratch database with the setting off, written as the plain string with every column kept.

## What I didn't raise

- The queued S9-8, S9-9, S9-19 and S9-22.
- `$1$...`: Postgres reads `$1` as a parameter, not a dollar quote (a tag can't start with a digit), and fails the DDL; any failed `CREATE TABLE` writes nothing, so a reader that disagrees there only refuses or fails loudly.

## Cleanup

The PR branch is untouched. Probe SQL was in `.claude/scratch/` of this checker's worktree; both throwaway servers are stopped and their data directories removed (sockets were under `~/.claude/scratch/c7s`, removed).
