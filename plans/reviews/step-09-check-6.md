# Step 09, focused check 6 (fix 5)

PR #16, branch `step-09-validation`, head `17d9c0a`; check 5's head `f243637`; `origin/main` at `c48fb51` when this was written. This is a focused check under "Review cap" in `coordinator-briefs.md`: only what fix 5 changed (`git diff f243637 origin/step-09-validation`: `rules.rs`, the new ui fail case `model_rule_default_wrapped.rs` and its `.stderr`, and a field in the ui pass case `rule_default_cast_postgres_reads.rs`). I read `reviews/step-09-check-5.md`, INDEX Decisions "Step 09's focused check 5", "Step 09's check 5 choices" and "Step 09's fix 5", `briefs/step-09-fix-5.md`, and the PR body's "Fix round 5" section.

## Verdict

S9-17 is fixed as decided, and S9-18 (a) is fixed for every wrapping and comment form check 5 named and every other one I tried, with no false refusal from parentheses or `/* */`. Choices 31 to 33 are sound. One narrow comment form is read unlike Postgres and turns an unchecked default into a false refusal (S9-20). The DDL note is real: step 29 writes the models' defaults into DDL and its text has no guard (S9-21).

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-20 | blocks (narrow) | R-0292, R-0302; S9-18 | A `--` comment ends at a carriage return in Postgres, but runs on to the next `\n` in morm's reading, so `5 -- c\r+ 100` (Postgres stores 105) is now refused as breaking `min = 10`. At `f243637` it compiled unchecked |
| S9-21 | blocks (plan text, step 29; not PR #16) | R-0545 | Step 29 creates the models in scratch database B from their `default` text, with no guard: a default ending in `--` written on one line swallows the rest of the column list, and one with an unbalanced `)` can add a column |
| S9-22 | nit | R-0292; S9-18 | Postgres's string continuation, `'0' -- c` newline `'5'`, is one literal (`'05'`) but stays unchecked; it did before fix 5 too, and so does `'0'` newline `'5'` with no comment |

PR #16 isn't ready to merge until S9-20 is dealt with: a one-line fix and a test, fit for a focused fix. S9-21 needs no change on PR #16; it's a plan edit to step 29.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated |
| CI on `17d9c0a` | Green on both runs, push (`51261674439`) and pull request (`51261685271`): 19 of 19 jobs pass in each |
| Merge with main | `git merge-tree --write-tree origin/main origin/step-09-validation` (main at `c48fb51`): no conflicts; GitHub says `MERGEABLE`, `CLEAN` |
| The PR's tests, run locally | `cargo test -p morm-macros rules`: 15 passed |
| Probes | A local-only unit test calling `errors(..)` and `as_postgres_reads` at the head (and the S9-20 cases at `f243637`), one-field throwaway models in `tests/tests/` compiled with `cargo check` for the const-assertion paths (`len`), and SQL through `psql` on throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`). All deleted afterwards; nothing committed but this file. Cited per item |

## S9-18 (a): wrapped and commented defaults

Built as decided. At the head, beside `sql = "integer", min = 10` on an `Option<i32>`, each of these is refused as breaking `min = 10`: the seven in the ui case, and `((5) )`, `(-5)`, `integer /* c */ '5'`, `CAST /* c */ ('5' AS integer)`, `'5' /* c */ :: -- c` newline `integer`, `/* a /* nested */ one */ '5'::integer` and `((('5'::integer)))`. On a `String` with `len = "..=3"` (a const assertion), `('abcdef')`, `'abcdef' -- c` and `/* x */ ('abcdef')` fail to compile as breaking the `len`, and `('ab')` compiles. On 18.6 and 17.11, `CAST /* c */ ('5' AS integer)`, `'5' /* c */ :: -- c` newline `integer`, `/* a /* nested */ one */ '5'::integer` and `('5')::integer` as a column `DEFAULT` each store 5.

Text inside comments is never read: `( 50 ) /* (5) */`, `(/* (5) */ 50)` and `'50'::integer -- '5'::integer` compile beside `min = 10`, and so does `E'5\' -- '` (the `--` is inside an escape string). Partial parentheses stay as before: `-(5)`, `( (5) + 0 )`, `(5) + (0)` and `('5'::integer) + 0` compile unchecked; `('5')::integer`, `(('5'))::integer` and `CAST(('5') AS integer)` are refused as "a cast morm can't check", as at `f243637` (loud, and true: Postgres stores 5, but the literal is inside parentheses the rule doesn't peel). `$$5$$::integer` is refused the same way, unchanged. `(5, 6)` is peeled to `5, 6`, which is no literal, so it stays unchecked; Postgres refuses a row for an `integer` column anyway.

The one comment form read wrongly is a `--` comment ended by a carriage return (S9-20).

## S9-17: `OPERATOR(..)`

Built as decided. `'1'::int4 OPERATOR(pg_catalog.+) 2` compiles beside `min = 1` (the ui pass case) and beside `min = 10` (the unit test), as does `'1'::int4 operator ( pg_catalog.- ) abs(2)`. On 18.6 and 17.11, `'1'::int4 operator ( pg_catalog.- ) abs(2)` stores -1 and `'1'::int4 OPERATOR /* c */ (pg_catalog.+) 2` stores 3, so the forms with spaces and a comment before `(` that choice 33 accepts are Postgres's own. `masked[i + 8..]` can't go out of bounds: `word_at` has already checked the eight characters are there.

## Choices 31 to 33

- **31** (only the rules' reading): sound. `breaks_default` and the other messages quote `col.default`, the default as written (the ui `.stderr` shows it), and the model's own literal reading (step 04's) is unchanged, so nothing outside the rules sees the peeled text.
- **32** (comments everywhere): sound; Postgres reads a comment anywhere between tokens as space (probes above). An unclosed `/*` runs to the end: `5 /* unclosed` is read as `5` and refused beside `min = 10`; Postgres refuses the DDL (`unterminated /* comment`, both servers), so the default can't be used either way and the refusal is loud. Not raised.
- **33** (`OPERATOR` in any case, with space or a comment before `(`): sound (S9-17 above).

## Findings

### S9-20 (blocks, narrow): a `--` comment doesn't end at a carriage return

- **IDs:** R-0292, R-0302; S9-18 (choice 32).
- **File:** `crates/morm-macros/src/rules.rs`, `mask`: a `--` comment runs `while sql[i] != '\n'`. Postgres's lexer ends it at either newline character (`scan.l`: `non_newline [^\n\r]`, `comment ("--"{non_newline}*)`).
- **What's wrong:** `as_postgres_reads` now blanks each comment `mask` finds and reads what's left. With a carriage return, the comment swallows the rest of the default, so an expression is read as its first literal. `5 -- c\r+ 100` beside `min = 10` is refused as "`default = ...` breaks `a`'s own `min = 10`", though Postgres stores 105 and, being an expression, the decided rule leaves it unchecked. At `f243637` the same default compiled unchecked; fix 5 made the false refusal. The other way, `50 -- c\r- 45` is read as the literal `50` and passes `min = 10` while Postgres stores 5; it compiles, as an unchecked expression should, but on a wrong reading.
- **Evidence:** at the head, the unit probe gives the refusal above for `5 -- c\r+ 100` and none for `50 -- c\r- 45` (`as_postgres_reads` returns `5` and `50`); a model with `default = "50 -- c\r- 45", min = 10` compiles. At `f243637` both compile with no error. On 18.6 and 17.11, `integer DEFAULT 5 -- c\r+ 100` (sent through `EXECUTE E'...'`) stores 105, `pg_get_expr`: `(5 + 100)`; `50 -- c\r- 45` stores 5, `(50 - 45)`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It misleads: the message says the default breaks the rule when Postgres stores a value the rule takes. Nothing wrong at run time, no data lost, and the refusal is loud. Reachable only through a `\r` escape in the attribute's string, since Rust doesn't allow a bare carriage return in a string literal.
- **Fix:** in `mask`, end a `--` comment at `\n` or `\r`, as Postgres does. Tests: `5 -- c\r+ 100` and `50 -- c\r- 45` compile beside `min = 10` (in the unchecked table), and `5 -- c\r` is refused, in `a_cast_default_is_read_as_its_literal`.

### S9-21 (blocks, plan text): step 29 writes defaults into DDL with no guard

- **IDs:** R-0545 (step 29, "Create the models and objects in temporary database B"); R-0546.
- **Which steps write a column default into DDL:** step 29 is the only one that writes a model's `default` text. R-0545 creates the models in scratch database B, and step 29's Deliverables name "creating models in a temporary database". Step 30's ops (`ADD COLUMN ... DEFAULT`, R-0552's forward SQL) and step 39's `SET DEFAULT` (R-0565) write defaults from the `Schema` IR, which R-0546 reads through the catalog (`pg_get_expr`), so they get Postgres's own text, with no comments and balanced parentheses. Nothing earlier writes DDL from a model; the tests' tables are written by hand.
- **What's wrong:** step 29's text says nothing about how a default goes into the `CREATE TABLE` it writes, and the macro takes any default text (a model with `default = "5 -- five"` and one with `default = "1), y int DEFAULT (2"` both compile at the head). Written as `DEFAULT <text>` with the next column on the same line, a trailing `--` comment swallows the rest of the line; an unbalanced `)` ends the column early and can add one.
- **Evidence:** on 18.6 and 17.11, `create table g2 (id int, a integer default 5 -- five , b int default 7` newline `);` creates `g2` with columns `id` and `a` only, no error: `b` is gone. `create table g1 (id int, a integer default (5 -- five` newline `), b int default 7);` stores 5 and 7. `create table inj (id int, a integer default (1), y int default (2` newline `));`, the second default being `1), y int default (2` wrapped, creates a third column `y`.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behaves wrongly, and can lose data: database B would lack the columns after the default (or hold an extra one), so the IR built from the models is wrong and the diff plans to drop those columns from the live database, or to add one no model declares. `migrate` runs destructive changes only on a decision (R-0527), but the plan it shows is wrong.
- **Fix (step 29's text, R-0545):** say that each model's default is written as `DEFAULT (` + its text + a newline + `)`, so a trailing `--` comment ends at the newline and the parentheses hold the default in; and that `makemigrations` refuses, naming the model and field, a default whose text, outside strings, quoted names and comments, has parentheses that don't balance or that leaves a string, a quoted name or a `/* */` comment open, since such a text can reach past its column even when wrapped. A test in T-form: a model with `default = "5 -- five"` beside a later column, and one with `default = "1), y int DEFAULT (2"`; the first reads back with every column and default 5, the second is refused. (Refusing the unbalanced text at compile time in `#[model]` would be stronger, but that's step 04's code and contracts; step 29 is where the DDL is written.)

### S9-22 (nit): string continuation stays unchecked

- **IDs:** R-0292; S9-18 (a).
- **What's wrong:** Postgres joins two string constants separated by whitespace that holds a newline, and a `--` comment may sit before the newline: `'0' -- c` newline `'5'` is the literal `'05'` (on 18.6 and 17.11, `integer DEFAULT '5' -- c` newline `'0'` stores 50). After blanking the comment, `literal` doesn't read a continued string, so the default stays unchecked beside `min = 10` (unit probe at the head). The same is true of `'0'` newline `'5'` with no comment, at the head and at `f243637`: this predates fix 5 and isn't caused by the comment reading. With a `/* */` comment instead, Postgres refuses the default (syntax error, both servers).
- **Why a nit:** the default compiles unchecked, as every default morm doesn't read as a literal does, which the documented rule says; nothing is read wrongly. A literal written across lines in one attribute string is unlikely.
- **Fix (backlog):** have `literal` read Postgres's string continuation, or leave it unchecked and say so where the README lists what morm reads as a literal.

## What I didn't raise

- `('5')::integer`, `(('5'))::integer`, `CAST(('5') AS integer)` refused as a cast morm can't check: partial parentheses, unchanged since `f243637`, and loud.
- The queued S9-8, S9-9 and S9-19.

## Cleanup

The probe unit test and the probe model in `tests/tests/` were local only and are removed; the PR branch is untouched. The probe SQL, scripts and both throwaway servers' data directories were in `.claude/scratch/` of this checker's worktree (sockets under `~/.claude/scratch/c6s`); both servers are stopped and the folders removed.
