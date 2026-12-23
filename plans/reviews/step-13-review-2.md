# Step 13, review 2 (check): PR #24 at `168e64a`

Review 2 of step 13 (numbers and special types), PR #24, branch `step-13-types`, head `168e64a`. Under "Review cap" this is a check, not a second deep review. Scope: `git diff 47677bb origin/step-13-types`, 13 commits, none of them merges of main.

What I read:
- On the PR branch: `rules.md`, `contracts.md` (the `SqlType`, `Param` and `Fits` parts), `steps/13-types.md` and `05-model-types.md` (R-0186).
- On `origin/main` (`9ee7afc`): `plans/reviews/step-13-review-1.md`, INDEX's six step 13 entries, from "Step 13 built" to "Step 13's fix 1 choice", and the PR body.

`plans/models/` wasn't read or run.

## Summary

- **Blocks:** 1, S13-15. It loses data. An array type spelled the way Postgres names it, such as `_tstzrange`, `_cid` or `_tsvector`, and a system catalog's row type, such as `pg_class`, still count as "a type morm doesn't know". So a string field compiles on them, and the value is stored changed with no error: a `tstzrange[]` bound rounded past the microsecond, a `cid[]` `-1` wrapped to `4294967295`, a `tsvector[]` rewritten, a catalog row's `name` cut to 63 bytes. 190 such `_` names are in `pg_catalog` on 18.6. S13-4 (a) holds for every other spelling I tried.
- **Nits:** 2 (S13-16, S13-17), for `plans/backlog.md`.
- **Review 1's findings:**
  - S13-1 to S13-3 and S13-5 to S13-11 are fixed as decided, and the owner's `Param` answer (b) is built.
  - S13-4 (a) is fixed apart from S13-15.
  - The owner's collation choice (a) is in: a trailing `collate` is refused.
- **Ready to merge?** No. S13-15 needs a fix round and a check. Nothing else blocks. PR #24 merges cleanly with `origin/main`.

## Checks run

- **Checkers on `168e64a`** gave the same results on the PR branch and on its merge with `origin/main` (`git merge-tree`, tree `eee01f4`):
  - `check_coverage.py --step 13 --code crates tests benches fuzz .github` and the plain form: 1304 requirements, 338 test obligations, 0 problems.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 0 over the cap. Step 13 is at 39%. Step 41 is at 99% (179,048 tokens, up from 178,616 through `contracts.md`).
  - `decisions_by_step.py`: 0 gaps (306 Decisions on the branch, 315 merged), and `decisions_by_step.md` is unchanged.
- **CI on `168e64a`:** green on push (run 51328891777) and on pull request (run 51328902455), 52 check runs.
  - All 8 integration jobs (15 to 18, tcp and unix) ran `built_ins_a_string_may_sit_on_refuse_what_they_cant_hold` and the new step "The time feature's types on Postgres" (`time_types`, passed).
  - The `unit` job runs the feature step with none, each feature alone, `time` alone and all. The `features` job checks every combination.
- **Merging:**
  - With `origin/main`: clean.
  - With step 06's PR #17 (still open, head `3a2cb9a`): it conflicts in 8 files, the 5 that review 1 named plus `tests/Cargo.toml` and step 09's `model_rule_len_default_and_column.rs` and `.stderr`. As planned, whichever merges second takes main in.
- **Local, offline, on throwaway Postgres 18.6 and 17.11.** The servers were in this worktree's `.claude/scratch/`, with sockets under `~/.claude/scratch/s13r2` and `timezone = Asia/Dhaka`. On each server:
  - `--test types --test no_alloc --test models --test model_types --test rules`: all passed (13, 6, 5, 4 and 3 tests).
  - `--features time --test time_types`: passed.
  - `cargo test -p morm --lib`: 92 passed; with `time`, 93. `-p morm-core --lib`: 36 passed. `-p morm-macros --lib`: 62 passed. `--test repo_policy`: 33 passed.
- **The built-in list against each server:**
  - `pg_catalog`'s base, range, multirange and pseudo-types, leaving out `_` array names, match `BUILT_IN` exactly on 18.6 and 17.11. The one extra is `_record`, a pseudo-type's array.
  - CI's test checks the same on 15 and 16.
- **My own compile and Postgres probes.** These were a test file in this worktree that was never committed, and has been deleted.
  - **The "one column type" parser compiles every valid single type I tried.** These cover arrays, quoted, schema-qualified and three-part names, and Postgres's multi-word spellings:
    - `timestamp(3) with time zone`, `TIMESTAMP (3) WITH TIME ZONE []`, `time(3) without time zone`
    - `double precision`, `character varying(5)` (also with `[]`), `national character varying(3)`
    - `"public"."my type"`, `public.ltree`, `ltree[]`, `my_schema.my_type(3)[]`
    - `integer ARRAY`, `int4[3]`
    - `decimal(10,2)`, `numeric(23, -5)` for `Decimal`
    - `pg_catalog.timestamptz`, `float(24)`, `bit varying(4)`
    - `xml[]`, `_xml`, `_text`, `"Name"`
  - **It refuses each malformed `sql` I tried, naming the field, its type and the `sql`:** `name collate "C"`, `text array not null`, `text -- x`.
  - **These built-ins are refused, as they should be:**
    - `"name"`, `NAME`, `PG_CATALOG.MONEY`, `"pg_catalog"."name"`
    - `pg_catalog._char`, `"_char"`, `_char`, `_name`, `_money`, `_interval`
    - `timetz(3)[]`, `interval day to second(3)`, `tsvector`
  - **The `Decimal` check refuses `numeric(28, -5)` (with a space) and `numeric(25,-4)`.**
  - **These compile when they shouldn't (S13-15):** `_tstzrange`, `_cid`, `_tsvector`, `_point`, `_xid8` and `pg_class`.
- **Read-back of the five exceptions.** A `String` on `xml`, `bit(8)`, `macaddr` or `pg_lsn`, read by `from_row` from a plain `SELECT *`, is `WrongType`. That is expected: R-1241 (step 56) has morm read a text field on such a column as `"col"::text` in every column list it writes. It is not a finding for this step.

## Review 1's findings

| Finding | Fixed? | Evidence |
|---|---|---|
| S13-1 | Yes | morm's own `NaiveTime` decoder (`time_of`) refuses `24:00:00` and anything outside a day with `OutOfRange` naming the field. A unit test covers it, and so does the matrix on Postgres. |
| S13-2 | Yes | morm's own decoders for `NaiveDate` (through `date_of`) and `Range<T>` (through `Range::take`). A `Timestamp` range bound now gives `out_of_range`. Tests on Postgres pass. Choice 5 is corrected in place in the PR body. |
| S13-3 | Yes | The check is `precision - min(scale, 0) > 28 \|\| scale > 28`, so `numeric(28,-5)` is refused, with a space too. `numeric(23,-5)` compiles. R-0425 says so. |
| S13-4 (a) | Partly, see S13-15 | Named built-ins are refused, apart from the five exceptions. `is_one_type` is sound on everything I tried. The README notice is loud and has the four parts. |
| S13-5 (a) | Yes | R-0186 lists `Box<str>`, `Cow<str>` and the four `time` types. A `Cow<'static, str>` field reads as `Owned` (`ui/pass/a_cow_field_reads_owned.rs`). |
| S13-6 | Yes | `Range` impls for the three `time` types. `tests/time_types.rs` runs in CI on 15 to 18. The matrix has cells for `24:00:00`, the upper `date` limit, `infinity` and `NULL`. Each feature is tested alone. |
| S13-7 | Yes | `no_alloc.rs` decodes 999 rows through `from_row`, encodes them, and refuses a 31-digit value, with 0 allocations. |
| S13-8 | Yes | `Fits::bytes` gives one `put_slice` for a list of `u8` on `bytea`, and the bytes are identical to the driver's. The per-element path stays for `int2[]`. |
| S13-9 | Yes | `FromStr` takes 131,072 whole digits and 16,383 after the point, matching `DefaultLiteral`'s `Digits`. A unit test covers the limits and the default. |
| S13-10 (a) | Yes | R-1214 lists the extra conversions. A unit test covers each, and `conversions_r1214_doesnt_list.rs` covers the directions that don't fit. |
| S13-11 | Yes | The section is in the README once, and the test checks that. |

**`Param` through `Fits<Self>`, answer (b):**
- `Param` is `Sync` with an `encode` method. Its blanket impl is `SqlType + Fits<T>`, and `str` and `[T]` have impls by hand.
- `convert::Own` folded into `Free`, and `Free`'s `ToSql` calls `encode`.
- `every_type_morm_maps_is_a_free_param_encoded_as_its_own_type` binds 38 values through `&dyn Param` with `query_typed` and prepared statements, plus bare `str` and `[u8]`. `u32` is `int8`, `i8` is `int2`, and every `NonZero*` is its base type, so none goes as `oid` or `"char"`.
- `&T` works through `field_value!`'s `Fits<&T>` and the forwarding `&V` impl.
- `contracts.md`'s `Param` and `SqlType` comments are accurate and short. Step 41 stays under the cap.
- User types are told they need `Fits<Self>` in `contracts.md` and in `Param`'s rustdoc. `SqlType`'s rustdoc doesn't say so (S13-16).

**The fix's own choices:**
- **Choice 14** (`Fits<&T>` from `field_value!`, with a `for<'_>` bound) is sound. The trybuild "other types implement" lists that changed with it still show the same errors.
- **Choice 15** fits. `Cow<str>` takes `text` with no `sql` exactly as `Box<str>` does, and R-1208 and R-1213 already list it beside `Box<str>`. Listing it in R-0186 keeps the three requirements in step with each other, and doesn't widen the owner's answer.
- **Choice 16** is sound for what it lists. Leaving out the catalogs' row types contradicts R-1208's definition, though (S13-15).
- **Choice 17** is the owner's answer (a).

**Changed requirement text:**
- R-0186, R-0425, R-1213 and R-1214 say what the code does and nothing more.
- R-1208 does too, apart from S13-15: a built-in spelled by its `_` array name, or a catalog row type, isn't refused.

**CI and the repo policy:**
- CI's feature step and the new `time_types` step test what their comments say.
- `repo_policy.rs` pins both new command sets and still guards every command it guarded.

**Step 09's two trybuild cases on `"char"` and `name`:**
- `model_rule_len_default_and_column.rs` still shows the `len` refusals on `one_byte` and `label` (and on `short_collated`) beside the new type refusals.
- `model_rule_default_breaks_a_bound_or_choices.rs` still shows its `choices` refusals unchanged.

**Nothing earlier regressed:**
- Earlier tests pass locally and in CI.
- The changed `.stderr` files differ only in rustc's lists of "other types implement" and the new messages.

## Findings

### S13-15 · blocks · R-1208, R-1212, S13-4 (a), choice 16 · `crates/morm-macros/src/sql_type.rs` (`canonical`, its `BUILT_IN`), `crates/morm-core/src/cast.rs` (`BUILT_IN`, `is_built_in`), `tests/tests/types.rs`

**What's wrong.** R-1208 now says a type morm doesn't know "is one that isn't one of Postgres's own (`pg_catalog`) types", and that every built-in morm maps nothing to is refused, apart from the five exceptions. Two kinds of `pg_catalog` type still count as unknown, so a string field compiles on them, sent as `text` cast to them.

- **An array type by Postgres's own name**, `_` and the element, when the element isn't in `sql_type.rs`'s short `BUILT_IN`. That list has 31 names, step 09's for S9-16, so `_char`, `_name`, `_money` and `_interval` are refused. But `_tstzrange`, `_tsrange`, `_cid`, `_xid`, `_xid8`, `_tsvector`, `_tsquery`, `_point` and the rest aren't, and their element is kept as the `_` name. `morm_core::cast::is_built_in` strips only `[]`, so it doesn't see them either.
  - On 18.6, 190 `_` array types in `pg_catalog` have an element outside that short list.
  - This is the spelling Postgres itself prints for an array column, as `information_schema.columns.udt_name` and `pg_type.typname` do, so it is an easy one to copy into `sql`.
- **The system catalogs' row types**, such as `pg_class` or `pg_namespace`. Choice 16 leaves them out of `BUILT_IN` because they "aren't column types", but they are: `CREATE TABLE t (c pg_namespace)` works. Their text input coerces each attribute, so a `name` attribute cuts to 63 bytes.

The test that compares morm's list with each server's filters out `typname ~ '^_'` and `typtype = 'c'`, so it can't see either kind.

**Would it?** It loses data. The field compiles, and the value Postgres stores differs from the one the app wrote, with no error. This is the case S13-4 (a) was chosen to rule out.

**Evidence.** These are from a model compiled on this branch, its values bound through `Field` with the casts `F` gives (`_tstzrange`, `_cid`, `_tsvector`), on 18.6 and 17.11 alike:

| Field and `sql` | Written | Stored |
|---|---|---|
| `String` on `_tstzrange` | `{"[2020-01-01 00:00:00.0000005+00,)"}` | `{"[\"2020-01-01 06:00:00+06\",)"}` |
| `Vec<String>` on `_cid` | `["-1"]` | `{4294967295}` |
| `String` on `_tsvector` | `{"b a a"}` | `{"'a' 'b'"}` |
| `String` on `pg_class` | (compiles) | not run |
| a `pg_namespace` row with a 70-character name, by psql | 70 characters | `nspname` keeps 63 |

`Vec<String>` on `_xid8` and on `_point` compile too. The same `sql` written with `[]` (`tstzrange[]`, `tsvector[]`) is refused.

**Fix.**
- Read `_` and any built-in element (morm-core's full `BUILT_IN`, not the short list) as that element's array, in `canonical` and in morm-core alike. Then `_tstzrange` is `tstzrange[]` everywhere, and refused or carried as `tstzrange[]` is. One list in morm-core, used by both, avoids the two drifting apart again.
- Count the system catalogs' row types (`typtype = 'c'` in `pg_catalog`) as built-ins, refused as every other unmapped built-in is. R-1208's definition already covers them, so choice 16's exclusion goes, and the PR body says so.
- Extend `built_ins_a_string_may_sit_on_refuse_what_they_cant_hold`:
  - every `pg_catalog` type the server has, row types included, is a built-in to morm;
  - every `_` array name (`typarray`'s `typname`) reads as its element's `[]`.
- Add `_tstzrange`, `_cid` and `pg_class` to `built_ins_that_cut_and_sql_that_isnt_a_type.rs`.
- No requirement text needs to change, since R-1208 already says this.

### S13-16 · nit · `crates/morm/src/param.rs` (`SqlType`'s rustdoc), step 50's R-1218 and R-1296 table lines

`SqlType`'s rustdoc still says "A user type implements it to be a field or a free parameter". A free parameter now also needs `Fits<Self>`, and a free `&v` needs `morm::field_value!`'s `Fits<&Self>`. `contracts.md` and `Param`'s rustdoc say so; `SqlType`'s doesn't. Likewise, step 50's R-1296 line names a key or a `.set` value, but not a free `&v`, as needing the macro. Nothing it says is false, and the compiler refuses the missing impl, so this is for the backlog. One sentence in `SqlType`'s doc, and "or by reference as a free parameter" in R-1296's line when step 50 is built, would close it.

### S13-17 · nit · PR body

Open question 2 (a collation in `sql`) isn't marked answered, though the owner chose (a) ("Step 13's fix 1 choice") and the fix builds it. The fix round's summary should say "*Answered (a)*", as question 1 does.
