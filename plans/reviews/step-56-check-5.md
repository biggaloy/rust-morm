# Step 56, focused check 5 (fix 4): PR #33 at `4e62008`

This is the focused check of step 56's fix 4 on PR #33, branch `step-56-enum-types`, head `4e62008`. Scope: `git diff f738ee5 origin/step-56-enum-types`, the fix's own commits `934ac1c`, `ae669f3` and `dda1d9e`. What the merge of main (`4e62008`) brought in is left out.

**Read on `origin/main` (`7a2a0c0`):**
- `plans/reviews/step-56-review-3.md`
- INDEX Decisions "Step 56's review 3" and "Step 56's review 3 choice"
- `plans/briefs/step-56-fix-4.md`
- `plans/coordinator-briefs.md`'s common rules and "Review cap"

**Read on the PR branch:**
- R-1308, T-0343 and T-0346, in `steps/56-enum-types.md` and `manifest.json`
- the changed code: `model_types.rs` (`sql_fits`, `carries_check`), `pg_types.rs` `composite`, `infer.rs` `int_on_uuid`
- the derive docs in `morm-macros/src/lib.rs`, the README notice and bullet
- trybuild `pg_composite_sql` (pass, fail, `.stderr`)
- the PR body's "Fix 4 (review 3)" section (choices 20 to 23) and corrected choice 17

`plans/models/` wasn't read or run. Settled owner answers aren't re-decided here. The queued nits (S56-6 to S56-9, S56-13, S56-14) aren't raised again.

## Summary

**Blocks: 0.**

**Nits: 1 (S56-19),** for `plans/backlog.md`.

- **S56-15 is fixed.** Every pairing tried whose text form Postgres reads as another value is refused in a composite: 22 such pairings, through `Option`, lists, type aliases and every spelling of the type. Every pairing that's valid still compiles and stores exactly what a column of the attribute's type stores: 182 comparisons, bit for bit, on 18.6 and on 17.11. A model's behaviour is unchanged.
- **S56-16 is fixed.** No composite message says to leave `sql` out or to write another `sql`. Each one tells a fix that keeps the check on: change the field's type, or change the attribute.
- **S56-17 and S56-18 are fixed.** T-0343's chrono clause and the README's "How to proceed" now say what the test and the code do.
- **Choice 22 is acceptable** under the owner's S56-12 choice (see below).

**Is PR #33 ready to merge?** Yes:
- CI is green on `4e62008`, both runs.
- Every checker is clean, on the head and on the head merged with `origin/main`.
- The PR merges cleanly.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 56 --code crates tests benches fuzz .github` | 1308 requirements, 346 test obligations, 0 problems. The same on the head merged with `origin/main` `09dbdb4` (a local merge, not pushed). |
| `check_coverage.py` (plain) | 0 problems, on both trees |
| `check_step_refs.py` | 0 gaps, on both trees |
| `budget.py` | 0 over the cap, on both trees |
| `decisions_by_step.py` | 404 Decisions, 0 gaps, no change on the head. Merged: 408 Decisions, 0 gaps, and the generated file is rewritten, which is S56-14 as queued. |
| CI (`ci`) on `4e62008` | push run 51612144912 green; pull_request run 51612153188 green |
| Merge with `origin/main` `09dbdb4` | `git merge-tree` is clean; GitHub reports `MERGEABLE`/`CLEAN`. Step 29's PR #32 is still open (head `bcd7b2c`), so whichever merges second takes main in. |
| `cargo test -p morm-tests --features chrono --test enum_types`, locally | 12 passed on 18.6 and on 17.11 |
| `cargo test -p morm-tests --features ui --test ui`, locally | `pg_composite_sql` pass and fail are both ok, with 120 of 125 cases ok. Five cases fail locally: `model_long_and_colliding_names`, `no_list_of_lists`, `option_fits_only_an_option_field`, `pg_domain_over_a_list` and `retry_needs_a_clone_closure`. They differ only in the `$RUST/core/src/panic.rs` source lines this machine prints. Fix 4 didn't touch them, and CI's MSRV trybuild job passes them. |

## S56-15: what was checked

### Refused

A throwaway trybuild case, not committed, had 53 fields, each with an `sql`. Each of these is a compile error naming the field:

- **An integer on `uuid`:**
  - `u128` on `uuid`, `UUID` and `pg_catalog.uuid`;
  - `i32` on `uuid`;
  - `Option<u128>`, and a type alias of `u128`;
  - `Vec<i64>` on `uuid[]`, and `Vec<u128>` on `_uuid` and on `uuid array`.
- **An `f32` on `float8`:**
  - `f32` on `float8`, `double precision`, `float(53)`, `float` and `pg_catalog.float8`;
  - `Option<f32>`, and a type alias of `f32`;
  - `Vec<Option<f32>>` on `float8[]`, `Option<Vec<f32>>` on `double precision[]`, and `Vec<f32>` on `_float8`.
- **Other types on `uuid`:** `bool`, `Decimal`, `Numeric`, `String` and `Box<str>` (their `CARRIES` doesn't list it).
- **On `inet`:** `String` and `Uuid`. On `cidr` and `macaddr`: `String`.
- **On `money`:** `String`, `Decimal` and `i64`.
- **On `bit(3)`:** `bool`.
- **The refused built-ins:** `String` on `interval`, `timetz`, `"char"` and `name`.
- **Also:** `Uuid` on `text`; `f64` on `float4`, `real` and `numeric`; `i32` on `bool`; `bool` on `int4`; `String` on `bytea` and on `date`; `i64` on `oid`; `u64` on `int8`; `Decimal` on `numeric(40,0)`; `Numeric` on `float8`; `f64` on `int8`.

Four `String` fields compile: on `bit`, `varbit`, `xml` and `macaddr`. They're not a composite-only loss:
- morm treats `bit`, `varbit` and `xml` as types it doesn't know, and a type with a text form sits on those as it does on a model's column.
- `macaddr` behaves the same way here.
- The text is Postgres's own input, the same as a column's.
- A composite is stricter here: a too-long value errors rather than being cut by an explicit cast.

### Accepted

A second throwaway pass case compiled with `#![deny(warnings)]`:
- `f32` on `float4`, `real`, `float(24)` and `float4[]`;
- `f64` on `float8`, `double precision`, `float(53)` and `float8[]`;
- `u128` on `numeric` and `numeric[]`, `i128` on `numeric(39)`, `i8` on `int2`, `u32` on `int8` and `u16` on `int4`;
- `Uuid` on `uuid` and `uuid[]`;
- `String` and `Box<str>` on `text`, `varchar(3)`, `char(3)`, `json`, `jsonb` and `ltree`;
- `bool` on `boolean`;
- `Decimal` on `numeric(10,2)`, and `Numeric` on `numeric` and `numeric(5,-2)`.

### Runtime

A throwaway integration test, not committed, used a composite of 13 attributes, every one with an `sql`:
- `float4`, `float8`, `int2`, `int8`;
- `numeric` (a `u128`), `numeric` (an `i128`), `bool`, `text`;
- `numeric` (a `Decimal`), `numeric` (a `Numeric`), `uuid`;
- `float4[]` with NULLs, and `float8[]`.

It wrote 14 rows through morm. The values included:
- every float extreme: max, min, the smallest normal, the smallest subnormal (`1e-45`, `5e-324`), `-0`, `NaN`, `±Infinity`, `0.1`, `0.30000000000000004` and `2^53+1`;
- every integer's min and max, and `u128::MAX`;
- text with quotes, backslashes, commas, parentheses, braces, `NULL`, an empty string, tabs, newlines and non-ASCII;
- `Decimal`'s max, min and 28-place values;
- `Numeric`'s `NaN`, `±Infinity`, `0.000`, a 39-digit value and a 38-place value.

Each attribute was compared with the same value sent in binary, as a column of that type stores it. Floats were compared by `float4send`/`float8send` bytes, and numerics as text. Each row was also read back through `PgComposite`'s decoder.

**Results, the same on 18.6 and 17.11:**
- 182 of 182 comparisons matched.
- All 14 rows read back as written.

So choice 21 holds for every type tried: apart from `uuid` and `float8`, each attribute reads the text of each type that carries it as the value a column stores.

**In SQL on both servers:**
- `'(12345678901234567890123456789012)'::text::fu` (an attribute `u uuid`) stores `12345678-9012-3456-7890-123456789012`.
- `'(0.1,0.1)'` on `(r real, d float8)` stores `0.1` in `d`, where `0.1::float4::float8` is `0.10000000149011612`. That's the case choice 20 refuses.

### A model's behaviour

`rules` passes `false`. Under it:
- `model_messages` is the old message array unchanged.
- `carries_check`'s model branches are unchanged.
- The `Decimal` message's inserted text is `""`.

So a model field's code and messages are what they were. Every model trybuild case and `.stderr` passes, locally (apart from the five `$RUST` lines above) and in CI.

### The texts

R-1308, the README notice and bullet, and the derive's docs all name:
- both refusals;
- the unchecked cases they stand for;
- which type each attribute maps to inside a composite.

`manifest.json`'s `text` and `block` for R-1308, T-0343 and T-0346 match the step file.

## Choice 22: a domain over such a base

The owner's S56-12 choice was docs, plus an optional per-field `sql` checked at compile time as a model field's is. A `PgDomain` field's `sql` can only name its domain, which it carries. A model's check doesn't see a domain's base type either: nothing in morm can, without a type lookup.

So leaving the base unchecked, and saying so loudly, is within that choice. Choice 22 does both:
- the README notice says "nothing checks a domain's base type, with `sql` or without", and names a domain over `uuid` or `double precision`;
- the derive's docs say it;
- R-1308 says it.

Verified on 18.6 and 17.11: a composite of `(u duuid, d dfl8)`, with domains over `uuid` and `float8`, stores `'(12345678901234567890123456789012,0.1)'` as `12345678-9012-3456-7890-123456789012` and `0.1`, as the notice says.

## S56-16: what was checked

Every composite message was read in the code and in the output of the 53-field case:
- None contains "leave".
- None tells the user to write another `sql`.
- Each one starts its remedy from "The `sql` must be the attribute's type as created", or, for a refused built-in, from "Change the attribute".

| Message | Remedy |
|---|---|
| `Rounds` (`numeric(5,-2)`) | change the attribute |
| `Fraction` | `Decimal`/`Numeric`, or change the attribute |
| `Narrower` | change the field's type, or widen the attribute |
| `NotInt` | change the field's type, or the attribute |
| uuid | `Uuid`, or a `numeric` attribute |
| f32 on float8 | `f64`, or a `float4` attribute |
| carries, and unknown types | change the field's type |
| refused built-ins | change the attribute (`time`/`timestamptz` for `timetz`) |
| `Decimal` precision | `Numeric`, or change the attribute |
| shape | make the field a `Vec`, or a single value, or change the attribute |
| not one type | "Write the attribute's type alone, as it was created" |

Choice 17's sentence is corrected in the PR body. Choice 23 holds: the same check refuses `String` on `timetz` (field `zh_str` above).

## S56-17, S56-18

- **S56-17:** T-0343 now says "chrono's round-trips in a session in UTC and in one in `Asia/Kolkata`". That's what `chronos_times_round_trip_inside_a_composite` does: it writes and reads in the same session, in each zone.
- **S56-18:** "How to proceed" now lists what's refused the right way round:
  - a type its attribute can't hold whole (`i64` on `int4`);
  - a type whose `SqlType` doesn't carry the attribute's type (an instant on `date`);
  - a type whose text form the attribute reads as another value;
  - the wrong shape.

  It matches the code and the trybuild case. Its new last sentence says an `sql` other than the attribute's own type passes while data is still lost. That's true: for example, `sql = "timestamptz"` written for a `date` attribute.

## Findings

### S56-19 (nit): the composite `uuid` message repeats the type, and calls an array a `uuid`

- **IDs:** R-1308 (the messages)
- **File:** `crates/morm-macros/src/model_types.rs` `sql_fits`, the composite `uuid` message
- **Would it make the library behave wrongly, lose data or mislead a user?** No. The remedy is right, and the error names the field.

**What's wrong.** The message reads "but its `sql` is `uuid`, a `uuid`: ...". On a list it reads "its `sql` is `uuid[]`, a `uuid`", and "its `sql` is `_uuid`, a `uuid`", where the attribute is an array of `uuid`. This is in `tests/ui/fail/pg_composite_sql.stderr` lines 67 and 73 (`id` and `ids`).

**Fix:** drop ", a `uuid`", or say "a `uuid` or an array of one". Then update the `.stderr`.

## What couldn't be run

- PgBouncer wasn't run. Fix 4 adds no lookup or run-time path: the only new run-time item is `int_on_uuid`, a `const fn` used at compile time.
- Postgres 15 and 16 weren't run locally. CI ran them green on `4e62008`.
- The probes were throwaway files in the worktree. They were deleted after the run and never committed.
