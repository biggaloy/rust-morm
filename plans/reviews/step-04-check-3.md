# Step 04, focused check 3 (fix round 6)

PR #8, branch `step-04-model-core`, head `a65e154`. This is a focused check, not a full review. Scope: the lines `git diff 8b28c80 origin/step-04-model-core` touched (commits `5c16d77`, `757a116` and `a65e154`).

I read `reviews/step-04-check-2.md` (S4-25), INDEX Decisions "Step 04's S4-25" and "Step 04's fix round 6 landed" on origin/main, and PR #8's "Fix round 6" section. I didn't read or run `plans/models/`. Grades follow "Review process" in `coordinator-briefs.md`.

## Verdict

S4-25 (a) is built as decided, read literally:

- On a field that doesn't hold the literal, the float rounding check now reads the type's rounding from `<T as SqlType>::CAST`.
- Where the field holds the literal, it still reads `DefaultLiteral::ROUNDS`, so that path is unchanged.
- A user type with its own `SqlType` and no `DefaultLiteral` now compiles on a float column as an `Option` with `not_null` and as `db_set`.
- S4-22's refusals still hold for morm's own types.
- On Postgres 18.6 and 17.11, every case that now compiles fills a value that equals the literal as the field's type rounds it. Every case that's refused would differ, or Postgres refuses it at insert.

The touched lines are true against the text around them, with one exception: the list of `CAST` spellings `cast_rounds` reads. Choice 52 matches `float4`, `real`, `float8` and `double precision` exactly. It says any other `CAST`, `float` and a schema-qualified name among them, "doesn't round, so the check passes". But Postgres reads `float`, `float(24)`, `FLOAT4` and `pg_catalog.float4` as `double precision` or `real`. So a user type that spells its `CAST` one of those ways skips the check that R-0775 says applies on any field. That's S4-27.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-27 | blocks (harmless) | R-0775; choice 52 | `cast_rounds` reads only four exact spellings. A user type whose `CAST` is `float`, `float(24)`, `FLOAT4` or `pg_catalog.float4` rounds like a float but skips the check, on a field that doesn't hold the literal. Choice 52 cites choice 48 as precedent, but there an unread spelling is refused, and here it passes |

- **Would anything make the library behave wrongly, lose data or mislead a user?** No.
  - S4-27 affects only fields that don't hold the literal: `Option`, `db_set` and `OrDefault`.
  - On those fields, `Default` and `new` hold nothing that could disagree with the column. The column fills the value, and a read gives back what Postgres stored.
  - This is the same reason check-1 graded S4-22 itself, the check missing on every such field, as harmless.
- **Is PR #8 ready to merge?** Yes, nothing holds it up under "Review cap". This is past review 3, and S4-27 isn't the kind that point 5 keeps from the backlog, so under point 4 it goes to `plans/backlog.md`. A fix now is also small; the fix section below gives it.

## S4-25 (a)

| Item | As decided | Where |
|---|---|---|
| A user type with its own `SqlType` compiles where the field doesn't hold the literal | Built | `literal_check` emits `cast_rounds_as_column(<T as SqlType>::CAST, ..)` when `!fills(col)`, and `rounds_as_column::<T>` otherwise. `T` is `held_ty`, so for `Option<Meters>` it's `<Option<Meters> as Wrapper>::Inner`, which is `Meters`. `ui/pass/literal_defaults_postgres_keeps.rs` compiles the review's three fields, and `Track::new` holds `None`, `None` and `Meters(0.0)` |
| The rounding comes from `CAST` | Built | `cast_rounds` maps `float4` and `real` to `ToF32`, `float8` and `double precision` to `ToF64`, and anything else to `Never`. `rounds_alike` is the old comparison, unchanged. The unit test `a_field_that_doesnt_hold_the_literal_rounds_as_its_cast` and the macro test's `by_cast` assertions cover it. The macro test also checks that no `rounds_as_column` and no `DefaultLiteral` are emitted on these fields |
| S4-22's refusals hold for morm's own types | Yes | `ui/fail/model_f32_default_on_double_precision.rs` and `model_float_default_past_its_range.rs` match their `.stderr`, unchanged. On these fields the refusals now go through `CAST`: `Float4` is `float4` and `Float8` is `float8`. R-0186 and R-1298 give `f32` and `f64` the same casts at step 05, and `model_tests.rs` already does for `f64`. The early `past_real` panic only changed layout |
| Choice 50 corrected in place | Yes | The PR body's choice 50 now says both sources and carries an "(Corrected in fix round 6, S4-25 ...)" note, as "Review process" point 2 asks |

**Probes.** I used a scratch crate, built from an export of `a65e154`, with user float types whose `CAST` is each spelling below. I compiled one model per case:

| Case | Field | Column, default | Result |
|---|---|---|---|
| p1 | `Option<Meters>` (`float8`), `not_null` | `double precision`, `0.1` | compiles |
| p2 | `Option<Meters>`, `not_null` | `real`, `0.5` | compiles |
| p3 | `Meters`, `db_set` | `real`, `0.5` | compiles |
| p4 | `Option<Meters>`, `not_null` | `double precision`, `1e39` | compiles |
| p5 | `Option<Narrow>` (`float4`), `not_null` | `real`, `0.1` | compiles |
| p6 | `Option<RealSpelt>` (`real`), `not_null` | `real`, `0.1` | compiles |
| p7 | `DoubleSpelt` (`double precision`), `db_set` | `double precision`, `0.1` | compiles |
| p8 | `Option<Meters>`, nullable | `float8`, `0.1` | compiles |
| p9 | `Option<Narrow>`, `not_null` | `double precision`, `16777216` | compiles |
| p10 | `Narrow`, `db_set` | `float(24)`, `0.1` | compiles |
| f1 | `Option<Meters>`, `not_null` | `real`, `0.1` | refused: rounds to the other float |
| f2 | `Option<Narrow>`, `not_null` | `double precision`, `0.1` | refused: rounds to the other float |
| f3 | `Narrow`, `db_set` | `double precision`, `1e39` | refused: past `f32`'s range |
| f4 | `Option<Meters>`, `not_null` | `real`, `1e39` | refused: past `real`'s range |
| f5 | `Option<Float4>` (morm-tests), `not_null` | `double precision`, `0.1` | refused: rounds to the other float |
| f6 | `Float8` (morm-tests), `db_set` | `real`, `0.1` | refused: rounds to the other float |
| f7 | `Option<RealSpelt>`, `not_null` | `double precision`, `0.1` | refused: rounds to the other float |
| f8 | `DoubleSpelt`, `db_set` | `float4`, `0.1` | refused: rounds to the other float |
| f9 | `Option<Narrow>`, `not_null` | `double precision`, `16777217` | refused: rounds to the other float |
| f10 | `Option<Float8>`, nullable | `real`, `1e-50` | refused: past `real`'s range |
| n1 | `Option<FloatSpelt>` (`float`, an `f64`), `not_null` | `real`, `0.1` | **compiles** (S4-27) |
| n2 | `Option<UpperSpelt>` (`FLOAT4`, an `f32`), `not_null` | `double precision`, `0.1` | **compiles** (S4-27) |
| n3 | `Option<QualSpelt>` (`pg_catalog.float4`), `not_null` | `double precision`, `0.1` | **compiles** (S4-27) |
| n4 | `Option<Float24Spelt>` (`float(24)`), `not_null` | `double precision`, `0.1` | **compiles** (S4-27) |

**On real servers.** For Postgres 18.6 and 17.11, I made one column per case with its `sql` and default and inserted a row with every default. Each column's stored value was read through the field type's `CAST` and compared with the literal rounded as that `CAST` rounds it:

- **The ten cases that compile (p1 to p10):** they agree on both servers.
- **f1, f2 and f6 to f9:** they disagree on both servers. That's why they're refused.
- **f4 and f10:** Postgres refuses the insert with "out of range for type real".
- **f3:** `1e39` is a valid `double precision`, but not an `f32`.
- **n1 to n4:** they disagree exactly as f1 and f2 do.
  - `pg_typeof` gives `double precision` for `0.1::float`.
  - It gives `real` for `0.1::FLOAT4`, `0.1::pg_catalog.float4` and `0.1::float(24)`.

Where the field holds the literal, every path is unchanged, so check-2's 26-column comparison still stands for those.

## The touched lines

- **`model_core.rs`:**
  - The S4-22 comment's new sentence, "There, the field's type rounds as its `SqlType::CAST` says", refers to fields where the range check doesn't run, and that's true.
  - The S4-25 comment before `agrees` is true.
  - The rest is layout.
- **`model_support.rs`:**
  - The docs of `rounds_as_column`, `cast_rounds_as_column` and `rounds_alike` are true.
  - `cast_rounds`'s doc says any type other than the four spellings rounds "not at all". That's true of the function, but not of the types `float`, `float(p)` and the other spellings. See S4-27.
  - `same_text` is a correct const byte comparison.
- **`lib.rs`:** `cast_rounds_as_column` is re-exported under the hidden `__private` only, so nothing public changes.
- **`tests.rs`:** the new assertions match the emitted tokens, and 41 passed.
- **The pass case:** its header comment is true. The model carries `#![deny(warnings, missing_docs)]` and compiles.
- **The PR body:**
  - The fix round 6 section matches the diff.
  - It says no plan text changed and there are no new IDs. That's true: R-0775 already says "that the field's type rounds to the other float".
  - Choice 50's correction is accurate.
  - Choice 52 is S4-27.

**Choice 52 is sound in part.**

- Exact matching is what choice 48 does for `keeps_text`, and reading `real` and `double precision` as well only refuses more.
- But the precedent fails in one direction:
  - In `keeps_text`, a spelling it doesn't read is refused, so the check fails closed.
  - In `cast_rounds`, a spelling it doesn't read passes, so the check fails open.
- Its "`float` ... doesn't round" is wrong about Postgres, where `float` is `double precision`.

## Checks

| Check | Result |
|---|---|
| CI on `a65e154` | Green: push runs 49756754708 and 49756766419, and pull-request run 49756768843, 18 of 18 jobs each |
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `budget.py` | 60 steps, 0 over the cap. Step 14 is at 178,554 on this branch, which doesn't carry PR #9's narrowed Reads |
| `check_step_refs.py` | 60 steps, 214 pairs, 0 gaps |
| Local runs on `a65e154`, rustc 1.99.1 | `cargo test -p morm-macros`: 41 passed. `-p morm --lib`: 27 passed. trybuild: every case this round touched matches. The same three unrelated cases as in check-2 differ from my `rust-src` |

## Findings

### S4-27 (blocks, harmless): `cast_rounds` reads only four exact spellings

- **IDs:** R-0775; choice 52.
- **File:** `crates/morm/src/model_support.rs`, `cast_rounds`.
- **What's wrong:**
  - R-0775 refuses, on any field, "a number on a `real` or `double precision` column that the field's type rounds to the other float". It also says "every spelling Postgres takes for these types counts". That clause is written about the column, and the macro's `stores` reads every column spelling.
  - A user's `SqlType::CAST` is any cast Postgres takes, and contracts.md doesn't ask for one spelling. `cast_rounds` matches only `float4`, `real`, `float8` and `double precision`, byte for byte.
  - So a type whose `CAST` is `float`, `float(p)`, `FLOAT4`, `pg_catalog.float4`, `"float4"` or `real ` gets `Rounds::Never`, and the check passes. Yet Postgres rounds through that cast to `f64` or `f32`.
  - Choice 52 names `float` and schema-qualified names as passing, and calls that sound "as choice 48 matches `keeps_text`". But `keeps_text` fails closed on a spelling it doesn't read, and this fails open.
- **Evidence:**
  - Probes n1 to n4 compile at `a65e154`. They're the same models as f1 and f2, which are refused, apart from the `CAST` spelling.
  - On Postgres 18.6 and 17.11, `pg_typeof` reads `0.1::float` as `double precision`, and `0.1::FLOAT4`, `0.1::pg_catalog.float4` and `0.1::float(24)` as `real`.
  - On both servers, these columns' stored values disagree with the literal as the cast rounds it, exactly as f1's and f2's do.
- **Would it make the library behave wrongly, lose data or mislead a user?** No.
  - It's reachable only where the field doesn't hold the literal. There the column fills the value, and the model never holds a different one.
  - The user is told nothing false about any value. The only effect is a missing compile error on a model whose default the database supplies anyway.
- **Fix:** have `cast_rounds` read the spellings that the macro's `stores` reads for a column, as a `const fn`. The `float(p)` rule is R-1212's.

  | `CAST` spelling | Rounds to |
  |---|---|
  | `float4`, `real`, `float(1)` to `float(24)` | `f32` |
  | `float8`, `double precision`, bare `float`, `float(25)` to `float(53)` | `f64` |

  - Compare ASCII without case.
  - Allow an optional `pg_catalog.`, quoted or not.
  - Trim surrounding whitespace.
  - Add n1 to n4 to the unit test and to `ui/fail/model_f32_default_on_double_precision.rs`, and correct choice 52 in place.
  - The other way: keep the exact match. Then choice 52 and `cast_rounds`'s doc should say these spellings skip the check and why that's harmless, and the user-type docs (step 13) should say to write `CAST` as `float4` or `float8`.

## Cleanup

- **My scratch:** in this worktree's `.claude/scratch/`. It held an export of `a65e154`, the probe crate, the scripts, the logs and the target directory. I removed it all after this file was pushed.
- **The servers:** throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`) ran under `~/.claude/scratch/s04c3`, because the worktree path is too long for a Unix socket. Each was stopped and its data removed in the same script.
