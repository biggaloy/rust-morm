# Step 05, review 2 (a check)

PR #14, branch `step-05-model-types`, head `1bb0201`; review 1's head `598753a`; `origin/main` at `3f165d0` when this was written. This is review 2 under "Review cap" in `coordinator-briefs.md`: a check that review 1's blocking findings are fixed, and a look for anything blocking that remains in what changed. Scope: `git diff 598753a origin/step-05-model-types` without what the two merges of main brought in, which comes down to the four fix commits `b35a2e9`, `46e3d7c`, `26f40c9` and `c5542da`, plus the merges' resolution of `Cargo.toml`, `Cargo.lock` and `tests/tests/workspace.rs`. I read `rules.md`, `contracts.md`, step 05's file and its Reads (`proofs.md` › 6) on the PR branch, and the changed parts of steps 06 (R-0328), 13 (R-1103, R-1213, R-1302, T-0338, and R-1208 for S5-12) and 48 (R-1105). On main I read `reviews/step-05-review-1.md`, INDEX's "Step 05's questions", "Step 05's review 1" and "Step 05's review 1 choices", and the PR body. Grades follow "Review process". I didn't read or run `plans/models/`.

## Verdict

Every finding of review 1 is fixed as decided or recommended (S5-1 to S5-9), the four answers are written in, and on Postgres 18.6 and 17.11 no value a column holds ever decodes silently wrong: whatever the CHECKs let in is either read exactly or refused with an error. Each new CHECK refuses exactly the values out of the field's range, as the owner's answers ask. Three findings block and one is a nit:

- S5-12 is a wording fix: R-0201's new list sentence is general, but step 05 builds it only for integers, `char` and `Vec<u8>`.
- S5-13 needs the owner, because the reason recorded for giving `Vec<char>` no element CHECK is false: a CHECK with no function does check each element's length, tested on both servers. The owner's answer to question 2 and the README notice both rest on that reason.
- S5-14 needs the owner: a list's element CHECK lets in a `NULL` element or a second dimension, which morm then refuses to read. It predates the fix and holds for every list column.

None of the three makes the library read a wrong value or lose data. S5-13 and S5-14 leave records that mislead: R-0190's "nothing outside the Rust type can be stored", and the notice's stated reason.

PR #14 isn't ready to merge. Apart from the findings, it now conflicts with main in the generated `plans/plan-approved/tools/decisions_by_step.md` (GitHub: `CONFLICTING`, after main's `3f165d0`). A trial merge here regenerates it with 0 gaps (227 Decisions, 733 bindings), but the branch needs that merge, and CI on it, before it can land.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S5-12 | blocks | R-0201, R-1208 | "A list field needs an array `sql`, and a single value one that isn't" is general, but only integer, `char` and `Vec<u8>` fields are checked: `Vec<String>` on `text` and `String` on `text[]` compile |
| S5-13 | blocks (owner) | R-0190, question 2, choice 17, README notice | A CHECK with no function does check each element of a `Vec<char>`: `"c" = "c"::varchar(1)[]::text[] AND '' <> ALL ("c")` |
| S5-14 | blocks (owner) | R-0190, R-0186 | Element CHECKs pass `'{1,NULL}'` and `'{{1,2},{3,4}}'` in a `Vec<u16>` column; morm refuses both on read |
| S5-15 | nit | PR body | The S5-4 line says `String` on `citext`/`bpchar` and `char` on `varchar`/`char(1)` fail every read until step 13, but they read today; the top section still says "No IDs added or changed" |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 05 --code crates tests benches fuzz .github` (PR head, from the repo root) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py --code crates tests benches fuzz .github`, and plain | 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap. Step 41 is at 98% (176,951 of 180,000), as the PR says; this PR's `contracts.md` lines add about 178 tokens to it, so the PR doesn't push it over. Step 14 is at 95% |
| `decisions_by_step.py` | PR head: 225 Decisions, 726 bindings, 0 gaps. On a trial merge with `origin/main` at `3f165d0` (aborted, not pushed): 227 Decisions, 733 bindings, 0 gaps, but `decisions_by_step.md` conflicts (see the verdict) |
| CI on `1bb0201` | 18/18 green on both the push and the pull_request runs (36 checks): coverage, fmt, clippy, unit, trybuild, doc, integration on 15 to 18 over TCP and Unix, pooler, msrv, features, ci |
| Local, rustc 1.99.1 | `cargo test --workspace --all-features --no-run` builds; `cargo test -p morm -p morm-macros -p morm-core`: 51, 31, 47, 3 passed |
| Local Postgres | `cargo test -p morm-tests --no-fail-fast` on throwaway 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17/bin`) through `MORM_TEST_PG_BIN`: every suite passes on both, `model_types` 4 passed. The sockets need a short path: with `TMPDIR` inside the worktree, `config.rs`'s servers can't start (a path-length limit, not a fault in the PR), so they ran under `~/.claude/scratch/` |
| Probes | SQL through `psql` on both servers, and a throwaway test file in `tests/tests/` run on both, then deleted (not committed). Cited below |
| Benchmark | Not rerun: `decode.rs` and the bench are unchanged since review 1, which reproduced 0.958, and the reader emits the same call through the new hook |

## Review 1's findings

- **S5-1 (a): fixed.** `whole` in `sql_type.rs` gives `NumericScaled` for `s > 0`, and `fit` refuses it (`Fit::Fraction`, with its own message). The ui case has `numeric(39, 2)` and `decimal(5, 1)[]`. On unbounded `numeric` the CHECK adds `"c" = trunc("c")` before `<> 0`, and on `numeric[]` it adds `"c" = "c"::numeric(1000,0)[]` (choice 15). On both servers the scalar CHECK refused `1.5`, `NaN`, `Infinity`, `-Infinity`, `4294967296` and, for `NonZeroU32`, `0.0` and `0.5`; it took `3.000`, `4294967295.0` and `-0.0`. morm's `numeric` decoder ignores the display scale and reads all three exactly (`decode.rs`, `numeric`). The list CHECK refused `{1,2.5}`, `{NaN}`, `{Infinity}`, `{1e50}`, `{1e1001}` (with 23514, not a cast error) and `{{1,2.5},{3,4}}`. It took `{1,2.0}`, `{}` and `[0:1]={5,6}`, each of which morm reads. The CHECK refuses exactly what is out of range or not whole. S5-14 covers what it lets in besides.
- **S5-2: fixed** for integer, `char` and `Vec<u8>` fields. The list flag reaches `fit` through `SqlColumn.list`, which refuses each shape with its own message; the ui case has `scalar_on_list`, `list_on_scalar`, `bytes_on_a_number`, `letter_on_list` and `letters_on_text`. The step text says more than this (S5-12).
- **S5-3 (a): fixed.** `text_column` reads `char`, `character`, `nchar` and `national character`, bare or `(1)`, and `bpchar(1)` as a one-character `bpchar`; `text` and `varchar(n)` as text; and everything else as another type (`pg_catalog.char` and `"char"`, the one-byte type, among them). On both servers, `char`, `nchar`, `national character`, `bpchar(1)` and `character` each became `character(1)`. `''` went in as `' '`, `'ab'` was refused (22001), and `'a  '` was stored as `'a'`. So with no CHECK, `char(1)` holds only values morm reads, and `char`'s decoder takes `bpchar`. On `varchar(5)` and `text`, `char_length = 1` took `' '` and `'é'` and refused `''` and `'ab'`, exactly what `char`'s decoder refuses. The ui case refuses `int4`, `char(2)`, `bpchar` and `citext`. R-1213 says `char` carries `varchar` and a one-character `bpchar` and no others.
- **S5-4 (a): fixed in the plan.** Step 05's out of scope names step 13's decoders; R-1302 and T-0338 build them in step 13 and name each pair; R-1103 points to R-1302. R-1302's reverse encodings follow R-1207's, and `f32` on `double precision` returns `OutOfRange` for a value it can't hold exactly (choice 18), which matches R-1103's "Nothing read is rounded". S5-15 covers the PR body's line.
- **S5-5: fixed.** `identity_column` takes `smallint`, `integer`, `int`, `bigint` (keywords, any case), and `int2`, `int4`, `int8` (any case, or quoted, with or without `pg_catalog.`), with spacing around each part. `tests/ui/pass/model_types.rs` has a user type whose `CAST` is `bigint` with `identity` and no `sql`.
- **S5-6: fixed.** `Fit::NotOnUuid` has its own message ("only `u128` and `NonZeroU128` may").
- **S5-7: fixed as the owner chose.** `expand::Feature` has `constraints` (collected from every model feature by `expand::constraints`, which `model_core::metadata` calls) and `reader: Option<Reader>` (`read` and `scope`, found once). `model_core` no longer names `model_types`. `contracts.md`'s expansion layout row names both hooks and the `Probe` path, as choice 14 records. The unit test pins `["model types"]` as the one reader, so a second reader would fail it rather than be ignored silently.
- **S5-8: fixed.** `contracts.md`'s `Column` comment records `cast_list` `""` and `list_carrier` `unknown` for a list field's column, and says that `sql!`'s `[]` and `.any` refuse such a column. `model_types_tests.rs` pins it (`f.shorts.cast_list() == ""`, `UNKNOWN`).
- **S5-9: fixed.** Against `origin/main`, `Cargo.lock` only gains lines (chrono and its platform crates) and keeps every Dependabot version (`bytes` 1.12.2, `tokio-postgres` 0.7.19, `syn` 3.0.10, `uuid` 1.29.3, `trybuild` 1.0.127). `crates/morm/Cargo.toml` keeps step 10's `runtime`, `tokio`, `rustls` and `tokio-rustls`, and drops the duplicate `serde_json` dev-dependency. The `workspace.rs` allowlist keeps step 10's entries and adds `chrono` and `serde_json`.

## The four answers, the new IDs and the changed IDs

- **(1)** R-0328 (step 06) shortens `__CHK_{table}_{column}_range__` through `fit_name`. Sound.
- **(2)** R-0190 adds element CHECKs with `ALL`, `Vec<u8>` on an integer array included (`check` takes `Kind::Bytes` on a list `sql` as `u8`'s range); `__CHK_lists_small_range__` refused `{256}` and `{-1,1}` on Postgres in the PR's test. See S5-13 and S5-14.
- **(3)** R-1105 (step 48) adds a Postgres service to `bench.yml` and runs `tests/benches/decode.rs`. Sound.
- **(4)** R-1213 binds a `u8` list as `int2[]`. `F`'s column for a `u8` field gives `int2[]` while `Vec<u8>` stays `bytea`, which `Probe`'s inherent consts can do without overlapping the `Vec<T>` impl. `{Model}Ref` keeps `Vec<u8>` owned unless its `sql` is `bytea` (`borrowed(.., is_bytea)`), and the PR's test reads `small` borrowed. Sound.
- R-0201, R-0202, R-1103, R-1213 and R-1105 keep what they said, apart from the additions above (word diff of `c5542da`). `manifest.json` and `coverage.md` match the text (1302 and 338, R-1302 and T-0338 under `types`).

## The fix's own choices

- **14** (an optional reader, falling back to `try_get`; the inferred column through `Probe`): matches the contract row as amended. Sound.
- **15** (`numeric(1000,0)[]`): sound, tested above. 1000 is Postgres's largest precision, and `{1e1001}` is refused by the CHECK, not by an overflow error.
- **16** (`varchar(n)` for any `n >= 1`; `nchar` and `national character` as `bpchar(1)`; `"char"` refused): sound, tested above.
- **17** (no element CHECK on `Vec<char>`): rests on a false claim. See S5-13.
- **18**: sound (see S5-4).
- **19** (one const `match` on `fit` per field with an `sql`): sound. Each message names the field and its `sql`.
- **The README notice for `Vec<char>`:** it is loud and has the four parts the common rules ask for, but its reason is false (S5-13). If the owner keeps (b) there, the reason needs rewording.

## Findings

### S5-12 (blocks): R-0201's list rule is general, but step 05 checks it only for integers, `char` and `Vec<u8>`

- **IDs:** R-0201 (step 05); R-1208 (step 13).
- **File:** `plans/plan-approved/steps/05-model-types.md`, R-0201; `crates/morm/src/infer.rs`, `fit` (`Kind::Other => return Fit::Ok`); `crates/morm-macros/src/sql_type.rs`, `int_column` and `text_column`, which only detect `[]` on the names they know.
- **What's wrong:** the fix added "A list field needs an array `sql`, and a single value one that isn't" to R-0201, with no limit to a type. Step 05 checks it only when the field is an integer type, `char` or `Vec<u8>`, as review 1's S5-2 recommended. With any other type, the wrong shape compiles and every read fails. R-1208 (step 13) refuses these later, since `Vec<String>` doesn't carry `text` and `String` doesn't carry `text[]`. But step 05's text claims the rule now, and no test tagged R-0201 covers another type.
- **Evidence:** a throwaway model on 18.6 and 17.11 with `#[col(sql = "text")] tags: Vec<String>`, `#[col(sql = "text[]")] name: String` and `#[col(sql = "jsonb[]")] doc: serde_json::Value` compiles, and `from_row` on a matching hand-made table returns `error deserializing column 1`.
- **Effect:** step text that doesn't match what the step builds. Users aren't misled at release, since R-1208 closes it in step 13. Until then such a field compiles and every read is the driver's error; no read is wrong and no data is lost.
- **Fix:** the plan already gives the general case to step 13, so a wording fix is enough: in R-0201, "An integer, `char` or `Vec<u8>` field that is a list needs an array `sql`, and a single one an `sql` that isn't; for every other type R-1208's `CARRIES` check refuses the wrong shape". `manifest.json` follows. Alternatively, build it for every type now. `Probe<Vec<E>>` already has inherent consts, so a `LIST` const is easy, but `sql_type.rs` would need to read `[]` and `array` after any type name. That is more than the fix needs.

### S5-13 (blocks, owner): a CHECK with no function does check each `char` in a list

- **IDs:** R-0190 ("a list of `char` gets none, since no CHECK expression checks each element's length without a function"); the owner's answer to question 2, which took that option on the same reason; choice 17; the README notice line for `Vec<char>` in the PR body, for step 50.
- **File:** `crates/morm/src/infer.rs`, `check` (`Kind::CharList => return NO_CHECK`); step 05's R-0190.
- **What's wrong:** the reason is false. An explicit cast to `varchar(1)` cuts each element to its first character, so comparing a list with itself cast that way finds any element longer than one character, and `'' <> ALL` finds an empty one. This is the same device choice 15 uses for whole numbers. On a one-character `bpchar` array, Postgres already holds one character per element, as for the scalar.
- **Evidence:** on 18.6 and 17.11, `create table vc (a text[] CHECK ("a" = "a"::varchar(1)[]::text[] AND '' <> ALL ("a")), b varchar(5)[] CHECK ("b" = "b"::varchar(1)[]::varchar[] AND '' <> ALL ("b")))` refused `{ab}`, `{x,""}`, `{"x "}` and, in `b`, `{xy}`, each with 23514. It took `{x,é," ",NULL}`, `{😀}` and `{}`, counting characters, not bytes, as `char_length` does for the scalar.
- **Effect:** no wrong read (morm reads a longer element as `OutOfRange`). But the README notice would tell users that a guard is impossible when it isn't, and it steers them to `Vec<String>`. R-0190 records the same false fact. That counts as misleading a user, so it goes to the owner.
- **Fix:** an owner choice. (a) A `Vec<char>` on `text[]` or `varchar[]`, inferred or explicit, gets `__CHK_{table}_{column}_range__` = `CHECK ("c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))`, and none on a one-character `bpchar` array. R-0190's clause is rewritten to match, the README notice line is dropped, the text is pinned in `model_types_tests.rs` and run on Postgres in `tests/tests/model_types.rs`. (b) Keep no CHECK, and reword R-0190 and the notice to say it's a choice, not an impossibility. **Recommend (a):** it's what question 2's answer was for ("so the database refuses what morm would refuse to read"), and it costs one CHECK.

### S5-14 (blocks, owner): a list's element CHECK lets in a `NULL` element and a second dimension

- **IDs:** R-0190 ("so nothing outside the Rust type can be stored by any client"; its new list sentence); R-0186 (`Vec<T>` → `T[]`), which holds for every list.
- **File:** `crates/morm/src/infer.rs`, `check_text` (the `ALL` terms); `crates/morm/src/decode.rs`, `array` (refuses more than one dimension, and a `NULL` for a non-`Option` element through `decode_null`).
- **What's wrong:** `x <= ALL (c)` is `NULL`, not false, when an element is `NULL`, and `ALL` looks at every element of an array of any number of dimensions. So the element CHECK of a `Vec<u16>`, `Vec<u32>` on `numeric[]` or `Vec<u8>` on `int2[]` passes a `NULL` element and a two-dimensional array. The owner's answer asked for a CHECK "so the database refuses what morm would refuse to read", and the brief for this review asks the same. morm refuses both shapes on read. The same holds for every list column, CHECK or not (`Vec<i64>` on `int8[]`, `Vec<String>`), so this predates the fix. The fix's test notes that "no element CHECK refuses" a `NULL`, but only for a `Vec<Option<_>>` field, where a `NULL` element is right.
- **Evidence:** on 18.6 and 17.11, `int4[] CHECK (0 <= ALL ("a") AND 65535 >= ALL ("a"))` (a `Vec<u16>`'s) took `'{1,NULL}'` and `'{{1,2},{3,4}}'`, and the `numeric[]` CHECK took the same. A throwaway model on both servers, with a `Vec<u16>` field over those rows: `from_row` returned `error deserializing column 1` for each row, an error, never a wrong value. A `Vec<i64>` reads through postgres-types' `Vec<T>`, which refuses a `NULL` for a non-`Option` element and more than one dimension in the same way. Adding `CHECK (array_ndims("a") = 1 AND array_position("a", NULL) IS NULL)`, both built-in, refused both (23514) and still took `'{}'`, `'{1,2}'` and `'[0:1]={5,6}'`.
- **Effect:** no wrong read and no lost data. R-0190's promise that no client can store what the field can't hold is untrue for lists, and the README will repeat it.
- **Fix:** an owner choice. (a) Every list field gets a shape term, written by step 05 next to the range CHECK: `array_ndims("c") = 1` always, and `array_position("c", NULL) IS NULL` when the element isn't an `Option`. It goes either into the same `__CHK_{table}_{column}_range__` or into its own `__CHK_{table}_{column}_shape__` (step 06's `fit_name` would then shorten that name too). R-0190 says so, and the CHECK texts are pinned and run on Postgres as now. (b) No shape CHECK: decoding is the guard. R-0190 says the element CHECK covers the range only, and the README notes that another client can store a `NULL` element or a second dimension, which morm reads as an error. **Recommend (a)**, in its own `_shape__` CHECK so the range CHECK keeps its meaning and every list type gets it alike.

### S5-15 (nit): two lines of the PR body

- **What's wrong:** (1) The fix round's S5-4 line says that until step 13, a field on another carried type "compiles and every read is the driver's wrong-type error", and lists `String` on `citext`/`bpchar` and `char` on `varchar`/`bpchar(1)`. But those read today: tokio-postgres's `String` takes `varchar`, `bpchar` and `citext`, `char`'s decoder takes `text`, `varchar`, `bpchar` and `name` (`decode.rs`, `is_text`), and the PR's own test reads `char` from `char(1)`. Only the others (the time pairs, `json`/`jsonb` text, `Value` on `json`, `f32` on `float8`) fail today. (2) "Requirements covered" still says "No IDs added or changed (`manifest.json` and `coverage.md` untouched)", which fix round 1 made untrue. It is corrected only further down.
- **Fix:** correct both in place.

## Cleanup

The throwaway Postgres 18.6 and 17.11 servers under `~/.claude/scratch/s5r2` were stopped and removed. The probe test file was deleted, never committed, and the trial merge was aborted. The scratch files in the worktree's `.claude/scratch/` are deleted after this commit.
