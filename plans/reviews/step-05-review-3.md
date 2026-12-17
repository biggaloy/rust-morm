# Step 05, review 3 (the last full review)

PR #14, branch `step-05-model-types`, head `b08d958`; review 2's head `1bb0201`; `origin/main` at `5dc488d` when this was written. This is review 3 under "Review cap" in `coordinator-briefs.md`: the last full review; after it, only focused checks. Scope: `git diff 1bb0201 origin/step-05-model-types` without what the merge of main (`e21f7f7`) brought in, which comes down to the five fix commits `0c099cc`, `d1865df`, `e63151b`, `130f5f8` and `b08d958`. I read `rules.md`, step 05's file and its Reads on the PR branch, and the parts of steps 06 (R-0328, R-0326, R-1297, R-0329) and 13 (R-1208, R-1212, R-1213, R-1302) the fix's text leans on. On main I read `reviews/step-05-review-2.md`, INDEX's "Step 05's review 2" and "Step 05's review 2 choices", and the PR body. Grades follow "Review process". I didn't read or run `plans/models/`.

## Verdict

S5-12, S5-13 and S5-14 are fixed as the owner decided. On Postgres 18.6 and 17.11, a probe of 34 list models (every integer and `NonZero*` element type, `Vec<u8>` on `int2[]`, `char` on `text`, `varchar`, `varchar(n)` and one-character `bpchar` arrays, `String`, `bool`, `f64` and `serde_json::Value` lists, with and without `Option` elements and an `Option` around the list, through type aliases, on explicit arrays spelled `[]`, `[ ]`, `[][]`, `ARRAY`, `array[3]`, `ARRAY[2]`, quoted and `pg_catalog.`-qualified) found that the CHECKs take a value exactly when morm reads it, with one exception: an array `sql` spelled with Postgres's `_` name, such as `_text` (S5-16).

Two findings block and two are nits. None makes the library read a wrong value or lose data:

- S5-16: a list field on an `sql` such as `_text` gets no shape CHECK, so a `NULL` element or a second dimension goes in and morm then refuses the row on read. R-0190 promises the CHECK for every list field's array column.
- S5-17 is a wording fix: R-0201's new sentence says more than step 05 builds for `Vec<u8>`, and its reason for step 13 ("a type's `CARRIES` lists only its own form") leaves out R-1208's text form.
- S5-18 (nit): on an element type with no equality operator, such as `json`, the shape CHECK refuses a `NULL` element with 42883 rather than 23514.
- S5-19 (nit): the new `_shape__` name can collide with a `#[col(check)]` name, as `_range__` already could.

Neither blocking finding makes the library behave wrongly, lose data or mislead a user. S5-16 is the nearest: R-0190, and the README after it, promise a guard that one rarely written spelling doesn't get, and the worst case is a read error, never a wrong value. Under "Review cap" both can go to the backlog. If the owner wants them fixed now instead, each needs only a focused check.

PR #14 doesn't merge cleanly with `origin/main` as it stands. Main moved to `5dc488d` (step 11's fix round 1 records), and the generated `plans/plan-approved/tools/decisions_by_step.md` conflicts again. A trial merge here, with the file regenerated, gives 232 Decisions, 741 bindings and 0 gaps, and every checker still passes. I aborted the merge and didn't push it. CI on `b08d958` is green (36 of 36). With the findings queued, the PR is ready to merge once main is merged in again with that file regenerated, and CI is green on the result.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S5-16 | blocks | R-0190 | `is_array` doesn't read `_text`, `pg_catalog._text` or `"_text"` as an array, so `Vec<String>` there gets no shape CHECK; `{a,NULL}` and `{{a,b},{c,d}}` go in, and morm refuses both on read |
| S5-17 | blocks (wording) | R-0201 | "`Vec<u8>` `bytea` or an integer array": `Vec<u8>` on `_int2` (and any column the integer rules don't read) compiles; "a type's `CARRIES` lists only its own form" leaves out R-1208's text form, which lets `String` sit on `ltree[]` |
| S5-18 | nit | R-0190 (code) | `array_position` needs an equality operator: on `json[]` a `NULL` element is refused with 42883, not 23514 naming the CHECK |
| S5-19 | nit | R-0326, R-0329, R-1297 (step 06) | A list column `v` and a column `v_shape` with a `#[col(check)]` both get `__CHK_t_v_shape__`; Postgres refuses the table (42710) |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 05 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py --code crates tests benches fuzz .github`, and plain | 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap; step 41 still at 98% (176,951), step 14 at 95%. The fix doesn't touch `contracts.md` |
| `decisions_by_step.py` | PR head: 230 Decisions, 737 bindings, 0 gaps, and the committed file matches. On a trial merge with `origin/main` at `5dc488d` (aborted, not pushed): `decisions_by_step.md` conflicts, and regenerated gives 232 Decisions, 741 bindings, 0 gaps |
| CI on `b08d958` | 36/36 green (18 on the push run and 18 on the pull_request run) |
| Merge with `origin/main` | Conflicts in `decisions_by_step.md` only (`git merge-tree`); see the verdict |
| Local, rustc 1.99.1 | `cargo test -p morm -p morm-macros -p morm-core`: 53, 31, 48, 3 passed |
| Local Postgres | `cargo test -p morm-tests --test model_types` on throwaway 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17/bin`), through `MORM_TEST_DSN`: 5 passed on each |
| Probe | A throwaway test file in `tests/tests/`, built with `--cfg morm_mgr`, run on both servers, then deleted (never committed). For 34 one-field list models, it built each table from the model's own metadata (`__MORM_META`'s column types and constraint definitions, not hand-copied texts), plus a copy with no CHECKs. It put 17 to 28 values per model into both and read the copy with `from_row`. Output was identical on 18.6 and 17.11. A separate throwaway file checked what fails to compile. SQL probes went through `psql` |

## Review 2's findings

- **S5-12: fixed in the plan, as recommended.** R-0201 now names the types step 05 checks and leaves the rest to step 13; `manifest.json` follows. The sentence says a little more than that, though (S5-17).
- **S5-13 (a): fixed.** `check` gives `Kind::CharList` the cast-based CHECK on a text or varchar array (`char_list`) and none on a one-character `bpchar` array. `check_text` writes `CHECK ("c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))`, as R-0190 says. The README notice line is gone from the PR body, and choice 17 is corrected in place. Results on both servers, from the probe:
  - Inferred `text[]` (also through `type Letters = Vec<char>`), `varchar(5) ARRAY[2]`, `"varchar"[]`, `character varying[]`, `national character varying(3)[]` and `pg_catalog.text[]`: the CHECK refused `{ab}`, `{""}`, `{"a "}`, `{"a,b"}` and an `e` with a combining accent (two code points). It took `{" "}`, `{é}`, `{😀}`, `{"\t"}`, `{}` and `[0:1]={a,b}`. morm read exactly the values the CHECK took, and returned `OutOfRange` naming the column for each one it refused.
  - `char(1)[]` and `pg_catalog.bpchar(1) array`: no range CHECK. Postgres refuses a longer value itself (22001), and morm reads every value it stores.
  - `Vec<Option<char>>` (also through `type MaybeLetter = Option<char>`) and `Option<Vec<Option<char>>>` take the same text. A `NULL` element passes it, as the PR body says, and is read as `None`.
- **S5-14 (a): fixed.** `shape_check` writes `__CHK_{t}_{c}_shape__` after each column's range CHECK. `shape_text` gives `CHECK (array_ndims("c") = 1 AND array_position("c", NULL) IS NULL)`, or with `Option` elements only `array_ndims`. Which one a field gets comes from `Probe`'s inherent `IS_LIST` and `NULL_ELEMS`, with `ListOf` supplying `false` for everything else. Through `type U16s = Vec<u16>` and `type Tags = Option<Vec<Option<String>>>`, each model got the right one. Results on both servers, for every list model with an array `sql` in a spelling listed in the verdict:
  - Refused with 23514 naming `_shape__`, and refused by morm on read: `{1,NULL}`, `{NULL}`, `{{1,2},{3,4}}`, `{{1,NULL},{3,4}}`, `{{{1}}}` and `[2:2][1:1]={{1}}`. The NULL elements are refused only where the element isn't an `Option`.
  - Taken by both: `{}`, `[0:1]={5,6}`, and a `NULL` column on `Option<Vec<_>>`.
  - `bool[]`, `float8[]` and `jsonb[]` behave the same way.
  - The ranges held with the shape CHECK beside them. Every edge of every integer element type was refused exactly where morm returns `OutOfRange`, and `{1.5}` and `{NaN}` were refused on `numeric[][]`.
  - `Vec<u8>` and `Option<Vec<u8>>` with no `sql`, and `Vec<u8>` on `bytea`, get no shape CHECK. That's right: `bytea` isn't an array.

## The fix's edit to `check_step_refs.py`

Justified. Step 05 now names step 13 twice where the tool counts mentions: in the end-to-end line, as before, and in R-0201's new sentence. Raising `NOT_READ[("05", "13")]` from 1 to 2 records that. With 1, the tool reports the new mention as a gap, and with 2 it reports 0 gaps. `_OWN`'s reason, "says only which step builds, keeps or changes something", fits R-0201's mention, which says which step refuses the other types. One exception: the clause "since a type's `CARRIES` lists only its own form" makes a claim about step 13's text, and that claim is inexact (S5-17). Once S5-17 drops it, the count and the reason both hold, and nothing is hidden. The edit doesn't hide another gap: step 05's builder needs nothing from step 13's text to build what step 05 does.

## The changed IDs

A word diff of `0c099cc` against `e21f7f7` shows the following. `manifest.json`'s `text` and `block` match the step files, and `coverage.md` needs no change (the opening words are the same).

- **R-0190** keeps everything it said, apart from two changes: the `Vec<char>` clause (S5-13) and the new shape CHECK sentence (S5-14).
- **R-0201** keeps everything it said, apart from the S5-12 sentence.
- **R-0328** (step 06) keeps everything it said, apart from two additions: `char` columns now join the range CHECKs it shortens (they had one since fix round 1 but weren't named), and the new shape CHECK names join them.

## The fix's own choices

- **20** (`IS_LIST` and `NULL_ELEMS` from `Probe`'s inherent consts): sound. The inherent consts on `Probe<Vec<E>>` and `Probe<Vec<Option<E>>>` have distinct names, so the two impls don't overlap. The probe confirmed they see through aliases.
- **21** (with an `sql`, a list column is an array when the `sql` ends in an array suffix): sound for every suffix spelling, but it misses the `_` names (S5-16). The choice's reason is also inexact: "R-0201 refuses it for integers and `char`, and step 13 for every other type" leans on S5-17's sentence.
- **22** (each shape CHECK after its range CHECK): sound, and pinned.
- **23** (one text for `text[]` and `varchar(n)[]`): sound. It was tested on six spellings.
- **24** (the shape CHECK relies on `AND` stopping): sound as stated. Postgres doesn't promise the order, but `array_position` errors on more than one dimension, so the row is refused in either order. On both servers it was refused with 23514.

## Findings

### S5-16 (blocks): a list field on an `_`-named array type gets no shape CHECK

- **IDs:** R-0190 ("Every list field's array column also gets a shape CHECK"); choice 21.
- **File:** `crates/morm-macros/src/sql_type.rs`, `is_array`; `crates/morm-macros/src/model_types.rs`, `shape_check`.
- **What's wrong:** Postgres takes every array type by its catalog name too, `_` followed by the element's name: `_text` is `text[]` (on both servers, `pg_typeof('{a}'::pg_catalog._text)` is `text[]`, and `\d` shows a `_text` column as `text[]`). `is_array` reads only the suffix forms, so with `#[col(sql = "_text")]`, `"_text"` or `pg_catalog._text`, a `Vec<String>`, or any list whose element the integer and `char` rules don't read, gets no shape CHECK. Integer and `char` lists aren't affected: on `_int4` and `_text` they are compile errors today (`NotInt`, `NotText`). That refuses a valid spelling, but it isn't a hole.
- **Evidence:** the probe's `Vec<String>` on `_text`, on both servers: the table got no CHECK, `{a,NULL}`, `{NULL}` and `{{a,b},{c,d}}` went in, and `from_row` returned `error deserializing column 1` for each. The same model on `text[]` and `varchar(3)[]` refused all three with 23514 naming `_shape__`.
- **Effect:** no wrong read and no lost data: morm refuses the row with an error. R-0190's promise, and the README line that will repeat it, don't hold for this spelling, which few people write. Step 13 may refuse `Vec<String>` on `_text` anyway: R-1212 keeps a name it doesn't know as written, and R-1213 gives a list a text form only on an array. That depends on how step 13 reads `_text`, so it isn't a closing guarantee.
- **Fix:** (a) Give every list field the shape CHECK whatever its `sql`, except `Vec<u8>` (and `Option<Vec<u8>>`) on a column that isn't an integer array. A list on an `sql` that isn't an array is already refused, by R-0201 for integers and `char` and by step 13 for the rest. Until step 13, such a field's table would fail to create, with `array_ndims` not taking the type, which is louder than today's failed reads. (b) Have `is_array` also read a `_` name in `pg_catalog`, or one whose rest is a built-in type's name. A bare `_name` alone isn't enough: Postgres lets a user type start with `_` without being an array (a domain `_mydom` is a scalar there, and its array is `__mydom`). **Recommend (a)**: it covers every spelling, domains over arrays included, without a list of names. `an_array_is_read_after_any_type` and a `Shapes` field on `_text` pin it.

### S5-17 (blocks, wording): R-0201's new sentence over-states step 05's `Vec<u8>` rule and step 13's

- **IDs:** R-0201 (step 05).
- **File:** `plans/plan-approved/steps/05-model-types.md`, R-0201; `crates/morm/src/infer.rs`, `fit` (`Kind::Bytes`, `IntColumn::Other => return Fit::Ok`).
- **What's wrong:** the problem is in two places.
  1. "A list of an integer type or of `char` needs an array `sql`, a single one an `sql` that isn't, and `Vec<u8>` `bytea` or an integer array" reads as a step 05 rule that `Vec<u8>` sits only on those. Step 05 refuses only a `Vec<u8>` on a single integer column, `numeric` or `uuid` (`BytesOnScalar`). On any column the integer rules don't read, `fit` returns `Ok`. In a throwaway test file, `Vec<u8>` with `sql = "_int2"` compiled, beside `Vec<i32>` on `_int4` and `Vec<char>` on `_text`, which didn't. `text` and `jsonb` take the same branch.
  2. "for every other type step 13's `CARRIES` check refuses the wrong shape, since a type's `CARRIES` lists only its own form": R-1208 also accepts a type with a text form (`String`, `&str`, `Box<str>`, `Cow<str>`) on any `sql` naming a type morm doesn't know. R-1213 calls `ltree[]` such a type. So `String` on `ltree[]`, a single value on an array, passes step 13 through the text form, not `CARRIES`. Review 2's recommended wording had the same gap. The owner's choice was to word R-0201 to match what the steps build, and this keeps to it.
- **Effect:** plan text only. Step 13 refuses `Vec<u8>` on `text` (it carries only `bytea`, with no text form), and `String` on `ltree[]` holds the array's text. Nothing reads wrong and nothing is lost.
- **Fix:** reword R-0201's sentence, for example: "A list of an integer type or of `char` needs an array `sql`, and a single one an `sql` that isn't, and a `Vec<u8>` on a single integer column, `numeric` or `uuid` is a compile error; step 13's `SqlType` check decides every other type's column." `manifest.json` follows, and choice 21's reason follows in the PR body. The `check_step_refs.py` count stays 2.

### S5-18 (nit): the shape CHECK's `NULL` test errors on an element type with no equality operator

- **What's wrong:** `array_position` looks up the element type's equality operator once it meets a `NULL` element. On `json[]`, `point[]` and `xml[]`, on both servers, `array_position(array['1'::json, NULL], NULL)` fails with 42883 "could not identify an equality operator for type json". So a `Vec<serde_json::Value>` on `json[]` (R-1213 lets `Value` carry `json`) refuses a `NULL` element with 42883, not with 23514 naming `__CHK_{t}_{c}_shape__`. A `Vec<String>` on an array of an unknown type without equality is refused the same way.
- **Effect:** the row is still refused. A valid row is never refused: `{"{}",1}` and `{}` were taken on `json[]`. Only another client writing a `NULL` element sees the different error, since morm never writes one into a list whose element isn't an `Option`. Nothing the plan says is broken, so this is a nit.
- **Fix (backlog):** `array_position("c"::text[], NULL) IS NULL` works for every element type, tested on both servers on `json[]` and `point[]`. It changes every pinned shape text, though. Alternatively, record the 42883 case in `proofs.md`.

### S5-19 (nit): the shape CHECK's name can collide with a column `check`'s

- **What's wrong:** step 06's R-1297 names a `#[col(check = "..")]` constraint `__CHK_{table}_{column}__` (R-0326). So a list column `v` and a column `v_shape` with a `check` both give `__CHK_t_v_shape__`. A column `v_range` with a `check` already collided with `v`'s range CHECK in the same way, and the fix adds the `_shape__` case. Postgres refuses such a table ("check constraint ... already exists", tested on both servers), so this fails loudly, never silently. R-0329 makes a generated name used twice a compile error "asking for an explicit `name`". But the range and shape CHECKs have no name to give, and R-1297 doesn't say that `check` takes one.
- **Fix (backlog):** step 06's R-0329 should name the feature constraints among the names it compares, and say what to rename in that case (the column, or the `check`'s name if it gets one).

## Cleanup

The throwaway Postgres 18.6 and 17.11 servers under `~/.claude/scratch/s5r3` were stopped and removed. The two probe test files were deleted, never committed, and the trial merge was aborted. The probe output and the build directory in the worktree's `.claude/scratch/` were deleted after this commit.
