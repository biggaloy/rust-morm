# Step 09, review 3 (a check)

PR #16, branch `step-09-validation`, head `b16ba92`; review 2's head `89823d0`; `origin/main` at `d5e3571` when this was written. This is review 3 under "Review cap" in `coordinator-briefs.md`: the last full review; after it, only focused checks. Scope: `git diff 89823d0 origin/step-09-validation` (`rules.rs`, `sql_type.rs`, `model_core.rs`, `rules_tests.rs`, `tests/tests/rules.rs` and three ui cases). I read `rules.md`, step 09's file and its Reads list on the PR branch; on `origin/main`, `reviews/step-09-review-2.md`, INDEX's "Step 09's review 2" and "Step 09's review 2 choices" entries, and the PR body.

## Verdict

S9-10 is fixed as decided for every literal the macro reads, S9-11 for the plain `varchar(n)` spellings, and the open question (a) is built as decided, with the "use this when" line saying what the owner chose. Choices 17 to 22 are sound. Nothing earlier regressed.

Three findings block, all narrow:

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-12 | blocks (owner's choice) | R-0302, R-0292, S9-10 | A typed literal default, `'{}'::text[]` or `'0'::integer`, isn't read as a literal, so it escapes the S9-10 check, though the README line says a literal default is checked. With `db_check`, every insert that leaves the field to the database fails |
| S9-13 | blocks (narrow) | R-0302, R-0292, S9-11 | S9-11's check misses `varchar(n)` with a collation: `varchar(3) COLLATE "C"` with `len = "4..=5"` compiles |
| S9-14 | blocks (narrow), outside the diff | R-0302, R-0292 | An `f64` field on `numeric(p, s)` takes a `min`/`max` finer than the scale: Postgres rounds a value at the bound past it. Present since the first build, not a regression |

PR #16 isn't ready to merge until these are dealt with. By "Review cap" item 5, each goes to the owner: fix now with a focused check, or queue with a loud README notice. S9-12 also needs the owner to choose how it's fixed.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap; step 41 at 99% (177,479), step 14 at 95% (171,587), as the PR says |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated |
| CI on `b16ba92` | Green on both runs (push and pull request): every job passes, including trybuild and integration on 15 to 18 over TCP and Unix |
| Merge with main | `git merge-tree --write-tree origin/main b16ba92` (main at `d5e3571`): no conflicts. No plan file changed since `89823d0` |
| The PR's tests, run locally | `cargo test -p morm --lib rules_tests`: 10 passed. `cargo test -p morm-macros rules`: 13 passed. `cargo test -p morm-tests --test rules` against throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`) through `MORM_TEST_DSN`: 3 passed on each. These match the PR body |
| Probes | Throwaway models in a scratch test file at the head, compiled with `cargo check`, and SQL through `psql` on 18.6 and 17.11. Deleted afterwards; nothing committed. Cited per item |

## S9-10: literal defaults

Fixed as decided for every default `model_core::literal` reads, with and without `db_check`:

- **Quoted numbers on number fields** are read as the number (`'0'`, `' -3 '`, `'5'`), and `NaN`, `Infinity` and `inf` are read in every spelling, signed or not, in any case. `NaN` breaks any bound, `Infinity` breaks a `max` and `-Infinity` a `min`. On 18.6 and 17.11, `float8` and `numeric` read `-nan`, ` NaN `, `+nan`, `+inf`, `INF`, `-Infinity` and `inf` as the macro does (`numeric` refuses `-nan`, so a table with that default fails when it's created, which is loud). Quoted text the macro can't read beside a bound (`'0x10'`, `'1_000'`, `'five'`) and a boolean are refused with the message choice 17 gives. A quoted number on `numeric(p, s)` is still refused by step 04 (S4-16), so rounding there can't get past the check.
- **A bare number or boolean on a text field** is checked as the text Postgres stores. I checked `number_as_text` against both servers for 22 forms, the unit test's 14 and also `1e0`, `0.0e5`, `1.5e5`, `00.5`, `1e+0`, `0e-2` (`0.00`), `10e-1` (`1.0`) and `1.5E+2`. Each matched, as did `true` and `FALSE` (stored as `true` and `false`).
- **Lists:** `array_count` agrees with `cardinality` on the cases I tried (`'{ a , b }'` is 2, `'{"a,b",NULL, c }'` is 3). `'{a,b}'` beside `len = "..=1"` on `varchar(1)[]` is refused. A nested list, a list with its dimensions written, `ltree[]` and `box[]` are refused beside `len`, saying why. A bare number on a list field is refused.
- **`bytea`:** the hex form, spaces between pairs (`'\x 0102'` and `'\x01 02'` are 2 bytes on both servers) and the escape form agree with `byteain`.
- **Which measure applies** follows the field's type through the const assertions, as `db_check`'s does. A text default on `json` is counted as written (`'abc'` beside `len = "1..=2"` is refused).
- **What stays unchecked:** a default `literal` doesn't read, such as `now()`, `(5)` or `E'...'`, and a typed literal (S9-12).

The check is conservative where Postgres rounds. A number is compared as the decimal written, so `0.10000000001` beside `max = 0.1` on an `f32` is refused although `real` stores it as the bound. Choices 16 and 17 say so, and since rounding is monotonic, no default that passes is stored past a bound.

## S9-11: `len` past `varchar(n)`

Fixed for `varchar(3)`, `character varying(3)`, `pg_catalog.varchar(3)` and `"varchar"(3)`: each refuses `len = "4.."` at the `len`. The check only fires when the field is text (`text_only`), so a list on `varchar(3)[]` isn't touched. The spelling with a collation is missed (S9-13).

## The open question (a)

Built as decided. With or without `db_check`, `len` and `choices` on text are refused over `jsonb`, `JSONB`, `pg_catalog.jsonb`, `"char"`, `pg_catalog.char`, `U&"char"`, `name`, `pg_catalog.name` and `"name" collate "C"`. On 18.6 and 17.11, `pg_catalog.char` is the one-byte `"char"`, and a bare `char` is `character(1)`, which the code leaves to S9-2's `bpchar` refusal. The rules are kept on `json`, a domain, `text collate "C"` and a type morm doesn't know, and a list of any of these is a list. Each refused case gives one message. The "use this when" line says what the owner chose: what a text rule checks, that domains and collations aren't seen without `db_check`, and that the three types are refused.

A `String` on other built-in types that rewrite text (`uuid`, `boolean`, `integer`, `numeric`, `inet`, `tsvector`) also takes `choices` and `len`. That isn't a gap in this step: tokio-postgres's `String` accepts only `text`, `varchar`, `bpchar`, `name`, `unknown`, `citext` and `ltree`'s types. Such a field fails at bind and read whatever its rules say, which is a matter for step 05, not for a rule.

## Choices 17 to 22

- **17** (quoted text on a number field): sound. The spellings match both servers. Refusing `'0x10'` and `'1_000'` is conservative and is said so in the message.
- **18** (a bare number on text): sound, and checked on both servers (above).
- **19** (lists): sound. Every built-in type in the `counts_list` list uses `,`, and `box` doesn't. An unknown type is refused beside `len` rather than guessed.
- **20** (`bytea`): sound. It assumes `standard_conforming_strings`, which is Postgres's default and what `literal` already reads (backslashes kept).
- **21** (one message per mistake): sound.
- **22** (spellings of the types that rewrite text): sound. See above.

None of these contradicts the plan or a decision. The PR body is accurate: test counts, choices and the "use this when" lines. The body's choice 16 keeps its round-1 wording and adds "(Incomplete, as review 2's S9-10 found; ...)". The record could correct that in place under "Review process" item 2, but that's a records matter and doesn't block.

## Findings

### S9-12 (blocks; the owner chooses the fix): a typed literal default escapes the check

- **IDs:** R-0302, R-0292; S9-10.
- **File:** `crates/morm-macros/src/rules.rs`, `sent` (through `model_core::literal`, which reads only a bare number, `true`/`false` or a plain quoted string).
- **What's wrong:** `'{}'::text[]` and `'0'::integer` aren't read as literals, so the S9-10 check never sees them. `CAST('0' AS integer)` and `integer '0'` aren't read either. Postgres's documentation calls these "constants of other types", and `'{}'::text[]` is the usual way to write an empty-array default. The `db_check` "use this when" line says "a literal `default` is checked against the rule at compile time ... a default that isn't a literal, such as `now()`, isn't checked". A user who writes `'{}'::text[]` is told the default was checked, and it wasn't.
- **Evidence:** at the head, `#[col(default = "'{}'::text[]", len = "1..", db_check)] cast_list: Option<Vec<String>>` and `#[col(default = "'0'::integer", min = 1, db_check)] cast_int: Option<i32>` compile. On 18.6 and 17.11, a table with those defaults and the CHECKs morm writes (`cardinality("cast_list") >= 1`, `"cast_int" >= '1'`) refuses each insert that leaves one of the two columns out, with `23514`, and takes the insert that sets both.
- **Would it make the library behave wrongly, lose data or mislead a user?** It would behave wrongly and mislead, the same way as S9-10. With `db_check`, every insert that relies on the default fails. Without it, the table holds a value the rules refuse, and the app then refuses that row on its next write. The README line says the default was checked.
- **Options:**
  - (a) *Recommended.* Read a literal with a cast to a type, `'x'::T`, `CAST('x' AS T)` or `T 'x'`, as the literal inside, and check it as S9-10 does. A cast to the column's own type, in any spelling the code already reads, stores the literal as that type would. A cast to another type (`'5'::numeric` on a `text` column) or a chain of casts is refused beside a rule, saying to write the default as a plain literal. The README line names `'{}'::text[]` among the forms checked. Tests: cases in `a_literal_default_the_rules_refuse_is_refused`, and a ui case.
  - (b) Leave the code as it is and reword the "use this when" line: "only a plain literal is checked, a bare number, `true`, `false` or a quoted string; a cast such as `'{}'::text[]`, or a function such as `now()`, isn't". This is a wording-only fix, but it leaves the usual array default unchecked.

### S9-13 (blocks, narrow): S9-11's check misses `varchar(n)` with a collation

- **IDs:** R-0302, R-0292; S9-11.
- **File:** `crates/morm-macros/src/rules.rs`, `checks` (`if let Stores::Varchar(n) = stores(sql)`). `stores` doesn't read `varchar(3) COLLATE "C"` as `Varchar(3)`.
- **What's wrong:** `#[col(sql = "varchar(3) collate \"C\"", len = "4..=5")] vc_coll: String` compiles at the head, while the same field on `varchar(3)`, `character varying(3)`, `pg_catalog.varchar(3)` or `"varchar"(3)` is refused. Without `db_check` a collation is allowed, so this is S9-11 again: no value the column holds keeps the rule. The README line's "a collation isn't seen without `db_check`" is about how a collation compares text. It doesn't cover a column length the macro can read.
- **Evidence:** on 18.6 and 17.11, `varchar(3) COLLATE "C"` stores `'abc  '` as `abc` (`char_length` 3) and refuses `'abcd'` with `22001`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It would behave wrongly, as S9-11 did, but only for a rule no stored value can keep. Most such inserts fail loudly with `22001`. A value padded with trailing spaces is stored cut, and the app then refuses that row on its next write.
- **Fix:** read the length of `varchar(n)` (and its other spellings) when a `COLLATE` clause follows, for S9-11's check. Test: add the spelling to the ui case or to a unit test.

### S9-14 (blocks, narrow; outside this round's diff): a float bound finer than `numeric(p, s)`'s scale

- **IDs:** R-0302, R-0292.
- **File:** `crates/morm-macros/src/rules.rs`, where a bound is checked against the field's type (choice 4). Nothing compares an `f64` field's bound with the scale of a `numeric(p, s)` column.
- **What's wrong:** an `f64` field on `numeric(5,1)` with `max = 0.25`, or on `numeric(5,-1)` with `max = 5.0`, compiles with or without `db_check`. The app takes a value at the bound, and Postgres rounds it to the column's scale, past the bound. The rule and the column then disagree, which is the pattern step 05 already refuses for `i32` on `numeric(5,2)` and for `i64` on `numeric(5,-1)`. Rounding is monotonic, so a bound the scale holds exactly is safe. Only a bound with more digits after the point than the scale (or, under a negative scale, a bound that isn't a multiple of `10^-s`) is reached. This isn't in the diff since review 2: the code has done this since the first build, and no earlier review raised it.
- **Evidence:** at the head, the fields `#[col(sql = "numeric(5,1)", max = 0.25, db_check)] Option<f64>`, `#[col(sql = "numeric(5,-1)", max = 5.0, db_check)] Option<f64>` and `#[col(sql = "numeric(5,1)", min = 0.25, max = 9.95, db_check)] f64` compile. On 18.6 and 17.11, `0.25::float8` is stored in `numeric(5,1)` as `0.3`, `9.95` as `10.0`, and `5::float8` in `numeric(5,-1)` as `10`. An insert of `0.25` as a `float8` parameter into `numeric(5,1) CHECK (c <= '0.25')` fails with `23514`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It would behave wrongly, but only for a bound finer than the column's scale. With `db_check`, a value the app took fails the insert. Without it, the stored value breaks the rule, and the app refuses that row on its next write. Rounding a value to the column's scale is step 05's, not this step's.
- **Fix:** refuse a `min` or `max` on a float field whose `sql` is `numeric(p, s)` when the bound needs more digits than the scale keeps, saying to round the bound or widen the scale. This is the check `literal_check` already makes for a default (`fits`). Test: a case in `other_rules_that_cant_work_are_refused`, and the allowed form (`max = 0.2` on `numeric(5,1)`) compiling.

No nits.

## Cleanup

The probe test file was in the worktree's `tests/tests/` only while it compiled and was deleted, and the probe SQL was in `.claude/scratch/` of this reviewer's worktree. Both throwaway servers (data directories in that scratch folder, sockets under `~/.claude/scratch/r09r3`) are stopped and removed.
