# Step 06, review 3 (the last review): PR #17 at `738a059`

This is review 3 of step 06 (bases, indexes and constraint names), PR #17, branch `step-06-bases-indexes`, head `738a059`. Under "Review cap" it's the last full review; anything found after it goes to the backlog, or to the owner if it would make the library behave wrongly, lose data or mislead a user. Scope: fix 2's commits, `git diff 57437c1 origin/step-06-bases-indexes` (`f58446a` to `738a059`).

On the PR branch I read `rules.md`, step 06's file and its Reads (`proofs.md` proofs 2 and 8), R-0961 (step 56), R-0367 (step 04), and step 29's R-0545 and step 32's R-0225 for the scratch build. On `origin/main` I read `plans/reviews/step-06-review-2.md`, INDEX's "Step 06's review 2", "Step 06's review 2 choices" and "Step 06's fix 2", and the PR body. I didn't read `plans/models/`.

The probes ran against throwaway Postgres 18.6 and 17.11 servers, and against probe test files compiled inside the PR's `morm-tests` crate. Nothing was committed to the PR branch. The servers, the probe files and the build folders were all in the worktree's scratch folder, and all of it has been deleted.

## Verdict

Nothing blocks. S6-11, S6-12, S6-13 and S6-15 are built as the owner decided, and each holds on 18.6 and 17.11. Choices 22 to 26 are sound. I found no regression in steps 04, 05 or 06's earlier work. There is one nit, S6-16, which goes to the backlog. PR #17 is ready to merge apart from the open question, which is the owner's. Below are three facts that bear on that question.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-16 | nit | R-0367; PR body choice 25 | Choice 25 names only one of the defaults S6-15 refuses that Postgres takes (`'5'` on `smallint`). Four more aren't named: `5` and `true` on text columns, and `'t'` and `'NaN'` on `boolean` and float columns. All of them are refused exactly as the field without `Option` already refuses them. The message's only advice for `'NaN'` ("a bare number") has no spelling, and `'NaN'::float8` compiles |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github`, `--code ...` and plain (PR head) | 1302 requirements, 338 test obligations, 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps (PR head and `origin/main`) |
| `budget.py` | 60 steps, 0 over the cap. 04, 06 and 56 are at 13%, 13% and 16%, and 41 at 98%, as the PR body says |
| `decisions_by_step.py` | PR head: 264 Decisions, 794 bindings, 0 gaps, as the PR body says. `origin/main` (`e39b947`): 277, 817, 0 gaps. Committed files unchanged on both |
| CI on `738a059` | 38/38 green (push and pull_request runs). `ci.yml` expects `tests/schema.rs`'s three tests |
| Merge with `origin/main` | Clean (`git merge-tree`, against `e39b947`). GitHub still showed `mergeable: UNKNOWN` while computing |
| Local unit tests | `morm` 71, `morm-core` 38, `morm-macros` 58, all pass |
| `tests/schema.rs`, `model_meta.rs`, `option_alias.rs` under `--cfg morm_mgr` | Pass on 18.6 and 17.11 (3, 1 and 1 tests), including `domains_and_postgres_18_not_null_names` |
| `manifest.json` | Changes exactly the four IDs that INDEX's "Step 06's fix 2" names: R-0167, R-0330, R-0961 and R-0367. `coverage.md` follows (R-0167's row) |

## S6-11 as decided

- **`sql_base` compares a domain as its base type.** `column_sql_tokens` gives the canonical `sql_base` for an `sql` morm doesn't know. In the pass case and on both servers (`tests/schema.rs`), `email_d` (with `sql_base = "text"`) to a `text` key and `text` to such a key build and hold. The mismatches are refused:
  - a domain said to be over `text` pointing at a `bigint` key;
  - `"Email_D"` (with `sql_base = "int8"`) pointing at a `text`-based key.
- **A type morm doesn't know, without `sql_base`, skips the check.** It's `?name` in `ColumnSql::SQL`, and `same_column_type` takes it as any type, on either side. `email_d` to `text` and the reverse compile with no `sql_base`. Postgres then decides when the models are built on scratch (step 29's R-0545). That's the same mechanism R-0225 already relies on for `filter` and `expr`. R-0167 calls it "the migration's scratch build", which is right. The brief's "step 30" is loose wording only.
- **Misuse is refused clearly.** I checked four misuses, each refused with a message that names the field and the fix:
  - `sql_base` without `sql`: "goes with `sql`".
  - `sql_base` beside a built-in `sql` such as `varchar(20)`: "a type morm knows, so it takes no `sql_base`".
  - An `sql_base` naming a type morm doesn't know: names the built-in type it should be, with an example.
  - An empty `sql_base`: refused.

  In a `#[morm::columns]` set, `sql_base` is refused by the set's list of field options (choice 22).
- **The README notice is loud and complete.** It has what it does, when it's right, what you give up and how to proceed, and the "use this when" line for `sql_base`. The PR body lists that line for step 50's table.
- **The mismatch message no longer tells you to change a column's type.** It reads: "the two columns' SQL types differ, and a foreign key's column must have its target's type. If one column's `sql` is a domain over the other's type, name that type with `sql_base = ".."` beside it". The built-in spellings still compare as one type, and still refuse a different type: `timestamp(3) with time zone`, `character varying(20)`, `TEXT` and `"text"` pointing at a `bigint` key are each refused.
- **R-0961 (step 56)** says a `PgDomain` column is compared as its base type, both ways, which is option (a) for the typed ids.

## S6-12 and S6-13 as decided

- **S6-12.** In `canonical_type`, a quoted name that Postgres would give unquoted is now the unquoted name: `"email_d"` is `email_d`. A quoted name that would spell a built-in type unquoted stays quoted: `"integer"` and `"decimal"` don't exist in Postgres, so they're left to it. A quoted catalog name such as `"text"` or `"int4"` is that built-in type. `"Email_D"` stays a different type, as in Postgres. Since a type morm doesn't know is no longer compared (S6-11), this matters only for telling known types from unknown ones. It's right either way, and the pass case and `tests/schema.rs` (column `c`, on both servers) cover it.
- **S6-13.** On 18.6, `pg_constraint` holds `{table}_{column}_not_null` for every NOT NULL column. That includes the primary key's columns, an identity column and a stored generated column (`gg_g_not_null`, `gg_i_not_null`). On 17.11 there are none. `#[model]` refuses a constraint of such a name, in the macro for columns it knows are NOT NULL and in a const assertion where only the compiler knows. Each of these was refused, naming the column and "on Postgres 18":
  - a `check_name` on a base's field (`t_stamp_not_null`);
  - `checks(constraint = "t_addr_city_not_null")` on a flattened column;
  - a CHECK named after a generated column (`t_g_not_null`);
  - a CHECK named after one column of a composite key (`u_b_not_null`);
  - a CHECK named after an identity column (`t_id_not_null`).

  A CHECK named after a nullable flattened column's name (`t_addr_zip_not_null`) compiles, as it should. An `Option` behind an alias with `not_null` counts as NOT NULL (`nullable_tokens` reads `not_null`).
- **R-0330's list is right on both servers.** It says an index or unique constraint can't take the table's name or a sequence's; any constraint can't take a NOT NULL column's name; and nothing can take `{table}_pkey`. On 18.6 a unique constraint named `t2_a_not_null` is refused ("constraint ... already exists") and a plain unique index of that name is taken, which is choice 24. On 17.11 the constraint is taken. The long table's five cut names in `tests/schema.rs` match `pg_object_name`'s unit test on 18.6.

## S6-15 as decided

I checked the three cases from review 2: `true` on `Option<i16>`, `5` on `Option<bool>` and `'x'` on `Option<i16>`. Each is refused, written out and through an alias, and so are the same defaults on `db_set` fields (`ui/fail/model_option_default_of_the_wrong_kind.rs`). An `OrDefault` field gets the same const assertion, but `OrDefault<T>` can't be a model field until step 17 (R-1301), so only the refusal can be seen today.

Nothing that should compile was refused. Each of these compiled on an `Option` field:

| Kind | Defaults |
|---|---|
| Dates and times | `'2026-01-01'` on a date, `'infinity'` on a `timestamptz` |
| JSON | `'{}'` and `'5'` on `jsonb` |
| Lists | `'{}'` and `'{1,2}'` on `int4[]`, written out and through an alias |
| Other quoted text | a quoted `uuid`; `'x'` on `varchar(10)`, padded `'x  '` on `char(3)`, `citext` and `"char"`; `'\x00'` on `bytea`; `'1 day'` on text |
| Numbers | `-5`, `1e3` on `f32`, `1.5` on `double precision` |
| Other | `5` on a domain morm doesn't know; `NULL`; `'NaN'::float8`; `db_set` with `0` and `'pending'` |

Five more defaults are refused that Postgres takes:

| Default | Column | Postgres stores |
|---|---|---|
| `'5'` | `smallint` | `5` |
| `'NaN'` | `float8` | NaN |
| `'t'` | `boolean` | `true` |
| `5` | `text` or `varchar(10)` | `'5'` |
| `true` | `text` or `bpchar` | `'true'` |

Postgres refuses the other wrong kinds S6-15 covers, on 18.6 and 17.11:

- a number on `jsonb`, `"char"`, `bit`, `interval` and `int4[]`;
- `true` on `numeric`.

Those five refusals are exactly what the same field without `Option` already refuses, through `DefaultLiteral`, `DefaultText` and R-0367's quoted-text check. R-0367's new sentence says so ("a bare number on a numeric column, `true` or `false` on `boolean`, quoted text on neither"), so the rule is the decision as written, not a regression. The record of it is S6-16.

## Choices 22 to 26

- **22** (`sql_base` is the whole compared type, only beside an `sql` morm doesn't know, naming a built-in type, and not a column set's option): sound. A set's columns can't be foreign keys (`#[morm::columns]` refuses `unique` and `fk`), so leaving `sql_base` out of sets loses nothing.
- **23** ("a type morm doesn't know" is anything outside the built-ins, `"char"` and lists of them, including `citext`, schema-qualified names and quoted names that aren't plain): sound. `citext` used to match only `citext`. That refused `citext` pointing at a `text` key, which Postgres takes on 18.6 and 17.11, and caught `text` pointing at a `citext` key, which Postgres refuses ("incompatible types: text and citext"). Leaving it to the scratch build swaps a false refusal for a late catch, under the README notice, which names "an extension's type". A schema-qualified name can't be resolved without the `search_path`, as review 2 said.
- **24** (NOT NULL names are reserved for unique constraints too, not for plain indexes): sound and correct on 18.6 (above).
- **25** (the default is checked against the column's type, and a type morm doesn't know takes any literal): sound. It's the only way JSON, dates and domains keep working, and it matches the field without `Option`. Its PR-body text is S6-16.
- **26** (R-0367 in step 04 gains one sentence): right and needed. The rule S6-15 adds is R-0367's own: literal defaults in `Default` and `new`, in `model_core.rs`, step 04's code. Without the sentence, the new check in step 04's code would follow no requirement, and R-0367 would still read as if literal defaults on an `Option` field weren't checked. The sentence matches the code: `default_kind_fits`'s three kinds, and any literal on a type morm doesn't know. It's tagged by `model_support.rs`'s `a_literal_default_is_of_its_columns_kind` and both trybuild cases, and step 04's budget stays at 13%.

## The open question (an out-of-range integer default on `Option<i16>`)

It's the owner's. What I found that bears on it:

- **Floats are already checked.** On an `Option` field, a float literal is already checked against its column's range: `1e300` on `Option<f32>` with `sql = "real"` is refused ("past the range of `real` ... Postgres refuses it"). So with (c), integers would be the only numeric kind left unchecked on an `Option`.
- **What else compiles today** and fails at the first insert that uses the default, on 18.6 and 17.11:
  - `default = "1e10"` on `Option<i32>`: "integer out of range". This is an integer written with an exponent.
  - `default = "-1"` on `Option<u8>`: step 05's `int2` column takes `-1`, and the column's range CHECK refuses the row.
  - `#[col(db_set, default = "100000")] h: i16`.

  Whichever option the owner picks, it should name these three as in its scope: `db_set` is already in (a)'s wording, while the exponent form and the unsigned range CHECK aren't.
- **Fractions.** Postgres rounds `1.5` into `smallint` as `2` and takes it (`default = "1.5"` on `Option<i16>` compiles), as the question says.

## Regressions

None found:

- **Fix 2 in practice.** Step 04's, 05's and 06's tests pass locally and in CI. The trybuild changes are the new cases, and the mismatch message's new wording in `model_foreign_keys_are_typed.stderr`.
- **`taken`'s new form** refuses the same names for the same objects as before: the table and sequences for relations, `{table}_pkey` for every object. It also adds the NOT NULL names for constraints.
- **`same_column_type`'s early return** on `?` can't touch a known type, since only an `sql` morm doesn't know, with no `sql_base`, gives `?`.
- **The S6-15 check** adds no error to a field whose default `Default` and `new` hold (`fills_now`).

## PR body

It's accurate on the fix 2 summary, its changed IDs, choices 22 to 24 and 26, the open question, the "use this when" lines, CI, budget and checker totals. Two exceptions:

- choice 25 is incomplete (S6-16);
- "Merges with `origin/main` (444ae5e) cleanly" names an older main, though it's still true against `e39b947`.

## Findings

### S6-16 (nit): choice 25's record, and the advice for `'NaN'`

- **IDs:** R-0367; the PR body's choice 25; `crates/morm-macros/src/model_core.rs` (`kind_check`'s message).
- **What's wrong:**
  - **Choice 25's record.** It gives `'5'` on `smallint` as the one default S6-15 refuses that Postgres takes. Postgres also takes `5` and `true` on `text`, `varchar` and `bpchar`, `'t'` on `boolean` and `'NaN'` or `'Infinity'` on a float column, and S6-15 refuses all of them.
  - **The message's advice.** "Write a default of the column's kind: a bare number on a numeric column" has no spelling for `'NaN'` or `'Infinity'`, and `'NaN'::float8`, a non-literal default that the check leaves alone, compiles.
- **Evidence:** on 18.6 and 17.11, `CREATE TABLE` takes `smallint default '5'`, `float8 default 'NaN'`, `boolean default 't'`, `text default 5`, `varchar(10) default 5`, `text default true` and `bpchar default true`. In a probe model each was refused on an `Option` field with `kind_check`'s message. The same defaults on the same fields without `Option` are refused by the existing checks (`i16`/`f64`/`bool` "can't take a quoted `default`", `String` "can't take a numeric literal" or "`true` or `false`"), so this isn't a new strictness for users.
- **Fix:** in the batch of nits, list the five in choice 25's record (or `proofs.md`). Optionally, add to the message: "for NaN or infinity on a float column, write `'NaN'::float8`".

## Is PR #17 ready to merge?

Yes, apart from the open question. Nothing blocks. S6-16 goes to the backlog. Nothing found would make the library behave wrongly, lose data or mislead a user.
