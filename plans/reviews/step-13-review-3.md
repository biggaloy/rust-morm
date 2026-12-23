# Step 13, review 3 (fix round 2): PR #24 at `3618b32`

Review 3 of step 13 (numbers and special types), PR #24, branch `step-13-types`, head `3618b32`. Under "Review cap" this is the last review, focused on fix round 2. Scope: `git diff 168e64a origin/step-13-types`, 4 commits, none of them merges of main.

What I read:
- On `origin/main` (`02b4e0a`): `plans/reviews/step-13-review-2.md`, INDEX Decisions "Step 13's review 2", "Step 13's review 2 choice" and "Step 13's fix round 2", and `plans/briefs/step-13-fix-2.md`.
- On the PR branch: R-1208 in `steps/13-types.md`, the diff, and the code it calls (`type_key`, `is_known`, `is_built_in`, `is_refused_built_in` in `morm-core`'s `cast.rs`; `canonical` and `column_type` in `morm-macros`'s `sql_type.rs`; step 05's `int_column`).
- The PR body's "Fix round 2" section.

`plans/models/` wasn't read or run.

## Summary

- **Blocks:** none.
- **Nits:** 2 (S13-18, S13-19), for `plans/backlog.md`.
  - S13-18: an integer list on an integer array spelled by its `_` name (`Vec<i32>` on `_int4`) is still refused, though `int4[]` compiles. That is step 05's integer check, unchanged on main, but it goes against "accepted exactly as the element's array". It is a compile error only.
  - S13-19: the two lists cover the Postgres versions CI runs. morm doesn't refuse a server above 18, and nothing in the plan adds a new major to CI.
- **S13-15** is fixed as decided:
  - one list in morm-core serves both places;
  - every `_` name of a built-in reads as its element's array, refused or accepted as that array is (apart from S13-18's integer case);
  - all 144 catalog row types are refused;
  - no valid user type I tried is refused.
- **S13-17** is fixed: open question 2 is marked "*Answered (a)*".
- **Choice 18** is sound for Postgres 15 to 18 (see S13-19 for later versions).
- **Ready to merge?** Yes on its own content. But step 06's PR #17 merged into `main` (`b0c20a2`) while this review ran, so PR #24 now conflicts in 8 files. As planned, a fix takes main in, then a focused check of the merge, then the merge.
  - The 8 files: `sql_type.rs`, morm's `Cargo.toml` and `lib.rs`, `tests/Cargo.toml`, step 09's `model_rule_len_default_and_column` `.rs` and `.stderr`, and the `.stderr` of `model_numeric_default_must_fit` and `model_usize_and_isize`.

## Checks run

- **Checkers on `3618b32`:**
  - `check_coverage.py --step 13 --code crates tests benches fuzz .github` and the plain form: 1304 requirements, 338 test obligations, 0 problems.
  - `check_step_refs.py`: 217 pairs, 0 gaps.
  - `budget.py`: 0 over the cap.
  - `decisions_by_step.py`: 306 Decisions, 0 gaps, and `decisions_by_step.md` is unchanged.
- **The same checkers on its merge with `origin/main` at `02b4e0a`** (`git merge-tree`, tree `49eb11a`): the same totals, and 318 Decisions with 0 gaps. `decisions_by_step.md` is unchanged.
- **CI on `3618b32`:** green on push (run 51338201032) and on pull request (run 51338213107), 52 check runs, all successful.
  - The push log shows `built_ins_a_string_may_sit_on_refuse_what_they_cant_hold ... ok` in all 8 integration jobs (15 to 18, tcp and unix).
  - The three earlier fix-round heads' runs were cancelled, as superseded.
- **Merging:**
  - With `origin/main` at `02b4e0a`, when the review started: clean, and the checkers above ran on that merge. Main had changed only `plans/` since the branch point.
  - With `origin/main` at `b0c20a2`, after PR #17 (step 06) merged during this review: it conflicts in the same 8 files that review 2 found against PR #17's head `3a2cb9a`.
- **Local, offline, on throwaway Postgres 18.6 and 17.11.** The servers were in this worktree's `.claude/scratch/`, with sockets under `~/.claude/scratch/s13r3` and `timezone = Asia/Dhaka`.
  - `--test types --test models --test model_types --test rules`: all passed on both (13, 5, 6 and 3 tests).
  - `-p morm-core --lib`: 36 passed. `-p morm-macros --lib`: 62 passed.
  - The trybuild suite: the S13-15 case and step 09's `model_rule_len_default_and_column` and `model_rule_default_breaks_a_bound_or_choices` match.
    - Three unrelated cases (`no_list_of_lists`, `option_fits_only_an_option_field`, `retry_needs_a_clone_closure`) mismatch locally only.
    - They differ in rustc's note pointing into `core/src/panic.rs`, because this machine has `rust-src` installed.
    - CI's `trybuild` job, on the same 1.99.1, passes them.
- **`CATALOG_ROW` against the servers:**
  - `pg_catalog`'s `typtype = 'c'` types are 144 on 18.6 and 142 on 17.11.
  - The union is 144 names, identical to `CATALOG_ROW`, and 17.11's set is inside 18.6's.
  - CI's test checks 15 and 16.

## S13-15 as decided

**One list.** `sql_type.rs`'s 31-name `BUILT_IN` is gone. `canonical` now calls `morm_core::cast::array_element`, and so do `type_key`, `is_known` (through `element`) and `is_built_in`. `array_element` strips one leading `_` and accepts the rest only if it is in `BUILT_IN` or `CATALOG_ROW`, or is `citext`. Every name in the old short list is in morm-core's `BUILT_IN`, so step 09's reading of those names is unchanged.

**Underscore names and catalog row types, compiled on this head.** These were a test file in this worktree that was never committed, and has been deleted.

All 29 of these are refused, each naming the field, its type, the `sql`, and the element's array:

| Kind | `sql` tried |
|---|---|
| Case, quoting and `pg_catalog.` | `_CID`, `PG_CATALOG._CID`, `pg_catalog."_cid"`, `"pg_catalog"."pg_class"`, `PG_CLASS` |
| Catalog row types and their arrays | `_pg_class`, `pg_roles[]`, `pg_stat_activity`, `pg_aios` |
| Arrays of unmapped built-ins | `_xid8`, `_point`, `_tsvector`, `_money`, `_name`, `_aclitem`, `_regclass`, `_jsonpath`, `_txid_snapshot`, `_pg_snapshot`, `_int2vector`, `_oidvector` |
| With modifiers | `_interval(3)`, `_timetz(3)` |
| Multirange and pseudo-type arrays | `_int4multirange`, `_record` |
| Arrays morm knows, on a type that doesn't carry them | `String` on `_tstzrange`, `Vec<String>` on `pg_catalog._tstzrange` |
| An integer list on a non-integer column | `Vec<i32>` on `_bpchar(1)` and on `_pg_lsn` |

These compile, as they should:

| Kind | `sql` tried |
|---|---|
| The five exceptions' arrays, on `Vec<String>` | `_xml`, `_bit(8)`, `_varbit`, `_macaddr`, `_pg_lsn` |
| `citext` and its array | `_citext`, `ext._citext`, `public.citext`, `citext[]` |
| Other arrays morm knows | `_text`, `_varchar(5)` and `_bpchar(3)` on `Vec<String>`; `_numeric(10,2)` on `Vec<Decimal>`; `_float8`, `_float4`, `_timestamptz` and `_date` on their lists; `_jsonb` on `Vec<serde_json::Value>` |
| A range list by its `_` name | `_tstzrange` on `Vec<Range<DateTime<Utc>>>`, newly carried as `tstzrange[]` |
| User types | `_my_type`, `_my_enum`, `"_CID"`, `_pg_class_x`, `pg_classes` |
| A catalog name in another schema | `public._cid`, `public.pg_class`, `app.pg_stats` |
| An extension's type | `ltree` |

**Nothing valid is wrongly refused**, apart from S13-18.
- A user type spelled with a leading `_`, or named like a catalog row in another schema, is refused only when written unqualified.
- Then Postgres itself resolves it to `pg_catalog`'s type, since `pg_catalog` is searched first unless `search_path` names it later.
- One narrow case: a user's own `public.pg_aios`, written unqualified, on 17 or earlier, which has no `pg_aios`. morm refuses it. The error names the `sql`, and writing `public.pg_aios` compiles. It never lets a value through wrongly, so I don't raise it.

**Domains over built-ins.** R-1208 keeps these as types morm doesn't know, in any schema, and that is settled. `information_schema.sql_identifier`, a domain over `name`, therefore compiles on a `String`, as R-1208 says.

**The Postgres test** (`built_ins_a_string_may_sit_on_refuse_what_they_cant_hold`) takes every `pg_catalog` type with no filter. Each must be a built-in to morm. For each array:
- its `_` name's `type_key` must be the element's `[]`;
- `array_element` must give the element;
- `is_refused_built_in` must agree between the two spellings.

Every `typtype = 'c'` type must be refused. It also shows the three silent changes on the server: `_cid` `-1` stored as `4294967295`, a `_tstzrange` bound rounded, and a `pg_namespace` row's `nspname` kept to 63 bytes. It passes on 15 to 18 in CI and on 18.6 and 17.11 here.

**The trybuild case** has `_tstzrange` (`String`), `_cid` (`Vec<String>`) and `pg_class` (`String`), with the expected messages. The earlier entries' `.stderr` lines moved only by line number.

**Requirement text.** R-1208's wording already covers both kinds ("isn't one of Postgres's own (`pg_catalog`) types"). No ID changed, and that is right.

**README.** The notice's one new sentence says what the code does: `pg_class` is refused, `_cid` is `cid[]` and refused, and `_tstzrange` is `tstzrange[]`, which a `String` doesn't carry. The four parts of the notice are unchanged.

## Choice 18

- **What the list holds.** `CATALOG_ROW` is a fixed list equal to the union of 17.11's and 18.6's catalog row types. CI's test asserts that each server's `pg_catalog` types, row types included, are all in morm's lists. It doesn't assert the reverse, which is right, since 15 has fewer.
- **Within 15 to 18, the check is complete.** A missing name on any version CI runs fails the test.
- **Can it go stale?** Yes, the same way `BUILT_IN` already can (S13-19):
  - A Postgres 19 that adds a system view adds its row type, and that new type counts as unknown.
  - morm refuses only servers below 15 (`ServerTooOld`), and the check runs at compile time.
  - The test catches it only once CI runs 19.

## Step 09's array reading

`canonical`'s only change is which names `_` may precede, now morm-core's full list.
- `rules.rs`'s unit tests keep every earlier equal and unequal pair and add the new ones. `my._cid` isn't `cid[]`, and `_my_type` isn't `my_type[]`.
- Step 09's two trybuild cases (`len` and `choices` refusals) match unchanged.
- One thing changed beyond refusals: a range list written by its `_` name now carries as `tstzrange[]`, as the decision says. Before, it was an unknown type sent as `text`.

## PR body

- The "Fix round 2" section is accurate: 144 row types on 18.6, the union of 17.11's and 18.6's, the run numbers, no changed IDs.
- Choice 16 is marked "*Corrected in fix round 2*".
- Open question 2 reads "*Answered (a), and built in fix round 1*".
- The body ends with the session's PR attribution lines.

## Findings

### S13-18 · nit · R-1208, S13-15 · `crates/morm-macros/src/model_types.rs` (`int_column`)

**What's wrong.** An integer field's list on an integer array spelled by its `_` name is refused with step 05's integer message ("its column must be an integer column ... but its `sql` is `_int4`"), though the same list on `int4[]` compiles. The decision says such a name "is refused or accepted exactly as the element's array would be".
- `int_column` reads only `int2`, `int4`, `int8`, `numeric`, `uuid` and their SQL spellings, so `_int4` is `Other` for it.
- Fix round 2 didn't introduce this: `origin/main` and `168e64a` behave the same.

**Evidence.** Compiled on this head, and identically on `168e64a` and `origin/main`:

| Field and `sql` | Result | The `[]` spelling |
|---|---|---|
| `Vec<i32>` on `_int4` and on `pg_catalog._int4` | refused | `int4[]` and `integer[]` compile |
| `Vec<i64>` on `_int8` | refused | `int8[]` compiles |
| `Vec<i16>` on `_int2` | refused | `int2[]` compiles |
| `Vec<u32>` on `_int8` | refused | `int8[]` compiles |
| `Vec<i64>` and `Vec<u64>` on `_numeric` | refused | `numeric[]` compiles |
| `Vec<u128>` on `_uuid` | refused | `uuid[]` compiles |

A scalar `i32` on `_int4` is rightly refused.

**Would it?** No wrong behaviour and no data loss: it is a compile error, and `int4[]` works. Its message mildly misleads, since it implies `_int4` isn't an integer column.

**Fix.** In `int_column`, read a `_` name through `morm_core::cast::array_element` as its element with the list flag set, the way `canonical` does, and add a pass case for `Vec<i32>` on `_int4`. It is cheap enough to ride with the fix that now takes main in.

### S13-19 · nit · R-1208, choice 18 · `crates/morm-core/src/cast.rs` (`BUILT_IN`, `CATALOG_ROW`), `.github/workflows/ci.yml`

**What's wrong.**
- morm's lists of Postgres's own types are complete for 15 to 18, the versions CI runs.
- morm accepts any server from 15 up, and the check is at compile time.
- Nothing in the plan adds a new Postgres major to CI's matrix or to the lists before morm is used against it.
- So on a later major, a built-in type or catalog row type it adds counts as unknown, and a `String` may sit on it as `text` cast.
- The test would catch it only on the day CI runs that version.

**Would it?** Not on any version CI runs. On a later major it could store a value changed with no error, the S13-4 case, though only for a type Postgres adds later that a user also writes into `sql` on a string field.

**Options for the owner (backlog):**
- **(a)** A plan line, in step 50's release checklist or CI's comments, that each new Postgres major joins CI's matrix before a release claims it. The failing test then says which names to add.
- **(b)** Additionally, step 41's startup check, which already compares each field's column type with the database's, refuses a string field whose column type is in `pg_catalog` but not in morm's lists.

**Recommendation:** (a). It is cheap and keeps the check at compile time. (b) is a fallback, if the owner wants a guard on servers above the CI matrix.
