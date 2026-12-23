# Step 13, focused check 5 (fix rounds 3 and 4): PR #24 at `4d6c47b`

A focused check under "Review cap": only `git diff 3618b32 origin/step-13-types`, with the three merges of main (`5501310`, `18d19a6`, `199ba48`) read through `git show --remerge-diff`. Read on `origin/main` (`22ba1a0`): INDEX Decisions from "Step 13's review 3" to "Step 13's fix 3 choices", and "chrono unmaintained"; `briefs/step-13-fix-3.md` and `-fix-4.md`; PR #24's body, fix round 3 and fix 4 (choices 19 to 30). I didn't read or run `plans/models/`.

## Summary

- **Blocks:** S13-20 and S13-21, both plan text only. Neither makes the code on the branch wrong. Both are a few words, and both fit step 41's budget (466 tokens left).
  - **S13-20:** the plan's text still treats chrono's types as the default timestamps in four places. The main one is step 41's list of type families, and the time crate's types are missing from it. Built as written, step 41 would refuse a harmless timestamp precision change on an `OffsetDateTime` or `PrimitiveDateTime` field, which is now the default. That is wrong behaviour, but it fails closed: no data is lost and no user is misled.
  - **S13-21:** nothing in R-1305 or T-0339 says how the test-only switch is kept out of a user's build. If step 41 builds it as a feature, a setting or an environment variable, an app could turn R-1305 off. A `String` could then sit on a new built-in type and its values change silently, so this one could lose data.
- **Nits** (for `plans/backlog.md`): S13-22, S13-23, S13-24.
- **The merges are sound.** Every conflict keeps both steps' behaviour, and every regenerated `.stderr` still shows the error its case was written for. Choice 20 is right: on 18.6, `'1'::serial` fails with "type does not exist", while `CREATE TABLE` gives `serial`, `serial4`, `bigserial`, `serial8`, `smallserial` and `serial2` columns of `integer`, `bigint` and `smallint`. R-1212 says so.
- **S13-18 and `Vec<u8>` (b) are right.** `_int2`, `"_int4"`, `pg_catalog._int8` and `_numeric(3,0)` take the cast in their own spelling and the carrier of their `[]` spelling. `_int2[]`, `_int4[]` and `_int8 array` are refused at compile time, and Postgres has no such types. The round trip passed on 15 to 18, on TCP and Unix sockets.
- **chrono opt-in is done as decided.** The defaults are `time`, `uuid` and `decimal`. `deny.toml` ignores nothing, and `deny-chrono.toml` is exactly it plus one ignore. Nightly checks both builds. Choice 23 holds for cargo-audit 0.22.2.
- **uuid (a) works.** I compiled it by hand: without the feature, each UUID base fails with only the stand-in's message, and `base = "common"` compiles.
- **The workflows match the PR body,** and nothing else in them changed.
- **Ready to merge?** No, not until S13-20 and S13-21 are fixed. They are wording fixes in steps 13 and 41, and a focused check should be enough after them. CI is green, every checker is at 0, and PR #24 is `MERGEABLE`/`CLEAN`.

## Checks run

- **CI on `4d6c47b`:** push run 51387408046 and pull-request run 51387419040 were both green (26 jobs). The integration job passed on all eight version and transport pairs (15 to 18, TCP and Unix):
  - `a_byte_list_on_an_underscore_integer_array_round_trips_as_on_int2_brackets` passed.
  - "chrono's types on Postgres": `test result: ok. 13 passed`.
  - Step 06's `schema` step: `4 passed`.
  - The `unit` job's feature step ran every line, the uuid-off doc tests included.
- **Nightly dispatched on the branch:** run 51387508408 was green.
  - The `property` job's new step ran `tests/types.rs`.
  - `deny`: `advisories ok` for the default build, and `advisories ok` for `--features morm/chrono --config deny-chrono.toml`.
  - `audit`: `1 allowed warning found` (chrono 0.4.46, RUSTSEC-2026-0543, "unmaintained"). The exit code was 0.
- **Checkers on the PR head:**
  - `check_coverage.py --step 13 --code crates tests benches fuzz .github` and the plain form: 1306 requirements, 340 test obligations, 0 problems.
  - `check_step_refs.py`: 0 gaps.
  - `budget.py`: 0 over the cap. Step 41 is at 179,534 (100%).
  - `decisions_by_step.py`: 329 Decisions, 0 gaps, and the committed `.md` is unchanged.
- **Changed IDs:** the manifest diff against both `3618b32` and main matches the PR body. Changed: R-0049, R-0050, R-0186, R-0201, R-0207, R-0412, R-1212, R-1223 and T-0334. New: R-1305, R-1306, T-0339 and T-0340.
- **Mergeability:** GitHub reports `MERGEABLE`/`CLEAN`, and `git merge-tree --write-tree origin/main origin/step-13-types` writes a tree with no conflicts.
- **On a throwaway 18.6:** `_int2[]` is "type does not exist". `'{1.234}'::_numeric(5,2)` is `{1.23}` (`numeric[]`). `"_int4"` and `pg_catalog._int8` cast. The serial results are above.
- **A scratch crate on the PR head, built against morm by path:**
  - With `default-features = false, features = ["time", "decimal"]`: `base = "common_uuid"` and `"pk_uuid_only"` each fail with only the stand-in's `compile_error!`, and `base = "common"` compiles.
  - With the defaults: `Vec<u8>` on `_int2[]`, `Vec<i32>` on `_int4[]` and `Vec<i64>` on `_int8 array` are compile errors, and `Vec<i64>` on `_numeric(3,0)` is refused as too narrow.
  - The cast and carrier pairs: `Vec<u8>` on `_numeric` is (`_numeric`, `NumericArray`), as on `numeric[]`. `Vec<i32>` on `_int4` is (`_int4`, `Int4Array`). `Option<Vec<i64>>` on `"_int8"` is (`"_int8"`, `Int8Array`).

## The merges

- **`5501310` (step 06's PR #17), with 8 conflicts. Each keeps both sides:**
  - `sql_type.rs`: step 13's `ColumnType` and step 06's `canonical_type`/`known_type` sit side by side. Both read the serial names as their integer types.
  - morm's `Cargo.toml`: `uuid` stays optional and on by default (choice 19). The UUID bases are `#[cfg(feature = "uuid")]`, each with its stand-in macro.
  - `lib.rs`: both module sets. `schema_tests` is gated on `uuid`, and the `__private` re-exports are the union, with `NotDecimal` and `NotNullable`, `BaseClean` and `NotScaled` all present. `uuid_v7` is gated on the feature.
  - `tests/Cargo.toml`: both `[[test]]`s.
  - Step 09's `model_rule_len_default_and_column`: S6-15's quoted `'5'` and S13-4's comment and refusals are both kept.
  - The four conflicted `.stderr` files and the three that git merged on its own (`fields_that_dont_fit`, `model_option_default_of_the_wrong_kind`, `model_rule_on_a_base_field`) now hold rustc's output from both steps. Each still has the error its case was written for: S6-15's E0080 on each field, S13-4's refusals, and the E0277 `SqlType` errors for `Point` and `usize`. What changed is only extra `Probe` E0599 notes and impl lists.
- **`18d19a6` and `199ba48`:** `--remerge-diff` shows nothing, so neither had a conflict. CI ran the whole suite on the result.
- **Choice 20** is right on Postgres (see Checks run), and R-1212 lists the six names. A quoted `"serial"` is a corner case, covered in S13-24.

## S13-18 and `Vec<u8>` (b)

- `int_column` reads `_int2`, `_int4`, `_int8`, `_numeric` and `_uuid` through `array_element`, bare, quoted or after `pg_catalog.`, as a list of the element. `SqlColumn::underscore` is gone, so a `Vec<u8>` on any of these gets the same CHECKs and reads as on the `[]` spelling.
- `"_INT4"` and `myschema._int2` stay refused (the fail case). An underscore name followed by `[]` is refused too, by step 13's `SqlType` check, which matches Postgres having no such type.
- R-0201 now says that the `_` names "are taken exactly as their `[]` spellings, with the same CHECKs and reads", which matches the code. The one gap in its wording is in S13-23.
- **The round trip:** each column was written through its field's carrier and cast, by `query_typed` and by a prepared statement. The values were `0` and `255`, empty, and NULL on the `Option`. Each was read back owned, by name and borrowed. Hand-written DDL carrying `int2[]`'s CHECKs refuses a NULL element, a second dimension, 256, -1, and each element type's own limits, with the right constraint. On a table without the CHECKs, the three read paths return `Error::OutOfRange` naming the field for a value out of range, and an error for a NULL element or a second dimension. This proves it on 15 to 18.

## S13-19

- **R-1305 and T-0339 (step 41) are clear and buildable.** They say what was decided: no extra round trip; the type, or an array's element type, checked when it's in `pg_catalog`; and the model, the field and the type named.
  - **Could the text be shorter?** Yes, by about 20 words. The first sentence's rationale can be folded into one clause: "A newer Postgres major can add types missing from morm-core's lists of Postgres's own types (its built-ins and the system catalogs' row types), and a `String` on one would be sent as `text` cast to it and changed with no error." That frees budget for S13-20 and S13-21.
  - **The test-only switch** is S13-21.
- **R-1306 and T-0340 (step 50) are clear and buildable.** The "Releases" heading is a sensible home for them. The `release.yml` matrix is missing from both (S13-22).

## chrono opt-in

- **Cargo features:**
  - morm's features are `default = ["time", "uuid", "decimal"]` and `chrono = ["dep:chrono", "tokio-postgres/with-chrono-0_4"]`.
  - No other manifest turns on `with-chrono-0_4`.
  - `tests/Cargo.toml`'s chrono is optional, behind `morm-tests/chrono`, and `tests/types.rs` has `required-features = ["chrono"]`.
- **The deny configs:**
  - `deny.toml` has no `[advisories]` section.
  - `deny-chrono.toml` is `deny.toml` byte for byte, followed by one `[advisories] ignore` entry for RUSTSEC-2026-0543 with its reason.
  - `repo_policy`'s `only_a_chrono_build_ignores_chronos_advisory` pins both files, the README notice and the default feature line.
- **The nightly checks:**
  - The `deny` job checks both builds.
  - The `audit` job has no ignore. cargo-audit 0.22.2 reports RUSTSEC-2026-0543 as an "allowed warning" and exits 0, so choice 23 holds.
  - R-0049's "passes `cargo audit` with no advisory ignored" is literally true. A reader should know that the warning still prints, because the lock file lists chrono.
- **The README notice** is loud, in the house format:
  - what it does;
  - when it's right;
  - what you give up, including that the app's own `deny.toml` must ignore the advisory;
  - how to proceed;
  - a "use this when" line.

  The features paragraph is updated too.
- **Step texts:** R-0049, R-0186, R-0207, T-0334 and step 16's examples changed. Others still name only chrono's types where the default types belong (S13-20).

## uuid (a)

- Without `uuid`, `base = "common_uuid"` and `"pk_uuid_only"` resolve to stand-in macros that stop the build with a message naming the feature and the alternative base. I confirmed this by hand (see Checks run).
- R-0050 now says this.
- The `compile_fail` doc tests that CI runs with uuid off don't compare the message, as choice 29 says. My hand check covers that gap.

## Workflows

- `git diff origin/main origin/step-13-types -- .github` shows only these changes:
  - `ci.yml`'s feature step (the chrono lines and the uuid-off doc tests) and its chrono types step;
  - `nightly.yml`'s chrono types step in `property`, its deny step for the chrono build, and the audit comment;
  - `release.yml`'s chrono types step in `test`.

  That is exactly what the PR body says. The schema step and the `MORM_TEST_RESTART` lines came in from main.
- The restart guard still matches: `ci.yml integration`, `nightly.yml property` and `release.yml test`. The new `every_integration_run_also_runs_chrono_types` checks the same three jobs.
- The chrono step needs no `MORM_TEST_RESTART`, because `types.rs` doesn't restart the server.

## PR body

It is accurate for fix round 3 and fix 4, apart from what S13-20 adds. The changed and new IDs, run numbers, checker totals and choices 19 to 30 all match what I found.

## Findings

### S13-20 · blocks · R-1103, R-1213 (step 13); step 41's family list (R-1108's paragraph); `contracts.md` · `plans/plan-approved/steps/13-types.md`, `41-rolling.md`

**What's wrong.** The plan's text still names chrono's types as the representatives of the timestamp kinds, now that the time crate's types are the default. The brief asked for every step text that assumed chrono by default to be changed, and these weren't:

- **Step 41, line 71: the family list for the startup check.** It reads "for `DateTime<Utc>` and `Timestamp`, `timestamptz` with any precision, and for `NaiveDateTime`, `timestamp` with any precision … Every other field needs the same type, with the same length or precision".
  - `OffsetDateTime` and `PrimitiveDateTime` are now the default timestamps (R-0186, the README), but they aren't in a family.
  - Built as written, a binary with an `OffsetDateTime` field built against `timestamptz(3)` fails its pool's start after a harmless change to `timestamptz(6)`. A chrono field, or `Timestamp`, passes that change.
  - Step 41 doesn't read step 13 (choice 27), so it can't pick this up from step 13's text.
- **Step 13, R-1103.** It has the same family list ("`DateTime<Utc>` and `Timestamp` read `timestamptz` with any precision, and `NaiveDateTime` reads `timestamp` …, and there are no others").
- **Step 13, R-1213 ("`SqlType` for every type morm maps").** It lists chrono's four but not the time crate's four. Those are built (choice 8, `time_types.rs`: `OffsetDateTime` carries `timestamp`, `PrimitiveDateTime` carries `timestamptz`) and tested on Postgres in `tests/time_types.rs`, with tags for R-1207, R-1213 and R-1302.
  - T-0334 now says the time types are used "in their place", but it begins "takes each type R-1213 lists", and R-1213 doesn't list them.
  - R-1207's and R-1302's cross-carrying ("an instant (`DateTime<Utc>`, `Timestamp`) on `timestamp`", "`NaiveDateTime` on `timestamptz`") likewise name only chrono's types.
- **`contracts.md`, the comment at about line 359.** It reads "step 13: each type it adds (Decimal, Numeric, DateTime<Utc>, NaiveDateTime, NaiveDate, NaiveTime, serde_json::Value), tested by T-0334", and has the same omission.

**Consequences.**

- *Wrong behaviour,* once step 41 is built from this text: the startup check refuses a compatible timestamp precision change on the default build's timestamp fields. It fails closed: no data is lost and no user is misled.
- The step 13 code on this branch is right. Only the plan's text is wrong.

**Evidence.** `grep -n "NaiveDateTime\|DateTime<Utc>" plans/plan-approved/steps/*.md` on the branch finds steps 13 (lines 57, 58, 67, 69, 107, 111 and 112) and 41 (lines 71 and 128). In `crates/morm/src/time_types.rs`, `time_type!` carries `["timestamptz", "timestamp"]` and `["timestamp", "timestamptz"]`.

**Recommended fix.**

- **Step 41's family list:** "for `DateTime<Utc>`, `OffsetDateTime` and `Timestamp`, `timestamptz` with any precision, and for `NaiveDateTime` and `PrimitiveDateTime`, `timestamp` with any precision". That is about 10 tokens.
- **R-1103:** the same.
- **R-1213:** add "the `time` crate's `OffsetDateTime`, `PrimitiveDateTime`, `Date` and `Time` as chrono's `DateTime<Utc>`, `NaiveDateTime`, `NaiveDate` and `NaiveTime`".
- **R-1207 and R-1302:** "an instant (`DateTime<Utc>`, `OffsetDateTime`, `Timestamp`)", and "a naive time (`NaiveDateTime`, `PrimitiveDateTime`)".
- **The `contracts.md` comment:** the same addition, if contracts may be edited. Otherwise, leave it and let R-1213 carry the list.
- Keep `manifest.json` in step.

### S13-21 · blocks · R-1305, T-0339 (choice 25) · `plans/plan-approved/steps/41-rolling.md`

**What's wrong.** T-0339 leaves a type out of morm's lists "by a test-only switch". Neither R-1305 nor T-0339 says how the switch is kept out of a user's build.

- Step 41's tests live in the separate `morm-tests` crate, so morm's `cfg(test)` can't serve. The switch has to be something that crate can turn on.
- A step 41 agent could reasonably build it as a cargo feature, a hidden public function, a `morm.toml` setting or an environment variable.
- Any of those could be turned on in a user's build or deployment, which would silence R-1305 without a word. A `String` could then sit on a type a newer Postgres adds, and its values would change silently, which is the very loss S13-19 closed.

**Consequences.** It could lose data, if built leaky. The text doesn't rule that out, and this check's brief asks for exactly this.

**Recommended fix.** In T-0339, replace "by a test-only switch" with "by a switch only a build under the test crate's own `cfg` flag has (as `--cfg morm_mgr` is for morm-mgr), never a feature, setting, function an app can call, or environment variable". Add the same few words to R-1305 if the step's own sentence should carry it. If the budget is tight, take the ~20 words from R-1305's first sentence (see S13-19 above).

### S13-22 · nit · R-1306, T-0340 · `plans/plan-approved/steps/50-readme-release.md`

R-1306 and T-0340 name "every Postgres matrix in `ci.yml` and `nightly.yml`". `release.yml`'s `test` job has its own `pg: [15, 16, 17, 18]` matrix, which is the one a release itself runs.

- A new major added to `ci.yml` and `nightly.yml` but not `release.yml` passes T-0340.
- The release would then ship claiming a major its own test job never ran.
- CI has still tested it, so nothing is wrong in the library.

**Fix:** "every Postgres matrix in the workflows (`ci.yml`, `nightly.yml`, `release.yml`)", in both.

### S13-23 · nit · R-0201 · `plans/plan-approved/steps/05-model-types.md`

R-0201's parenthesis lists only `_int2`, `_int4` and `_int8` as "Postgres's own names for those arrays". The code also takes `_numeric`, with `(p,0)` too, for a `Vec<u8>`, as it takes `numeric[]`: cast `_numeric`, carrier `numeric[]`.

The behaviour is right, since `numeric(p,0)[]` is one of "those arrays". The list just reads as complete when it isn't.

**Fix:** "(`_int2`, `_int4`, `_int8`, `_numeric`, quoted or after `pg_catalog.`)", or "such as `_int2`".

### S13-24 · nit · R-1212, choice 20 · `crates/morm-core/src/cast.rs`, `crates/morm-macros/src/sql_type.rs`

On 18.6, `CREATE TABLE t2 (a "serial")` makes an `integer` column with a sequence, as bare `serial` does, while `pg_catalog.serial` is "does not exist". morm handles the quoted form differently:

- `cast_name("\"serial\"")` is `"serial"`, and a unit case pins that.
- `int_column` reads a quoted `"serial"` as no integer type.
- An integer field on `sql = "\"serial\""` is therefore a compile error, though the column is `integer`.
- A `String` field on it compiles, as on a type morm doesn't know, and fails on first write with "type "serial" does not exist".

Nothing changes silently. **Fix:** read a quoted, all-lower-case `"serial"`, `"serial4"`, `"bigserial"`, `"serial8"`, `"smallserial"` and `"serial2"` as the bare names, or refuse them naming the bare spelling.

## Cleanup

Removed: the throwaway 18.6 cluster and the scratch crate, both under `.claude/scratch/` in my worktree, the socket directory `~/.claude/scratch/chk5`, and the local branch. Nothing is left running.
