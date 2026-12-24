# Step 56, review 2 (a check): PR #33 at `91f723a`

This is review 2 of step 56 (enums, domains and composite types in Rust): PR #33, branch `step-56-enum-types`, head `91f723a`. Under "Review cap" it's a check, not a second deep review. It covers fix round 1 and focused fix 2: the non-merge commits `42a896d` to `47ef8bd` on the branch's first-parent line since review 1's head `5abb9d8`, plus the two merges' resolutions (`9013c2b` and `91f723a`). Changes that merges of main brought in are left out.

**Read on the PR branch:**
- `rules.md`
- `contracts.md`'s `SqlType`, `Column` and `Conn::run` rows
- `steps/56-enum-types.md`
- the code changed in the two rounds

**Read on `origin/main` (`04ad6de`):**
- `plans/reviews/step-56-review-1.md`
- INDEX Decisions from "Step 56 built" to "Step 56's fix 1 questions" (and "Step 56's focused fix 2")
- `plans/briefs/step-56-fix-1.md` and `-fix-2.md`
- the PR body

`plans/models/` wasn't read or run. Settled owner answers aren't re-decided here, and the queued nits S56-6 to S56-9 aren't raised again.

## Summary

**Blocks: 3 (S56-10 to S56-12).**

- **S56-10 loses data (R-1308):** a naive time inside a composite is written with no offset. On a `timestamptz` attribute, Postgres then reads it in the session's `TimeZone`. A `PrimitiveDateTime` or `NaiveDateTime` written in a session that isn't in UTC is stored as a different instant, with no error, and reads back shifted.
- **S56-11 behaves wrongly against its own text (R-1241, T-0344):** R-1241 now says a field of a list domain "has no list cast or list carrier". That holds for a field with no `sql`. With `#[col(sql = "tags")]`, the column's list cast is `tags[]`, beside list carrier `unknown`.
- **S56-12 misleads users (R-1308, README):** the README and the derive docs list the time types a composite field may be. They don't say that nothing checks a field's type against its attribute's. A `Timestamp` field on a `date` attribute, or on a `time` one, loses part of the value when it's written, with no error. The read fails only afterwards.

**Nits: 2 (S56-13, S56-14),** for `plans/backlog.md`.

**Review 1's findings and the owner's four answers:** all fixed as decided, and checked on Postgres 17.11 and 18.6. The exceptions are the three findings above, which are in the new time and list-domain code.

**Is PR #33 ready to merge?** No. S56-10 to S56-12 need a fix round, which is small: about one line of code, one constant and some docs lines, plus tests. Otherwise the PR is clean:
- CI is green on the head, both runs.
- Every checker is clean.
- The PR merges cleanly with `origin/main`.

## Review 1's findings and the owner's answers

| Item | Verdict | Evidence |
|---|---|---|
| S56-1 | Fixed | `Held::failed` and `setup_error` now map through `__private::pg_error`. These are the only statement paths built so far: `Db`, `Tx`, `ExtraConn` and `Groups` are still `unimplemented!`. `pool.rs`'s three remaining `Error::Postgres(Box::new(e))` are morm's own fixed startup statements, which bind no user value. T-0149's and T-0181's writes go through `Conn::run` on a held connection and assert `Error::Validation` (`enum_types.rs:1399`, `:1412`, `:1554`, `:1567`). The `contracts.md` row says what the code does. |
| S56-2 | Fixed | `u8` is out of `TextValue`. A byte list in a composite is a compile error naming the field and `bytea` (trybuild `pg_composite_fields`, CI's trybuild job green). |
| S56-3 | Fixed | `domain_read_as_list` takes the inner type's `READ_AS_LIST`, else its `CAST_LIST`. `domains_over_domains_and_over_citext_read_with_no_lookup` passed on 17.11 and 18.6. |
| S56-4 | Fixed | `#[model]`'s doc block, with step 08's **Groups** paragraph, sits on `pub fn model` (`lib.rs:30-176`). Each derive has its own doc block. |
| S56-5 | Fixed | The README notice's "What you give up" and "How to proceed" now cover serialization, and so do the derive docs. |
| Q1 (a): domains over unmapped bases read as text | Fixed | A domain over `citext` reads as `::text`. An inner type with no text form and no read cast, on a type that isn't a built-in, is a compile error (`pg_domain_unknown_base`). |
| Q2: times inside composites as ISO text | Fixed, except S56-10 and S56-12 | Checked against Postgres 18.6's own text below. |
| Fix 1's Q1 (a): DateStyle | Fixed | The README notice is loud and complete. The error names `DateStyle` (unit test, and T-0343 on Postgres). The notice's claim that writes work in any `DateStyle` holds: under `SQL, DMY`, `German, MDY` and `Postgres, YMD`, 18.6 parsed `10000-01-02 03:04:05+00`, `0044-03-15 BC`, `294276-12-31 23:59:59.999999` and `5874897-12-31` as written. |
| Fix 1's Q2 (a): a domain over a list is a scalar field, a list of one is refused | Fixed, except S56-11 | Details below. |

### Times: what was checked

On 18.6, Postgres prints a `timestamptz` in `Asia/Kolkata` for dates before 1854 with the zone's LMT offset, such as `1800-01-01 05:53:28+05:53:28` and `0044-03-15 17:53:28+05:53:28 BC`. `read_timestamp` takes off an offset of `±HH[:MM[:SS]]` and reads ` BC` after it. The rest of the parser matches what Postgres prints:
- years of five or more digits (`10000-01-01 00:00:00+00`);
- fractions of one to six digits;
- `24:00:00` for `time` only.

Every truncation is an error, never a panic.

`infinity` is `OutOfRange`. The read side never depends on the zone:
- a naive type reads `timestamptz` text as its UTC wall time;
- an instant reads `timestamp` text as UTC.

Both match R-1302. The one zone-dependent case is on the write side (S56-10).

### List domains: what was checked

The domain's constants were worked through for these inner types:
- `Vec<String>`, `Vec<Option<String>>`, `Vec<i32>` and `Vec<OrderState>`;
- `Vec<Email>`, `Vec<PosInt>` and `Vec<Parcel>`;
- another list domain.

Each reads as `text[]`, `int4[]` or uncast. Uncast is right only where Postgres sends the domain's base as a built-in array. So no OID is looked up for any domain or composite.

On 18.6, `text[]` cast to a domain over `email[]` checks each element against `email`'s CHECK. NULL elements, empty lists, a NULL column and the quoting cases round-trip in T-0344. The suite passed on 17.11 and 18.6.

### Choice 13: the refusal in `CAST_LIST`

The question was whether any code path could send that text to Postgres as a cast, or show it as a type name. **No path can, today.** Every reader of `SqlType::CAST_LIST` in `crates/` either guards it or passes it to code that does:
- `Vec<T>`'s and `[T]`'s `SqlType` (`list_cast_of`): their `CAST`, `CARRIER`, `CARRIES` and `READ_AS` all go through it, so any use of a list is a compile error with the message.
- `ListOf::LIST_CAST` gives `""`.
- `DomainList` gives `""` and `unknown`.
- `Option<T>`, `&T`, `OrDefault<T>` and `WriteOnly<T>` pass it through, and the next list reaches a guard.
- `#[model]`'s column with an explicit `sql` builds its list cast from the `sql` text, never from `CAST_LIST` (but see S56-11).
- No error message or metadata prints `CAST_LIST`.

A later step that reads `T::CAST_LIST` directly, without going through `Vec<T>`, would send the message as a cast. Postgres would then refuse it as a syntax error, which is loud, not silent.

**Verdict on the design:** sound for now. It's a value doubling as a signal, though, and `contracts.md`'s `SqlType` doesn't say so (S56-13, nit).

### The other choices and the records

| Choice | Verdict |
|---|---|
| 10 | Sound. |
| 11 | Sound. |
| 12 | Sound for reads. On writes, its "no offset for a naive time" is S56-10. |
| 13 | Sound for now (above). |
| 14 | Sound. |

The records were checked against the code:
- **R-1308, T-0343, T-0344, T-0345** and the changed **R-1241, T-0149, T-0181, T-0301** say what the code does. The exceptions are R-1241's "no list cast" (S56-11) and R-1308's naive-time write form (S56-10).
- **`contracts.md`'s `Conn::run` row** says only what later `run` implementations must do.
- **Step 41:** at 179,985 of 180,000, under the cap.

**The pool-size test fix (`max(4)`)** hides no budget bug. `pool.rs` `fit` gives the first default pool the whole per-process budget and lets one later pool keep 1 connection over it. A third is refused with `Error::Config`, which is owner decision step 11's question 1. Three tests that each opened a default pool hit exactly that designed refusal. A smaller `max` is the documented way to proceed.

**Regressions:** none found. The merges' resolutions keep both sides.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 56 --code crates tests benches fuzz .github` | 1308 requirements, 345 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 0 gaps |
| `budget.py` | 0 over the cap (41-rolling 179,985) |
| `decisions_by_step.py` | 392 Decisions, 0 gaps |
| The checkers on the PR merged with `origin/main` `04ad6de` (a local tree only) | all 0. `decisions_by_step.md` is regenerated, see S56-14 |
| CI (`ci`) on `91f723a` | push run 51597996518 green; pull_request run 51598003492 green |
| Merge with `origin/main` | `git merge-tree` is clean; GitHub `MERGEABLE`/`CLEAN`. Step 29's PR #32 still hasn't merged: whichever merges second takes main in, as the brief says. |
| `cargo test -p morm-tests --test enum_types --features chrono`, locally | 11 passed on 18.6 and on 17.11 |

**The PR body** is accurate, except choice 13's sentence "A field of such a domain gets the list cast `""` and carrier `unknown`, as a list field does". That is true only without `sql` (S56-11).

## Findings

### S56-10 (blocks): a naive time inside a composite is written in the session's zone on a `timestamptz` attribute

- **IDs:** R-1308, T-0343 (and R-1207's "No answer depends on the session's `TimeZone`")
- **File:** `crates/morm/src/text_time.rs`: `write_timestamp(.., zone: false)` from `PrimitiveDateTime`'s and `NaiveDateTime`'s `write_text`
- **Would it make the library behave wrongly, lose data or mislead?** It loses data: a different instant is stored, with no error.

**What's wrong.** A naive time is written as `2024-01-02 03:04:05`, with no offset, as R-1308 says. A composite's attributes aren't checked against its fields, and R-1207 lets a naive time sit on `timestamptz`. On that attribute, Postgres reads text with no offset in the session's `TimeZone`. morm opens sessions in UTC (R-0670), but a session can be moved: the README's `DateStyle` notice itself names "a `SET` on a held connection", and T-0343 reads in an `Asia/Kolkata` session. Reads are zone-free; this write isn't.

**Evidence (18.6):**

```
CREATE TYPE c AS (a timestamptz, b timestamp);
SET TimeZone='Asia/Kolkata';
INSERT INTO t VALUES ('("2024-01-02 03:04:05","2024-01-02 03:04:05+00")'::text::c);
SET TimeZone='UTC';
SELECT x::text FROM t;   -- ("2024-01-01 21:34:05+00","2024-01-02 03:04:05")
```

The naive value comes back as `2024-01-01 21:34:05`, 5 h 30 earlier. The same query shows the fix is safe on a `timestamp` attribute: `timestamp` input ignores an offset. `'2024-01-02 03:04:05+05:30'::timestamp` is `2024-01-02 03:04:05`, and `+00 BC` is kept as `BC`.

**Recommended fix.**
- Write a naive time with `+00` too, as an instant is written, so a `timestamptz` attribute reads it as that wall time in UTC (R-1207) in any zone. A `timestamp` attribute is unchanged.
- Correct R-1308's "a naive time with no offset" in the step file and `manifest.json`.
- Add to T-0343: a write in a session not in UTC, of a naive type on a `timestamptz` attribute, reading back the same value.

### S56-11 (blocks): a list-domain field with an explicit `sql` has list cast `"<domain>"[]`

- **IDs:** R-1241 ("a field of such a domain, like a list field, has no list cast or list carrier"), T-0344
- **File:** `crates/morm-macros/src/model_core.rs` `column_value`, the explicit-`sql` branch: `LIST_CAST = if #probe::IS_LIST { "" } else { #list_cast }`
- **Would it make the library behave wrongly, lose data or mislead?** It behaves wrongly against its own requirement. Nothing renders a list cast yet. But `contracts.md` says `.any` and `sql!`'s `[]` refuse a column whose list cast is `""`. A later step that keys that refusal on `""` would let this column through, and bind `ANY($1::tags[])` declared as `unknown`.

**What's wrong.**
- Without `sql`, the column takes `ListOf::LIST_CAST`, which checks `list_refused`, so it's `""`.
- With `sql`, it checks only `Probe::IS_LIST`, which is false for a domain. So the list cast is `{sql}[]`, while the list carrier is `unknown`.

A `PgDomain` field may take `sql` naming its own domain (R-1233).

**Evidence.** A local test, not committed, for `struct Tags(pub Vec<String>)` in a model with `plain: Tags` and `#[col(sql = "tags")] named: Tags` printed:

```
plain cast="tags" cast_list="" list_carrier=unknown
named cast=tags cast_list="tags[]" list_carrier=unknown
any clause named cast="tags[]" carrier=unknown any=true
```

T-0344's test says "like a list field's, has no list of its own", but asserts only `cast` and `carrier`.

**Recommended fix.**
- In the explicit-`sql` branch, make the list cast `""` when `list_refused(<T>::CAST_LIST)`, as `ListOf` does.
- Assert `cast_list() == ""` and `list_carrier() == unknown` in T-0344, with and without `sql`.
- Correct choice 13's sentence in the PR body.

### S56-12 (blocks): nothing says a composite field's type isn't checked against its attribute, and a time field on a narrower attribute loses part of the value

- **IDs:** R-1308; README "Enums, domains and composites"; `PgComposite`'s derive docs
- **Would it make the library behave wrongly, lose data or mislead?** It misleads users. Their data is lost with no error on the write. The read fails, but only after the value is gone, the same shape as S56-2.

**What's wrong.** Fix 1 added time types to a composite, and morm never reads a composite's attribute types (no OID lookup, by design). So a field's Rust type is never compared with its attribute. The README says which types a field "may be", but not that the user must match each to its attribute, or what a mismatch costs. For the new time types, Postgres's text input narrows with no error.

**Evidence (18.6):**

```
CREATE TYPE cd AS (d date, t time, tz timetz);
SELECT ('("2024-01-02 03:04:05.5+00","2024-01-02 03:04:05+00","03:04:05")'::text::cd)::text;
-- (2024-01-02,03:04:05,03:04:05+06)
```

- An instant written to a `date` attribute keeps only the date, and to a `time` attribute only the time of day.
- A `Time` on `timetz` takes the session's offset.
- The read back of each fails loudly (`read_timestamp("2024-01-02")` and `read_time("03:04:05+06")` are errors), but the stored value has already changed.

**Recommended fix.**
- Make it a docs fix, since morm can't see the attributes. In the README's composite line and `PgComposite`'s docs, and in R-1308, say:
  - nothing checks a field's type against its attribute, so give each field the type its attribute maps to elsewhere in morm (`timestamptz` → an instant, `timestamp` → a naive time, `date` → a date, `time` → a time; `timetz` has none);
  - a time field on a narrower attribute loses the rest of the value when written.
- If the owner would rather close it in code, that's a design question: for example, an optional `#[pg_composite(sql = "..")]` per field, checked as a column's `sql` is. Recommendation: the docs now, and the question to the owner.

### S56-13 (nit): `contracts.md`'s `SqlType` doesn't say `CAST_LIST` may hold a refusal

- **IDs:** choice 13; `contracts.md` `SqlType`
- **Would it make the library behave wrongly, lose data or mislead?** No, and nothing does today (above).

A later step that reads `T::CAST_LIST` itself would send the message as a cast and fail loudly.

**Fix:** when step 41's budget has room, add to the `SqlType` comment that a `CAST_LIST` starting with a backtick is a refusal message, which generic code reads through `Vec<T>`'s constants, or `__private::list_refused`. Or move the signal to its own hidden constant.

### S56-14 (nit): `decisions_by_step.md` needs regenerating when PR #33 merges

- **File:** `plans/plan-approved/tools/decisions_by_step.md`

On the PR merged with `origin/main` `04ad6de`, `decisions_by_step.py` reports 0 gaps but rewrites the generated file. The reason is that main's "Step 56's focused fix 2" entry names R-1308, T-0344 and T-0345, which exist only on the branch. No CI check reads the file.

**Fix:** the merge (or whoever takes main in second, with PR #32) runs `decisions_by_step.py` and commits the result, as fix 2's merge did.

## What couldn't be run

- PgBouncer wasn't run. The no-lookup claims rest on the column types Postgres reports (all OIDs under 16384), not on a pooler run.
- Postgres 15 and 16 weren't run locally. CI ran them green at `91f723a`.
