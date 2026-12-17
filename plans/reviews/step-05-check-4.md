# Step 05, focused check 4 (fix 3)

PR #14, branch `step-05-model-types`, head `fc05530`; review 3's head `b08d958`; `origin/main` at `a2c64f6` when this was written. This is a focused check under "Review cap" in `coordinator-briefs.md`, not a review. Scope: `git diff b08d958 origin/step-05-model-types` without what the merge of main (`38842cb`) brought in, which comes down to the three fix commits `ddaf2a7`, `034d4be` and `fc05530` (`git diff 38842cb origin/step-05-model-types`). I read `reviews/step-05-review-3.md` and `briefs/step-05-fix-3.md` on main, step 05's file on the branch, R-1208 and R-1213 in step 13's file for what the fix leans on, and the PR body's "Fix round 3" section. I didn't read or run `plans/models/`.

## Verdict

S5-16 and S5-17 are fixed as recommended. On Postgres 18.6 and 17.11, every list field the probe tried got the shape CHECK whatever its `sql` spelling, and a `Vec<u8>` on `bytea` in any spelling got none. Where morm can read the column at all, the CHECK refused exactly what morm refuses to read.

Two new findings, both about `Vec<u8>` on a column that isn't `bytea`, and both tied to the fix's open question:

- **S5-20 (nit):** choice 25 breaks a model that read correctly before. A `Vec<u8>` on a domain over `bytea` reads its rows, but its table now fails to create with 42883. This lasts only until step 13, which refuses that field at compile time anyway, so no release ever sees it.
- **S5-21 (blocks; part of the open question):** the open question understates the `_int2` case. A `Vec<u8>` on `_int2`, `_int4` or a domain over `int2[]` compiles, but morm can't read **any** row from that column, valid ones included (`{1,2}`, `{}`). The missing range CHECK is the smaller part of the problem. Nothing reads wrong and nothing is lost, but a field that compiles and never reads misleads a user. Option (c) leaves that in place until step 13.

PR #14 merges cleanly with `origin/main` (`git merge-tree` gives tree `5425a83`, with no conflicts). On that tree, `decisions_by_step.py` regenerates the committed file unchanged (235 Decisions, 745 bindings, 0 gaps). CI on `fc05530` is green, 36 of 36. Apart from the open question, which S5-21 belongs to, and S5-20, which closes with option (a), the PR is ready to merge.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S5-20 | nit | R-0190 (code), choice 25 | A `Vec<u8>` on a domain over `bytea` reads correctly, but its table now fails with 42883 until step 13 refuses it. Closes with the open question's option (a) |
| S5-21 | blocks (open question) | R-0201, R-0190 (code) | A `Vec<u8>` on `_int2`, `_int4` or a domain over an integer array compiles but reads no row at all, not only out-of-range ones |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 05 --code crates tests benches fuzz .github` | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py --code crates tests benches fuzz .github`, and plain | 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps. The count for step 05 naming step 13 stays 2, and R-0201's new mention ("step 13's `SqlType` check decides every other type's column") only says which step decides, which fits `_OWN`'s reason |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` | PR head: 233 Decisions, 742 bindings, 0 gaps, and the committed file matches. Trial merge with `origin/main` `a2c64f6` (tree only, nothing pushed): 235, 745, 0 gaps, and the file matches |
| CI on `fc05530` | 36/36 green (the push run and the pull_request run) |
| Merge with `origin/main` | Clean (`git merge-tree --write-tree`) |
| Local, rustc stable | `cargo test -p morm -p morm-macros -p morm-core`: 53, 31, 47, 3 passed (47: `an_array_is_read_after_any_type` is gone) |
| Local Postgres | `cargo test -p morm-tests --test model_types` on throwaway 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17/bin`), through `MORM_TEST_DSN`: 5 passed on each |
| Probe | A throwaway test file in `tests/tests/`, built with `--cfg morm_mgr`, run on both servers, then deleted (never committed). It made 18 one-field models, listed below. For each, it built the table from the model's own `__MORM_META` (column types and constraint definitions), plus a copy with no CHECKs, then put values into both and read the copy with `from_row`. The output was the same on 18.6 and 17.11. SQL probes ran through `psql` |

The probe's models: `Vec<u8>` on `text`, `jsonb`, a domain `bdom` over `bytea`, `_int2`, `_int4`, a domain over `int2[]`, `int2 ARRAY`, `BYTEA`, `"bytea"`, `bytea /* c */`, and with no `sql`; `Option<Vec<u8>>` on `PG_CATALOG.BYTEA` and with no `sql`; `Vec<String>` on a domain over `text[]`, `_TEXT`, `"pg_catalog"."_text"` and `pg_catalog . _text`; `Vec<Option<String>>` on `_varchar`.

## S5-16: fixed

`shape_check` now emits the shape CHECK for every field whose `Probe` says `IS_LIST`. The only exception is `Kind::Bytes` (a `Vec<u8>` or `Option<Vec<u8>>`, aliases included) whose `sql` is absent or `is_bytea`. `is_array` and its unit test are gone, and nothing else called it. Results on both servers:

- **`_` names in every spelling** (`_TEXT`, `"pg_catalog"."_text"`, `pg_catalog . _text`, and in the PR's own test `_text`, `"_text"`, `pg_catalog._text`): each table got `CHECK (array_ndims("v") = 1 AND array_position("v", NULL) IS NULL)`. The CHECK refused `{a,NULL}`, `{NULL}` and `{{a,b},{c,d}}` with 23514 naming `__CHK_<t>_v_shape__`, and morm refused each of those on read. `{a,b}`, `{}` and `[0:1]={a,b}` went in and read back.
- **`Vec<Option<String>>` on `_varchar`** got only `array_ndims`. `{a,NULL}` and `{NULL}` went in and read as `None` elements. `{{a,b},{c,d}}` was refused by both the CHECK and morm.
- **A domain over `text[]`** got the CHECK and behaved like `_text`. `array_ndims` and `array_position` take a domain over an array on both servers. This is the case the review's fix (a) gives over (b).
- **`Vec<u8>` on `bytea`:** `BYTEA`, `"bytea"`, `bytea /* c */`, `PG_CATALOG.BYTEA`, no `sql`, and in the PR's test `pg_catalog."bytea"` each got no shape CHECK, and morm read `\x0102` and `''`. A quoted `"BYTEA"` isn't `bytea` (Postgres: `type "BYTEA" does not exist`), and `is_bytea` doesn't take it either.
- **`Vec<u8>` on `int2 ARRAY`** got both the range and the shape CHECK. `{300,-1}` was refused by `_range__` and by morm with `OutOfRange` naming `v`; `{1,NULL}` and `{{1},{2}}` by `_shape__` and by morm.
- **The pinned texts:** `model_types_tests.rs` checks the three `_text` columns' shape texts and that `pg_catalog."bytea"` has none, word for word. The constraint count `6 + 11` is right: 6 range CHECKs, and 11 shape CHECKs for the 11 list fields other than the three `bytea` ones. `each_list_check_refuses_exactly_what_morm_refuses_to_read` covers the three `_text` columns on both servers.

Where the CHECK and morm part ways, it's only for a `Vec<u8>` on an array the integer rules don't read: there morm refuses every row (S5-21). R-0190's "every list field's array column also gets a shape CHECK" now holds for every spelling.

## S5-17: fixed

R-0201's sentence reads: "A list of an integer type or of `char` needs an array `sql`, and a single one an `sql` that isn't, and a `Vec<u8>` on a single integer column, `numeric` or `uuid` is a compile error; step 13's `SqlType` check decides every other type's column." That is the review's suggested wording, with one added "and". `manifest.json`'s `text` and `block` match the step file, and `coverage.md` needs no change, since the opening words are the same.

Against the code, the sentence claims only what step 05 checks:

- `fit` returns `BytesOnScalar` exactly when the column is one the integer rules read (an integer type, `numeric`, `uuid`) and not a list.
- On every other column, `fit` returns `Fit::Ok`. The probe's `Vec<u8>` on `text`, `jsonb`, `bdom`, `_int2`, `_int4` and a domain over `int2[]` all compiled.
- The sentence no longer names `CARRIES` or a "form", so R-1208's text form isn't left out.
- The PR body marks choice 21 as replaced by choice 25, whose reason ("`Vec<u8>` carries only `bytea` and integer arrays and has no text form") agrees with the new wording. The shape CHECK's code comment says the same.

## The fix's choice 25 (S5-20)

The facts hold on both servers. A `Vec<u8>` on `text`, `jsonb` or a domain over `bytea` gets the shape CHECK, and `CREATE TABLE` fails with 42883, "function array_ndims(text|jsonb|bdom) does not exist". Step 13 refuses each of them at compile time:

- R-1213 lets `Vec<u8>` carry only `bytea`, plus an integer array's `sql`.
- R-1208 accepts a type morm doesn't know, a domain made by hand among them, only for a type with a text form, which `Vec<u8>` doesn't have.

Does it break something that worked? For `text` and `jsonb`, no. morm couldn't read either before: `from_row` gave "error deserializing column 1" for `'abc'`, `'\x0102'`, `'"x"'` and `'[1,2]'`, so a table that now fails to create replaces a field that never read.

For a domain over `bytea`, yes, within step 05. morm reads such a column correctly: `\x0102` came back as `[1, 2]` and `''` as `[]`, because the server describes the column by its base type. Before the fix its metadata had no CHECK. Now the table morm's metadata describes can't be created, and the error names `array_ndims`, not the field.

Does it mislead a user? Not in any release. The window closes at step 13, which refuses the field at compile time naming it, and nothing ships before then. Until step 13, a reader of the 42883 is pointed at a function the user never wrote, so I grade it a *nit*: plan-wise it's a record of an interim state, and step 13 closes it.

**The clean fix:** make the case a compile error in step 05 instead of a failing CHECK. That is the open question's option (a), extended to every column that isn't `bytea` and isn't an integer array the rules read. It replaces the 42883 with a message naming the field, matches what step 13 will do, and closes S5-20 and S5-21 together. If the owner picks (b) or (c) for the open question, S5-20 goes to the backlog for step 13 to close.

## The fix's open question (S5-21)

The question: a `Vec<u8>` on `_int2` gets no range CHECK.

**Confirmed:** the integer rules don't read `_int2`, so `column_tokens` gives `IntColumn::Other`, `fit` returns `Ok`, and `check` returns `NO_CHECK` for `Kind::Bytes` on `Other`. The probe's `Vec<u8>` on `_int2` compiled and got only the shape CHECK, and `{300,-1}` went in on both servers.

**The open question leaves out the bigger part.** "A value outside `u8` can be stored, and morm refuses the row on read" is true, but morm refuses every row on that column: `{1,2}` and `{}` too, with "error deserializing column 1". The column's decoder is built against the column the `sql` names. With `_int2` read as `Other`, the decoder is the `bytea` one, which fails on an `int2[]`. The same holds for `_int4` and for a domain over `int2[]`. The same values on `int2 ARRAY` read fine. So the field compiles and can never be read. The missing range CHECK only matters once reading works. Nothing reads wrong and nothing is lost: every row is refused. Before fix 3 it was the same, since the fix didn't touch decoding.

**Grade: blocks**, because a field that compiles but never reads misleads a user. It belongs to the open question, so it goes to the owner with it rather than to a separate fix.

What this means for the three options:

- **(a)** A compile error for `Vec<u8>` on an `sql` the integer rules don't read, other than `bytea`. It removes a field that never worked, so it gives up nothing that works today. It also closes S5-20 if it covers `text`, `jsonb` and domains (above), and it matches step 13's R-1208 and R-1213. It's consistent with the integer rules already refusing `Vec<i32>` on `_int4` (`NotInt`). One build detail: `fit` is a `const fn` in `morm` over `SqlColumn`, while `is_bytea` lives in the macro, so the `bytea` test has to reach `fit`, for example as a flag in `SqlColumn`, or the macro emits the error itself.
- **(b)** Read `_int2`, `_int4`, `_int8` and `_numeric` as integer arrays. This has to fix the decoder, not only add the CHECKs. Since the decoder is built from the same `column_tokens`, it probably does, but that needs a test reading `{1,2}` through `_int2`, as well as the range CHECK test. A domain over an integer array would still compile and never read, as would a `Vec<u8>` on `text` or `jsonb`, so (b) alone doesn't close S5-20, or S5-21 for domains.
- **(c)** Queue it for step 13. This leaves, until step 13, a field that compiles and reads no row. Under "Review cap" item 5, that isn't queued quietly. Whether step 13 then refuses `Vec<u8>` on `_int2` depends on whether its cast-name and `CARRIES` reading treats `_int2` as an integer array ("a `Vec<u8>` field on an integer array's `sql` binds as that array", R-1213). If it does, step 13 must also give it a working decoder.

## Cleanup

The throwaway Postgres 18.6 and 17.11 servers under the worktree's `.claude/scratch/` (sockets under `~/.claude/scratch/s5c4`) were stopped and removed after this was written. The probe test file was deleted and never committed. The trial merge was tree-only (`git merge-tree`), and nothing was pushed to the PR branch.
