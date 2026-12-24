# Step 56, review 3 (the last full review): PR #33 at `f738ee5`

This is review 3 of step 56 (enums, domains and composite types in Rust): PR #33, branch `step-56-enum-types`, head `f738ee5`. Under "Review cap" it's the last full review, focused on fix round 3. Scope: `git diff 91f723a origin/step-56-enum-types`, the non-merge commits `8253efd` to `a082485`, leaving out what the merge of main (`f738ee5`) brought in.

**Read on `origin/main` (`e9b3d57`, then `7cb8452`):**
- `plans/reviews/step-56-review-2.md`
- INDEX Decisions "Step 56's review 2" and "Step 56's review 2 choices"
- `plans/briefs/step-56-fix-3.md`
- `plans/coordinator-briefs.md`'s common rules and "Review cap"

**Read on the PR branch:**
- R-1308, R-1241, T-0343, T-0344 and T-0346 in `steps/56-enum-types.md` and `manifest.json`
- the code the round changed: `text_time.rs`, `model_core.rs` `column_value`, `model_types.rs` `sql_fits` and `carries_check`, `pg_types.rs` `composite`, the derive docs in `morm-macros/src/lib.rs`, the README, the trybuild cases and `enum_types.rs`
- the PR body's "Fix 3 (review 2)" section (choices 15 to 19)

`plans/models/` wasn't read or run. Settled owner answers aren't re-decided here. The queued nits S56-6 to S56-9 and S56-13 aren't raised again, and nor is S56-14, which still holds (below).

## Summary

**Blocks: 2 (S56-15, S56-16).**

- **S56-15 loses data and misleads (R-1308, README):** `#[pg_composite(sql = "uuid")]` on a `u128` field compiles. Inside a composite, an integer is written as decimal text. `uuid` input reads any 32 decimal digits as 32 hex digits, so such a value is stored as a different UUID with no error. Every other value fails the write. The README notice calls a field unchecked "right" when its type is the one its attribute maps to elsewhere in morm, and `u128` maps to `uuid` elsewhere (R-0203).
- **S56-16 misleads users (R-1308, the shared messages):** the `sql_fits` messages are written for a model's column. In a composite, several of them tell the user to "leave `sql` out", which in a composite turns the check off rather than picking a column. In the case where Postgres then rounds with no error (a negative-scale `numeric`), following that advice loses data. Others say to "write a column type the field's type carries", which in a composite means writing an `sql` that isn't the attribute's type.

**Nits: 2 (S56-17, S56-18),** for `plans/backlog.md`.

**Review 2's findings:**
- S56-10 and S56-11 are fixed as recommended.
- S56-12 is fixed as the owner chose: docs, a loud notice and an optional per-field `sql` checked at compile time. The exceptions are S56-15 and S56-16, which are in that new check.

The details and evidence are below.

**Is PR #33 ready to merge?** No. S56-15 and S56-16 are blocking. Both are small and sit in one place, a composite flag on `sql_fits`.

Under "Review cap" item 5, both go to the owner. The owner then chooses between two ways forward:
- fix them now, with a focused check;
- queue them with a loud README notice.

Recommendation: fix them now. Otherwise the PR is clean:
- CI is green on the head, both runs.
- Every checker is clean.
- The PR merges cleanly with `origin/main` `7cb8452`.

## Review 2's findings

| Item | Verdict | Evidence |
|---|---|---|
| S56-10 | Fixed | Every timestamp is written with `+00`. The probe below read 2,548 values back exactly, on 18.6 and on 17.11. |
| S56-11 | Fixed | The explicit-`sql` branch keys the list cast and list carrier on `Probe`'s `LIST_CAST` being `""`. Probe results below. |
| S56-12 | Fixed as the owner chose, except S56-15 and S56-16 | The README notice, the composite bullet, the derive docs and R-1308 say nothing checks a field without `sql` and what a mismatch loses. `#[pg_composite(sql)]` runs model's `sql_fits`. trybuild `pg_composite_sql` covers T-0346. |

### S56-10: what was checked

A probe was written for this review and not committed. It used a composite of `(timestamptz, timestamp)` pairs:
- `morm::Timestamp`, `OffsetDateTime` and `PrimitiveDateTime`, each on both attribute types;
- an `Option` of one, and a list with a NULL element.

Every field but the `Option` and the list had `#[pg_composite(sql)]`.

Thirteen values were written:
- a fraction with nanoseconds;
- a US DST-gap wall time (`2024-03-10 02:30`) and a DST-overlap one (`2024-11-03 01:30`);
- the EU switch instant;
- `1800-01-01`, under Kolkata's LMT `+05:53:28`;
- `1847-12-01 00:00:00.5`, under Dublin's `-00:25:21`, printed as `1847-11-30 23:34:39.5-00:25:21`;
- `1916-10-01 02:25:20`;
- `0044-03-15 23:59:59.999999 BC`, `4713-01-01 BC`, `0001-01-01`, `0001-12-31 BC` (year 0), `9999-12-31 23:59:59.999999` and `2000-02-29`.

The values were written in each of 14 sessions:
- `UTC`, `Asia/Kolkata`, `America/St_Johns` and `Australia/Lord_Howe`;
- `Asia/Kathmandu`, `Pacific/Chatham`, `America/New_York` and `Europe/Dublin`;
- `Europe/Amsterdam`, `Africa/Monrovia`, `Pacific/Kiritimati` (+14) and `Etc/GMT+12` (−12);
- `Asia/Colombo` and `America/Caracas`.

Each row was then read back in every one of those zones.

**Results, the same on 18.6 and 17.11:**
- 2,548 of 2,548 reads were exact.
- In UTC, Postgres held the same instant in every `timestamptz` attribute as the `timestamp` attribute's wall time `AT TIME ZONE 'UTC'`.

`morm::Timestamp` at Postgres's low end (`4714-11-24 00:00:00 BC`, and one microsecond after) and at `i64::MAX` unix microseconds was written and read in `UTC`, `Pacific/Kiritimati`, `Etc/GMT+12` and `Asia/Kolkata`. Every write and read was exact. That includes text Postgres prints as `4714-11-23 12:00:00-12 BC`.

The same writes, in SQL text on both servers, showed that a `timestamp` attribute drops the `+00` in every case, ` BC` kept, as R-1308 now says. This was 11 zones by 11 values.

**Choice 15** (no `zone` flag) is sound. The tests T-0343 names (`a_naive_time_written_in_any_zone_keeps_its_value_on_timestamptz` and the chrono case) pass on 18.6 and 17.11, with the whole `enum_types` suite: 12 passed on each.

### S56-11: what was checked

The probe model printed each column's metadata:

| Field | Cast | List cast | Carrier | List carrier |
|---|---|---|---|---|
| `a: Tags` (no `sql`) | `"r3tags"` | `""` | `text[]` | `unknown` |
| `#[col(sql = "r3tags")] b: Tags` | `r3tags` | `""` | `text[]` | `unknown` |
| `#[col(sql = "r3ints")] c: Option<Ints>` (a domain over `int4[]`) | `r3ints` | `""` | `int4[]` | `unknown` |
| `#[col(sql = "r3outer")] d: Outer` (a domain over the list domain) | `r3outer` | `""` | `text[]` | `unknown` |
| `e: Option<Outer>` (no `sql`) | `"r3outer"` | `""` | `text[]` | `unknown` |

So no list-domain field gets a list cast, with or without `sql`, through `Option` and through a domain over a domain.

**Choice 16:** keying on `Probe`'s `LIST_CAST` changes nothing for any other type:
- Every built-in non-list type's `CAST_LIST` is non-empty, `u8`'s `Probe` override (`int2[]`) included.
- A list's `Probe` gives `""`, as `IS_LIST` did.

T-0344's new clause is tested for four domains, each with and without `sql`.

### S56-12: what was checked

`sql_fits` is the model's check moved, not copied:
- `rules` now calls it.
- Its only changes are the `field`, `ty`, `rust` and `span` parameters.

**Refused** (trybuild, and checked here):
- an instant on `date` or `time`;
- `Time` on `timetz`;
- `Option<PrimitiveDateTime>` on `date`;
- `i64` on `int4`;
- a list on a scalar and a scalar on an array;
- `text not null`;
- the key on the struct, another key, and `sql` twice;
- `i32` on `numeric(10,2)` (probe).

**Accepted** (probe):
- `Option<Vec<Option<Date>>>` on `date[]`;
- a nested composite on its type's name;
- `Option<PgEnum>` on the enum's name;
- a list domain on its domain;
- `i32` on `numeric(10)`;
- `String` on `varchar(3)`, and `String` on `ltree`.

A too-long `varchar(3)` or `char(3)` value and an out-of-range `int4` are refused by Postgres 18.6 inside a composite, as the notice and choice 19 say.

So `sql_fits` refuses every pairing a model field's `sql` refuses, since it's the same code. But one pairing it accepts is lossy only inside a composite (S56-15). And its messages don't fit a composite (S56-16).

**The README notice** is loud and has every part:
- what it does;
- when it's right;
- what you give up;
- how to proceed;
- a "use this when" line.

It is accurate, except S56-15's "maps to elsewhere in morm" and S56-18's wording.

## Choices 15 to 19

| Choice | Verdict |
|---|---|
| 15 | Sound. |
| 16 | Sound. |
| 17 | Sharing the code is sound. Its claim that "column" "reads fine for an attribute" doesn't hold for the remedies the messages give (S56-16). |
| 18 | Sound. |
| 19 | Sound, and checked on 18.6. |

**The changed IDs and T-0346** say what the code does and nothing more. The exceptions:
- R-1308's "checked as a model field's `sql` is" is true, but that check isn't enough inside a composite (S56-15).
- T-0343's chrono clause says more than its test does (S56-17).

T-0346 matches `tests/ui/fail/pg_composite_sql.rs` and `tests/ui/pass/pg_composite_sql.rs` case for case.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 56 --code crates tests benches fuzz .github` | 1308 requirements, 346 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 0 gaps |
| `budget.py` | 0 over the cap (41-rolling 179,985 of 180,000) |
| `decisions_by_step.py` | 398 Decisions, 0 gaps, no change to the generated file |
| The checkers on the PR merged with `origin/main` `7cb8452` (a local commit only, not pushed) | all 0. `decisions_by_step.md` is regenerated (400 Decisions), as S56-14 says. |
| CI (`ci`) on `f738ee5` | push run 51603941944 green; pull_request run 51603951470 green |
| Merge with `origin/main` `7cb8452` | `git merge-tree` is clean; GitHub `MERGEABLE`/`CLEAN`. Step 29's PR #32 is still open: whichever merges second takes main in (`ci.yml`, `repo_policy.rs`). |
| `cargo test -p morm-tests --test enum_types --features chrono`, locally | 12 passed on 18.6 and on 17.11 |

**The PR body** is accurate, except choice 17's sentence (S56-16).

## Findings

### S56-15 (blocks): `#[pg_composite(sql = "uuid")]` passes on a `u128` field, which a composite writes as decimal text

- **IDs:** R-1308; README "Nothing checks a `PgComposite` field against its attribute unless the field names one"
- **Files:**
  - `crates/morm-macros/src/model_types.rs` `sql_fits`: `Fit::Ok` for `u128` on `uuid`, from R-0203's model rule;
  - `crates/morm/src/pg_types.rs:309` (`text_display!(.., u128, ..)`).
- **Would it make the library behave wrongly, lose data or mislead?** It loses data: a different UUID is stored, with no error. And it misleads: both the check and the notice say the pairing is right.

**What's wrong.** On a model column, `u128` on `uuid` is sent as 16 binary bytes (R-0203), so it's exact. Inside a composite, every field goes as text, and `u128`'s text is its decimal digits. Postgres's `uuid` input takes 32 hex digits with no hyphens:
- a `u128` of exactly 32 decimal digits is stored as the UUID with those digits read as hex;
- every other value fails the write.

The read back fails (`not a u128`), but the stored value has already changed. This is the same shape as S56-2 and S56-12.

`sql_fits` accepts the pairing, since it's the model's rule. The README notice says leaving a field unchecked "is right only when its type is the one its attribute maps to elsewhere in morm", and `u128` maps to `uuid` elsewhere in morm. So a field without `sql` is just as exposed, and the notice tells the user it's fine.

**Evidence (18.6, the probe, a composite `r3uc AS (id uuid)` with `#[pg_composite(sql = "uuid")] id: u128`):**

```
u128 12345678901234567890123456789012 on uuid write: Ok(())
u128 7 on uuid write: Err("db error")
u128 340282366920938463463374607431768211455 on uuid write: Err("db error")
stored (12345678-9012-3456-7890-123456789012): read Err("not a u128")
```

The stored UUID is `0x12345678901234567890123456789012`, not `12345678901234567890123456789012`.

**Recommended fix.**
- Give `sql_fits` a flag for a composite field. With it, refuse `uuid` for every integer type, with a message naming the field: inside a composite an integer is written as decimal text, which `uuid` doesn't read as that number. Point the user to `Uuid` (the `uuid` feature), or to a `numeric` attribute.
- In the README notice, among the unchecked mismatches that store another value, name a `u128` on a `uuid` attribute.
- In "When it's right", say that `uuid` maps to `Uuid` inside a composite.
- Correct R-1308, and add the case to T-0346's trybuild.

Writing `u128` as hyphenated hex when the `sql` says `uuid` would also work. But a field without `sql` would still be wrong, so refusing it, plus the notice, is simpler.

### S56-16 (blocks): the shared `sql_fits` messages give a model's remedies to a composite field

- **IDs:** R-1308 ("each failure a compile error naming the field"); choice 17
- **File:** `crates/morm-macros/src/model_types.rs` `sql_fits` and `carries_check` messages, as `pg_types.rs` `composite` calls them
- **Would it make the library behave wrongly, lose data or mislead?** It misleads, and in one case a user who follows the advice loses data.

**What's wrong.** A model field's `sql` chooses the column morm creates, so the messages' remedies are about choosing a column. A composite field's `sql` only describes an attribute that already exists. Two remedies are wrong there:
- **"Leave `sql` out":** the integer messages (`Rounds`, `Fraction`, `Narrower`, `NotInt`) end with "or leave `sql` out for the smallest column that holds the type". In a composite there's no such column: leaving `sql` out turns the check off, which is exactly what the README notice warns about.
- **"Write a column type the field's type carries":** this is what the carries messages say. In a composite the `sql` must be the attribute's type. Writing another one makes the check pass and the attribute lose data.

The `timetz` message is also off for a composite: "Use a column type morm maps, such as `text`, `varchar(n)` or `numeric(p,s)`" is advice about choosing a column, and doesn't apply to a `time::Time` field on a `timetz` attribute. "Column" for "attribute" would be harmless on its own.

**Evidence.** `#[pg_composite(sql = "numeric(5,-2)")] n: i32` fails with the `Rounds` message, which ends with "or leave `sql` out". With `sql` left out, 18.6 stores the value rounded with no error:

```
CREATE TYPE r3neg AS (n numeric(5,-2));
SELECT ('(123)'::text::r3neg)::text;   -- (100)
```

The probe's `i32` on `numeric(10,2)` gave the `Fraction` message, with the same "leave `sql` out" ending. `tests/ui/fail/pg_composite_sql.stderr` shows the carries messages ("Write a column type the field's type carries") and the `timetz` one.

**Recommended fix.** With S56-15's composite flag, word the remedies for an attribute:
- "attribute" for "column";
- no "leave `sql` out";
- for carries and the integer rules: "the `sql` must be the attribute's type as created: change the field's type to one that carries it";
- for `timetz`: "morm has no Rust type for `timetz`; change the attribute to `time` or `timestamptz`, or the field to `String`".

Correct choice 17's sentence in the PR body, and update the trybuild `.stderr`.

### S56-17 (nit): T-0343's chrono clause says more than its test

- **IDs:** T-0343 ("and chrono's does the same in UTC and `Asia/Kolkata`")
- **File:** `tests/tests/enum_types.rs` `chrono_composite::chronos_times_round_trip_inside_a_composite`
- **Would it make the library behave wrongly, lose data or mislead?** No.

The chrono `NaiveDateTime` on `timestamptz` goes through the same `write_timestamp`, and the `time` crate's test proves the claim. The chrono test also catches S56-10's bug: a Kolkata write with no offset read back shifted. But it only writes and reads in the same session. It doesn't read across zones or check what Postgres holds.

**Fix:** reword the clause to "chrono's round-trips in a session in UTC and in one in `Asia/Kolkata`", or read the chrono rows across the two zones.

### S56-18 (nit): the notice's "How to proceed" states the check backwards

- **IDs:** README notice "How to proceed"
- **Would it make the library behave wrongly, lose data or mislead?** No.

The notice says "a type that can't hold the attribute's values ... is a compile error". The check refuses the other way round: an attribute that can't hold every value of the field's type (`i64` on `int4`), or a type whose `CARRIES` doesn't list the attribute's type (an instant on `date`).

**Fix:** "a type its attribute can't hold, or one whose `SqlType` doesn't carry the attribute's type, or the wrong shape, is a compile error naming the field".

### S56-14 (still open, queued)

On the PR merged with `origin/main` `7cb8452`, `decisions_by_step.py` reports 0 gaps but rewrites `decisions_by_step.md`. Whoever merges second runs it and commits the result.

## What couldn't be run

- PgBouncer wasn't run. The round adds no lookup path.
- Postgres 15 and 16 weren't run locally. CI ran them green at `f738ee5`.
- The probes (`zz_review3_probe*.rs`) were throwaway tests in the worktree, deleted after the run, and never committed.
