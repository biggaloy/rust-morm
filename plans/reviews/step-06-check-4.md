# Step 06, focused check 4 (fix 3): PR #17 at `95cd43f`

This is a focused check of step 06's fix 3 on PR #17 (branch `step-06-bases-indexes`, head `95cd43f`), under "Review cap": only what fix 3 changed, `git diff 738a059 origin/step-06-bases-indexes`. That diff touches:

- `int_range_check` in `model_core.rs`;
- `probe` made `pub(crate)` in `model_types.rs`;
- `int_default_fits` and its unit test in `model_support.rs`, and its re-export in `lib.rs`;
- R-0367's new sentence, and its `manifest.json` text;
- two trybuild cases.

I read `plans/reviews/step-06-review-3.md`, INDEX Decisions "Step 06's review 3 choice" and `plans/briefs/step-06-fix-3.md` on origin/main. On the branch I read R-0367 and the PR body's "Fix 3" section. I didn't read `plans/models/`.

The probes ran against throwaway Postgres 18.6 and 17.11 servers, and against probe test files compiled inside the PR's `morm-tests` crate. For the SQL probes I wrote `CREATE TABLE`s with morm's range CHECKs as `model_types_tests.rs` gives them. Nothing was committed to the PR branch. The servers, probe files and build folder were in the worktree's scratch folder, and all of it has been deleted.

## Verdict

One finding blocks: S6-17. Postgres 16 and later read four more spellings as integer literals: `0x186A0`, `0o303240`, `0b11000011010100000` and `100_000`. On an `Option` or `db_set` field, morm takes each of these as a non-literal default, so it skips the new range check. The default compiles and the first insert that uses it fails. R-0367's new sentence says the check covers "any form Postgres reads as an integer". Fixing this needs a design choice, so it goes to the owner with options below.

Otherwise fix 3 is built as decided:

- Every decimal integer form is checked on both servers: plain, signed, exponent and huge.
- Each type's bounds compile, `i8` to `u128` and `NonZero*`.
- Choices 27 to 29 are sound.

There is one nit, S6-18.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-17 | blocks | R-0367; `model_core.rs` (`literal`, `number`, `int_range_check`) | Hex, octal and binary integers, and integers with `_` separators, which Postgres 16+ reads as integer literals, skip the range check on `Option`/`OrDefault`/`db_set` fields. `default = "0x186A0"` on `Option<i16>` compiles, and the first insert fails ("smallint out of range", 18.6 and 17.11). R-0367's "in any form Postgres reads as an integer" is untrue for them |
| S6-18 | nit | R-0367; PR body fix 3 | "one with digits after the point is left to Postgres, which rounds it" isn't true on an integer field over a `numeric` column with no scale (`u32` with `sql = "numeric"`). There Postgres keeps `1.5`, and the `= trunc(..)` range CHECK refuses the insert. The behaviour follows the owner's "fractions are left to Postgres"; only the "which rounds it" is wrong |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github`, and plain (PR head) | 1302 requirements, 338 test obligations, 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap. 04 and 06 are at 13% each |
| `decisions_by_step.py` (PR head) | 264 Decisions, 794 bindings, 0 gaps. The committed file is unchanged |
| CI on `95cd43f` | Green: push run 51262128278 and pull_request run 51262135482, 19/19 jobs each |
| Merge with `origin/main` (`7d3448d`) | Clean (`git merge-tree`). GitHub showed `mergeable: UNKNOWN` while computing |
| `manifest.json` | Changes only R-0367's `text` and `block`, matching the step file |

## The open question (a), widened, as decided

### Refused at compile time

On an `Option` field (written out or behind an alias), or a `db_set` one, the new const assertion refused each of these. On 18.6 and 17.11, the same default fails the first insert that uses it.

| Form | Defaults refused (field) | Postgres at the first insert |
|---|---|---|
| Plain | `100000` (`Option<i16>`, `db_set i16`); `40000` with `sql = "smallint"`, `"INT2"` or `"pg_catalog.int2"`; `3000000000` with `sql = "int"` or `"\"int4\""` | "smallint/integer out of range". Each `sql` narrower than the field is also refused by R-0201's widen-only rule |
| Signed | `-1` and `256` (`Option<u8>`); `-32769` (alias); `+100000`; `-1` (`Option<u128>`); `-170141183460469231731687303715884105729` (`Option<i128>`) | Range CHECK, or out of range |
| Exponent | `1e10` (`Option<i32>`); `1E5`, `1.5e5`, `.5e5` (`Option<i16>`); `1e40`, `1e400` (`Option<i64>`) | "integer/smallint/bigint out of range" |
| Huge | `9223372036854775808` (`Option<i64>`, and `db_set i64`); `18446744073709551616` (`Option<u64>`); `4294967296` (`Option<u32>`); `2^128` (`Option<u128>`) | "bigint out of range", or range CHECK |
| `.0` | `100000.0` (`Option<i16>`) | "smallint out of range". `number` drops the trailing zero, so it's read as an integer and checked, which is right |
| Zero on `NonZero*` | `0` (`Option<NonZeroU8>`, `Option<NonZeroI64>`, `Option<NonZeroI32>`) | `CHECK (.. <> 0)` refuses it |
| Spacing | `" 100000 "` | as plain |

### Compiles, and inserts

On 18.6 and 17.11, each of these compiles and inserts:

- **The pass case's bounds.** `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `db_set`, alias, `NonZeroI32`, and `-32768` on `Option<i16>` with `sql = "bigint"`. I inserted each at its bound, under morm's range CHECKs.
- **Bounds the pass case leaves out, in a probe.**
  - `u128::MAX`, and `i128::MIN` and `i128::MAX` on `numeric(39,0)`;
  - `0` on `Option<u64>` (`numeric(20,0)`);
  - `-0` on `Option<u8>` (`number` makes it `0`, not negative);
  - `255` on `Option<NonZeroU8>`, and `-1` on `Option<NonZeroI64>`;
  - `65535` on `Option<u16>` with `sql = "integer"`.
- **Fractions** are left to Postgres, as decided. `32767.4` rounds to `32767`, which fits. `100000.5` on `Option<i16>` compiles and fails at insert, as the decision leaves it.

`int_default_fits` is right at both ends of `int2`, `int4` and `int8` (`-2^15..2^15-1` and so on). `huge` refuses on any column or type with a range, and changes nothing elsewhere.

### The gap

Postgres 16 and later read non-decimal integers and `_` separators as integer literals. That is S6-17 below.

## Choices 27 to 29

- **27** (`0` on a `NonZero*` field is refused with the range): sound. morm's range CHECK has `<> 0`, and that refuses the insert on both servers.
- **28** (a column morm doesn't know sets no range): sound. An integer field on a domain is already refused by R-0190, so only a user's own type could sit there. This matches choice 25.
- **29** (a field that `Default` and `new` hold gets no second error): sound. On the same fields without `Option`, these are already refused by `DefaultLiteral` ("doesn't fit `..`'s type"):
  - `-1` on `u8`;
  - `1e10` on `i32`;
  - `40000` on `i16` with `sql = "integer"`.

  `0` on `NonZeroI32` is refused too ("can't take a numeric literal `default`").

## R-0367's new sentence

Its reach matches the code:

- an integer literal that `Default` and `new` don't hold;
- checked against an `int2`, `int4` or `int8` column's range;
- and against the integer type's range, which the column's range CHECK holds it to;
- with `-1` on `Option<u8>` and `0` on `NonZero*` as its examples.

Two parts aren't true as written:

- **"in any form Postgres reads as an integer"** (S6-17).
- **"which rounds it"** (S6-18).

## Findings

### S6-17 (blocks): non-decimal and underscored integers skip the range check

- **IDs:** R-0367; `crates/morm-macros/src/model_core.rs` (`literal`, `number`, `int_range_check`).
- **What's wrong:** `number` reads only decimal digits, an optional point, and an exponent. A default such as `0x186A0`, `0o303240`, `0b11000011010100000` or `100_000` isn't read as a literal at all. On a field that `Default` and `new` hold, that's already a compile error ("isn't a literal"). On an `Option`, `OrDefault` or `db_set` field, a non-literal default is allowed, so the range check never runs.
- **Evidence:**
  - On 18.6 and 17.11, `CREATE TABLE` takes `smallint default 0x186A0`, and also the same value as `0o303240`, `0b11000011010100000`, `100_000` and `1_0e4`. The first insert fails with "smallint out of range". `int8 default 0x8000000000000000` fails with "bigint out of range".
  - In a probe model, `default = "0x186A0"`, `"100_000"`, `"0o303240"` and `"0b11000011010100000"` on `Option<i16>` all compiled. In the same model, `"1.5e5"`, `"+100000"` and the others in the table above were refused.
  - These literal forms are new in Postgres 16 (its release notes). R-0603 lets morm connect to 15, where `DEFAULT 0x186A0` doesn't parse. I had no 15 server, so that last point wasn't run.
- **Why it blocks:** it would make the library behave wrongly. A default compiles that the first insert refuses, which is exactly what the owner's decision closes "in every form Postgres reads as an integer". R-0367's new sentence would also mislead a reader, since it says every such form is checked.
- **Options for the owner:**
  - **(a) Refuse them on every field, at compile time.** The message would be "write the number in decimal": a hex, octal or binary integer literal, or a number with `_` in it. This is a compile error already on a field that `Default` and `new` hold. The decimal form works on every server morm supports, 15 included.
  - **(b) Read them as numbers.** Then they get the range check, `DefaultLiteral` and the rest. But a default morm accepts would then fail `CREATE TABLE` on Postgres 15.
  - **(c) Leave them to Postgres as non-literal defaults.** R-0367's sentence would be narrowed to decimal forms, and a README notice added.
- **Recommended:** (a). It closes the gap with the least new code, keeps one spelling per number, and refuses nothing that works on all supported servers. The test is a trybuild case with each of the four forms on an `Option<i16>`. R-0367 changes in wording only: "a hex, octal or binary integer, or one with `_`, is refused; write it in decimal".
- **Not included:** an expression such as `- 1`, `(100000)` or `100000::int4` is a non-literal default under R-0367, like `now()`. On an `Option` it's left to Postgres. That is outside "integer literal" as decided, so I don't count it here.

### S6-18 (nit): "which rounds it" on a `numeric` column with no scale

- **IDs:** R-0367 (fix 3's sentence); the PR body's fix 3 bullet.
- **What's wrong:** an integer field may sit on an unconstrained `numeric` (R-0201, for example `u32` with `sql = "numeric"`). Its range CHECK has `= trunc(..)`. Postgres doesn't round `1.5` there; it keeps it, and the CHECK refuses the row. `default = "1.5"` on such an `Option<u32>` compiles, as the owner decided ("fractions are left to Postgres"). But "which rounds it" doesn't describe what then happens.
- **Evidence:** on 18.6 and 17.11, `numeric default 1.5 check (a >= 0 and a <= 4294967295 and a = trunc(a))` refuses the first insert with the check constraint. `numeric(20,0) default 1.5` stores `2`.
- **Fix:** in the batch of nits, word it as "one with digits after the point is left to Postgres" (dropping "which rounds it"), or add "(on `numeric` with no scale, the range CHECK refuses it)".

## Is PR #17 ready to merge?

No. S6-17 blocks: it needs the owner's choice of (a), (b) or (c), then a focused fix and a focused check. S6-18 goes to the backlog. The rest of fix 3 is right:

- CI is green on `95cd43f` (both runs).
- The checkers show 0 problems.
- The PR merges cleanly with `origin/main` (`7d3448d`).
