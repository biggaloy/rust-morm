# Step 13, review 1 (deep): PR #24 at `47677bb`

Independent review of step 13 (numbers and special types), PR #24, branch `step-13-types`, head `47677bb`, the whole PR (`git diff origin/main...origin/step-13-types`). Read on the PR branch: `rules.md`, `contracts.md` (the shared types, "Defined in step 03"), `steps/13-types.md` and its "Reads" list (`proofs.md` › Step 02's table, proof 9 and "Owner decisions on step 02"; `05-model-types.md`; the parts of `41-rolling.md` and `56-enum-types.md` the step's text points at). On `origin/main` (`04421e7`): INDEX's "Step 13 built (2026-12-23)" and "Step 13's question (2026-12-23)", and the PR body. `plans/models/` wasn't read or run.

## Summary

- **Blocks:** 11 (S13-1 to S13-11). The serious ones:
  - **S13-1 loses data on read:** a chrono `NaiveTime` field reads Postgres's `24:00:00` as `00:00:00`, with no error. chrono's time types are read through tokio-postgres's decoder, which wraps.
  - **S13-4 is a design question for the owner:** choice 1 makes every Postgres built-in type morm doesn't map "a type morm doesn't know". So `String` compiles on `"char"`, `name`, `money`, `interval` and `timetz`, whose text input cuts or rounds without an error. Every `sql` morm can't read as one type name counts too, so `sql = "text not null"` compiles and writes `($2::text not null)`, a syntax error on every insert.
  - **S13-2 (a refusal doesn't name the field):** a `NaiveDate` reading `infinity`, and any `Range<T>` bound its `T` can't hold, return `Error::Postgres` with no field. This contradicts choice 5 and the step's "every refusal is loud and names the field".
  - **S13-3 (R-0425):** `Decimal` on a `numeric` with a negative scale compiles, such as `numeric(28,-5)`, which holds values up to about 10^33.
  - **S13-5:** choice 13 is right for `Decimal` and `Numeric`, but `Box<str>` now compiles with no `sql` where R-0186 says it needs one, and a `Cow<'static, str>` field doesn't compile at all.
  - **S13-6:** the `time` feature's four types never run against Postgres.
  - **S13-7:** R-0423's "no heap use" has no test.
  - **S13-8:** every `bytea` write goes through a per-byte path that is 15 to 19 times slower than the driver's own.
  - **S13-9:** `Numeric` can't parse some values Postgres holds, and a literal default of one passes the compile check and then panics.
  - **S13-10:** some `Fits` impls go beyond R-1214's list.
  - **S13-11:** the README section is in twice.
- **Nits:** 3 (S13-12 to S13-14), for `plans/backlog.md`.
- **Ready apart from the owner's answer (b)?** No. S13-1 to S13-3 and S13-5 to S13-11 need the fix round, and S13-4 needs the owner's choice first. The branch also no longer merges with step 06's PR #17 (see "Merging").
- **Built and tested as written, on real servers:**
  - The cast-name function. All R-1212 forms, 63 cases, and `pg_catalog.char` and quoted `"char"` are rightly kept apart from `bpchar`.
  - The widened `CARRIES` (checked against R-1213 line by line) and the const assertion naming the field, its type as written and the `sql`.
  - `Decimal` decoding: exact, with its display scale; `Error::Decimal` past 28 digits, `NaN` and the infinities.
  - `Numeric` holding every value read.
  - The integer families, `numeric(p,0)` included.
  - `String` on `char(n)` trimming back to `n`, owned and borrowed.
  - The instant/naive pairs both ways with the session in `Asia/Dhaka`.
  - `f32` on `float8` refusing `0.1` and reading `0.5`.
  - `IpAddr` refusing a netmask.
  - `u128` on `uuid` reading back and sorting as the integers do.
  - The scale check on write and the `Decimal`/`Numeric` bounds, in the app and with `db_check`.
  - The free-value pins of proof 9, with `$1 IS NULL`, `concat`, `array_length`, `unnest` and the list-for-one `42883`.
  - The three R-1212 column checks (`22001`, `22001`, `22026`).
- **The agent's own choices:**
  - Choices 3, 4, 6, 7, 9, 10, 11 and 12 are sound.
  - Choice 1 is S13-4.
  - Choice 2 is superseded by the owner's answer (b).
  - Choice 5 is inaccurate for `NaiveDate` and ranges (S13-2).
  - Choice 8 is sound but untested on Postgres (S13-6).
  - Choice 13 is sound for what it covers (S13-5).
- **Earlier steps' code and tests are kept whole** (details under "Checks run"). The `f64` fields left `numeric` because R-0425 now refuses them. The test `SqlType`s list the extra columns their tests put them on. The hand-written `FitsList` impls gave way to morm's blanket ones, and step 03's contracts tests still pass. `Decode<'a>` and the `u32` codes are hidden, and step 05's decoders and tests pass unchanged. Nothing earlier was weakened, apart from S13-14's wording.
- **Dependencies:** `rust_decimal` 1.43.0 (`std`, `serde`; none of its database features) and `time` 0.3.55 (`std`, `serde`, optional). Both are justified in `crates/morm/Cargo.toml` and in `ALLOWED_DEPS`. `uuid` gains `std` and `v7`, and tokio-postgres's chrono, uuid and time features move behind morm's.

## Checks run

- `check_coverage.py --step 13 --code crates tests benches fuzz .github`, the same without `--step`, and the plain form, on `47677bb`: 1304 requirements, 338 test obligations, 0 problems, all three.
- `check_step_refs.py`: 217 pairs, 0 gaps.
- `decisions_by_step.py`: 306 Decisions, 863 bindings, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap. Step 41 is at 99% (178,616 tokens), step 13 at 39%.
- The PR changes nothing under `plans/`, so `manifest.json` is unchanged and no ID needs an INDEX entry.
- **CI on `47677bb`:** green on push (run 51312827181) and on pull request (run 51312838317), 52 check runs. `integration (pg 17, tcp)`'s log shows `tests/types.rs` with 9 passed.
- **Merging:** `git merge-tree` of `origin/main` and the PR head is clean.
  - Against step 06's head (`9c7b267`, PR #17) it conflicts in five files: `crates/morm-macros/src/sql_type.rs`, `crates/morm/Cargo.toml`, `crates/morm/src/lib.rs`, `tests/ui/fail/model_numeric_default_must_fit.stderr` and `tests/ui/fail/model_usize_and_isize.stderr`.
  - Whichever merges second merges main in and resolves them.
  - `README.md` merges without a conflict, but see S13-11.
- **Local, offline, on throwaway Postgres 18.6 and 17.11** (servers in this worktree's `.claude/scratch/`, sockets under `~/.claude/scratch/s13r1`, each with `timezone = Asia/Dhaka`):
  - `cargo test -p morm-tests --test types --test models --test model_types --test rules`: all passed on each, `types` 9 of 9 and the other three 14 tests between them.
  - `cargo test -p morm --lib`: 89 passed. `-p morm-core --lib`: 35 passed.
  - `cargo test -p morm --lib --no-default-features`, alone and with each of `chrono`, `uuid`, `decimal`, `chrono,time`, `decimal,time` and `uuid,decimal`: all passed (72 to 74 tests each).
  - `cargo clippy -p morm --lib -D warnings` with no default features, and with `decimal` alone: clean.
- **My own probes:** a scratch crate depending on this branch's `morm` by path, and `psql`. It was never committed and has since been deleted. Every result below was the same on 18.6 and 17.11.
  - **P1: `24:00:00` and `infinity` read through a model** (`from_row`, release build):
    - A `NaiveTime` field reading `'24:00:00'::time` gave `00:00:00`, with no error.
    - A `NaiveDate` field reading `'infinity'::date` gave `Error::Postgres(.. "value too large to decode")`.
    - A `Decimal` field on `numeric(28,-5)` reading `9999999999999999999999999999e5` gave `Error::Decimal { field: Some("b") }`.
  - **P2: what compiles.**
    - `Decimal` on `numeric(28,-5)` compiles. `numeric(29)` and `numeric(30,0)[]` are refused.
    - `String` on `"char"`, `name`, `money`, `interval` and `_char` compiles.
    - `Box<str>` with no `sql` compiles.
    - A `Cow<'static, str>` field fails with `E0521 borrowed data escapes outside of associated function`, pointing at `#[model]`.
    - `String` with `sql = "text not null"` compiles, and `INSERT` is `($2::text not null)`. With `sql = "text collate \"C\""` it is `($3::text collate "C")`. (An integer field on `int4 not null` is refused by step 05's check.)
  - **P3: Postgres's text input, through the cast morm writes for these columns** (`($1::text)::"char"` and so on):
    - `'abc'` into `"char"` stores `a`.
    - A 70-character text into `name` keeps 63.
    - `'1.005'` into `money` is `$1.01`.
    - `'1.0000005 seconds'` into `interval` is `00:00:01`.
    - `'12:00:00.1234567+05'` into `timetz` is `12:00:00.123457+05`.
    - `'<a  x="1"/>'` into `xml` is kept as given.
  - **P4: 16 MiB of `bytea`**, release build. `Fits::<Vec<u8>>::encode` took 66.9 ms (18.6 run) and 66.1 ms (17.11 run), against 4.4 ms and 3.5 ms for tokio-postgres's `Vec<u8>` `ToSql` into the same buffer. The bytes are identical.
  - **P5: `Numeric`'s `FromStr`:**
    - 131,068 nines parse. 131,069 and 131,072 nines are `ParseNumericError`, and so is 120,000 nines `.` 16,383 nines.
    - Postgres holds both: `length(repeat('9',131072)::numeric::text)` is 131072, and the second is 136384.

## Findings

### S13-1 · blocks · R-1103, R-0186, step 13's goal · `crates/morm/src/decode.rs`, `crates/morm/src/chrono_types.rs`

**What's wrong.** chrono's `NaiveTime` (and `Option` and `Vec` of it) has no `Decode` of morm's, so it's read through tokio-postgres's `FromSql`. That computes `NaiveTime::from_hms_opt(0,0,0) + Duration::microseconds(usec)` (postgres-types 0.2.15, `chrono_04.rs`), and chrono's `NaiveTime + Duration` wraps around midnight. Postgres's `time` holds `24:00:00`, so that stored value reads as `00:00:00`, with no error. That is a value silently changed on read, which the step's goal ("no silent rounding") and choice 5 rule out.

The `time` feature's `Time` decoder refuses `24:00:00` with `OutOfRange` ("`24:00:00`, which Postgres holds, is no `Time`"), so the two features disagree. The matrix's `t_time` cell stops at `23:59:59.999999`, below the type's real limit, so the suite can't see it.

**Would it?** It loses data: the read value is a different time of day, and writing the row back stores `00:00:00`.

**Evidence.** P1: `t=00:00:00` from `'24:00:00'::time`, on 18.6 and 17.11. `grep` shows no `Decode` impl for `NaiveTime` or `NaiveDate` in `crates/morm/src`. Only `Range<NaiveDate>` uses `chrono_types::date_of`.

**Fix.** Give `NaiveTime` a `Decode` of morm's, as `time::Time` has, returning `Error::OutOfRange` naming the column for `24:00:00`. Add `24:00:00` to T-0278's and T-0223's time cells and to a `from_row` read, for both features.

### S13-2 · blocks · R-1103, R-0423, choice 5 · `crates/morm/src/decode.rs`, `crates/morm/src/types.rs`

**What's wrong.** Choice 5 says Postgres's `infinity` and a time past chrono's or `time`'s range read as `Error::OutOfRange`, and the step asks that every refusal be loud and name the field. Two kinds of field don't.

- **`NaiveDate`** (and its `Option` and `Vec`) is read through tokio-postgres. On `infinity`, `-infinity` or a date past chrono's ±262,143 years it returns `Error::Postgres` ("value too large to decode") with no field.
- **Every `Range<T>`** is read through `FromSql` too, so `ReadFromSql::read` turns any error into `Error::Postgres` with no field. This covers a `numrange` bound `Decimal` can't hold, which R-0423 says is `Error::Decimal`, and a `tstzrange` or `daterange` bound of `infinity`, which Postgres keeps as a value.

**Would it?** It misleads a user. The error is loud, but it is `Error::Postgres` with no column instead of the variant and field the README and R-0423 promise, so code matching `Error::Decimal` or `OutOfRange` misses it.

**Evidence.** P1: `date infinity: error Postgres(Error { kind: FromSql(2), cause: Some("value too large to decode") })`. `Range<T>` has `FromSql` and no `Decode` (`types.rs`), and `decode.rs`'s `ReadFromSql::read` maps every error to `Error::Postgres`.

**Fix.** Give `NaiveDate` a `Decode` of morm's through `chrono_types::date_of`. Give `Range<T>` one too, whose errors keep `OutOfRange` and `DecimalError` so `read_error` names the column. Test each on Postgres: `infinity` dates, an `infinity` `tstzrange` bound, and a 30-digit `numrange` bound into `Range<Decimal>`. Correct choice 5 in the PR body.

### S13-3 · blocks · R-0425, R-0771, T-0031 · `crates/morm-macros/src/model_types.rs` (`carries_check`)

**What's wrong.** R-0425's check refuses `Decimal` only when the precision or the scale is above 28. Postgres 15 and later allow a negative scale, and `numeric(p, s)` with `s < 0` holds whole numbers of up to `p − s` digits. So `numeric(28,-5)` holds values up to about 10^33, far past `Decimal`'s 7.9 × 10^28, yet `Decimal` on it compiles. R-0771 says `Decimal` on a `numeric` too large for it is a compile error. The step's own scale check already handles negative scales (`Stores::Numeric(scale)` with `scale < 0`), so the inconsistency is only here.

**Would it?** It misleads a user: the field compiles as if it fit, and a large value then fails at read time with `Error::Decimal`. No data is lost.

**Evidence.** P2: `#[col(sql = "numeric(28,-5)")] pub b: Decimal` compiles. P1: reading `9999999999999999999999999999e5` from it returns `Error::Decimal { field: Some("b") }`.

**Fix.** Refuse `Decimal` when the column's whole digits, `p − min(s, 0)`, pass 28, or `s > 28`. Add `numeric(28,-5)` (and a list of it) to `decimal_and_float_on_unsuitable_numeric.rs`, and `numeric(23,-5)` to the pass case.

### S13-4 · blocks · R-1208, R-1212, choice 1 · `crates/morm-core/src/cast.rs` (`KNOWN`, `is_known`), `crates/morm-macros/src/model_types.rs` · **a question for the owner**

**What's wrong.** Choice 1 defines "a type morm doesn't know" as any type no `SqlType` of morm's lists in `CARRIES`. That takes in Postgres's own built-in types that morm maps nothing to, and `String` (any text form) may sit on each of them, sent as `text` cast to it. For several of them that cast cuts or rounds without an error, which is exactly what R-1212 removes the lengths and scales from casts to prevent ("an explicit cast with one cuts or rounds silently ... `'abc'::char` gives `a`"):

- `"char"` keeps the first byte.
- `name` keeps 63 bytes.
- `money` rounds to the locale's fraction digits.
- `interval` and `timetz` round past the microsecond.
- `_char` lists do the same per element.

There's a second hole. `type_key` returns as written anything it can't read as one type name, so an `sql` such as `text not null` or `text collate "C"` also counts as an unknown type. A `String` on it compiles, and the cast morm writes is the whole text: `($2::text not null)` is a syntax error on every insert.

The plan settles neither case. R-1208's examples are extension types and domains (`ltree`, `hstore`, `vector(3)`, a domain made by hand).

**Would it?** It loses data: a `String` field on `"char"`, `name` or `money` stores a different value from the one the app wrote, with no error. The `not null` case is loud but compiles where it shouldn't.

**Evidence.**
- P3: on 18.6 and 17.11, `'abc'` into `"char"` stores `a`, 70 characters into `name` keep 63, `'1.005'` into `money` is `$1.01`, and `'1.0000005 seconds'` into `interval` is `00:00:01`.
- P2: each of those fields compiles.
- P2: `sql = "text not null"` gives `($2::text not null)`.

**Options.**
- **(a) Recommended.** "A type morm doesn't know" means a type that isn't one of Postgres's built-in (`pg_catalog`) types: an extension's type, a domain, or a type of the user's. A built-in type morm maps nothing to is refused on every field type, with a compile error naming the field, its type and the `sql`. The exception is a short list whose text input errors instead of cutting, each proven on 15 to 18 (such as `xml`, `bit`, `varbit`, `macaddr`, `tsvector`). An `sql` that isn't one type name (a type and its array suffix, nothing after it) is refused too.
- **(b)** Keep choice 1, refuse only an `sql` that isn't one type name, and add a loud README notice listing the built-in types whose text input cuts or rounds (`"char"`, `name`, `money`, `interval`, `timetz`), what is lost, and to use `varchar(n)` or a domain instead.

Either way, R-1208's text and `contracts.md`'s `SqlType` comment say which. For the owner, without re-deciding it: pgvector's `vector`, R-1208's own example, also rounds each element to `float4` on text input. That is the plan's accepted case, and a README line could say so.

### S13-5 · blocks · R-0186, R-1213, R-1208, choice 13 · `crates/morm-macros/src/model_types.rs`, `crates/morm/src/infer.rs`

**What's wrong.** Choice 13 enforces R-0186's "`Decimal` and `Numeric`, which need their precision stated" now that they have an `SqlType`. That's sound, and R-0186 names them, and `sql = "numeric"` stays open for R-0426.

But R-0186 also says "Anything else requires an explicit `sql`". By the same reasoning, `Box<str>` (and the `time` feature's types, which choice 8 maps) now compile with no `sql` and infer `text` (or `timestamptz`), types R-0186's list doesn't name.

Separately, `Cow<str>` is a type with a text form that R-1208 and R-1213 list, yet a `Cow<'static, str>` model field doesn't compile at all. The error is `E0521` in the generated reader, pointing at `#[model]`, without naming the field. R-1208 says anything refused is "a compile error that names the field, its Rust type as written and the `sql`".

**Would it?** No. Neither misleads about data: `text` is the obvious column for `Box<str>`. It is a mismatch between what compiles and the plan's text, plus one unhelpful error.

**Evidence.** P2: `pub boxed: Box<str>` with no `sql` compiles. `pub cow: Cow<'static, str>` fails with `E0521 borrowed data escapes outside of associated function`.

**Fix.** A plan-text question for the owner, with the coordinator's wording.
- **(a) Recommended.** R-0186's list names `Box<str>` (and, with `time`, `OffsetDateTime`, `PrimitiveDateTime`, `Date` and `Time`) beside their chrono and `String` equivalents.
- **(b)** Refuse them with no `sql`, as choice 13 does for `Decimal`.

Either way, a `Cow<'static, str>` field either reads as `Cow::Owned` or is refused with a message naming the field, with a trybuild case.

### S13-6 · blocks · R-0049, T-0278, T-0223, the end-to-end check · `.github/workflows/ci.yml`, `tests/tests/types.rs`

**What's wrong.**
- **The `time` feature's types are never tested on Postgres.** Its four types (`OffsetDateTime`, `PrimitiveDateTime`, `Date`, `Time`; choice 8) have encoders and decoders of morm's own, `CARRIES`, keys and `.set` values. They are tested only in a unit test. CI runs `cargo test -p morm --lib --features time` and never `morm-tests` with the feature, so none of them round-trips through Postgres. The step's end-to-end check is "every type round-trips through a real Postgres at its limits", and T-0278 says "every type `#[model]` maps".
- **No `Range` for them.** `Range<T>` has no `RangeElem` for them, though choice 8 says they're mapped "as chrono's equivalents are".
- **Cells short of the types' limits.** The matrix stops short of several types' real limits:
  - `time`'s `24:00:00` (S13-1).
  - `date`'s upper end and `infinity` (S13-2).
  - A `NULL` of each `Option`, which proof 9's matrix had and the plain value fitting an `Option` field (K) relies on.
- **Feature combinations.** CI's new step builds three combinations of morm's features. I ran seven more locally and all pass, but CI doesn't hold them.

**Would it?** Not as it stands, but the `time` types' wire code (`time_types.rs`) is untested against a real server, where a mistake would change values.

**Evidence.** `ci.yml`'s "morm's type features" step is `--lib` only, and `tests/Cargo.toml` has no `time` feature. `RangeElem` impls in `types.rs` exist for `i32`, `i64`, `Timestamp`, `Numeric`, `Decimal` and chrono's three. The matrix's `t_time` is `23:59:59.999999` and `t_date` is `-4713-11-24` only.

**Fix.**
- Add a `time` feature to `morm-tests`, run `--test types` with it in the integration job, and give the matrix and the family reads the four `time` types at their limits (`24:00:00` and `infinity` as refusals).
- Add `RangeElem` for `OffsetDateTime`, `PrimitiveDateTime` and `Date`, or say in the README that ranges take chrono's types only.
- Add `NULL` cells and the upper `date` limit.
- Run each feature alone in CI's feature step (a loop over `chrono`, `uuid`, `decimal` and `time`).

### S13-7 · blocks · R-0423 · `crates/morm/src/numeric.rs`, `tests/tests/no_alloc.rs`

**What's wrong.** R-0423 holds two rules: "morm decodes `Decimal` itself, with no heap use", and no rounding. The no-rounding half is well tested (unit and T-0223). Nothing tests the no-heap half, although `tests/tests/no_alloc.rs` has the counting allocator to do it with. `rules.md`: "A requirement that holds several rules needs tests for each of them". By reading, `decode_decimal` and `encode_decimal` don't allocate, and the error is a zero-sized box. The requirement is a promise to keep, so it needs a test that fails if a change starts to allocate.

**Would it?** No.

**Fix.** A test tagged R-0423 that decodes and encodes a `Decimal` (in range, at 28 digits, and an `Error::Decimal` case) under the counting allocator and asserts 0 allocations. A `from_row` of a `Decimal` column through a real row is best, so the `Read` path is covered too.

### S13-8 · blocks · R-1207, `rules.md` "raw performance" · `crates/morm/src/encode.rs` (`put_list`)

**What's wrong.** A `Vec<u8>` or `&[u8]` bound as `bytea` goes through `put_list`'s generic path. For each byte it writes an `int2` through the element's `Fits`, reads it back, truncates and writes one byte. 16 MiB takes 66 ms, against 4 ms for tokio-postgres's own `bytea` encoding of the same bytes (P4). That's 15 to 19 times slower, on every `bytea` write. `rules.md` puts raw performance first.

**Would it?** No: the bytes are identical (P4 asserts it).

**Fix.** A direct path for a list of `u8` into `bytea`: one `put_slice`. One way is a hidden `Fits` method with a default that `u8` overrides to hand back the byte, so `put_list` checks once and copies the slice. Re-measure, and keep the per-element path for `int2[]`.

### S13-9 · blocks · R-0421, R-1299 · `crates/morm/src/numeric.rs` (`MAX_DIGITS`, `FromStr`), `crates/morm/src/model_support.rs`

**What's wrong.** `Numeric` is documented to hold every `numeric` value, and decoding does: 131,072 digits read whole. But `FromStr` refuses a value with more than 32,767 base-10000 digits (`MAX_DIGITS = i16::MAX`). Postgres holds up to 32,768 before the point plus 4,096 after. So `Numeric` can't parse what it reads and prints.

`DefaultLiteral for Numeric` declares `whole: 131_072, scale: 16_383`. A literal default with 131,069 or more whole digits therefore passes the compile-time check, and then `Default` and `new` hit `unreachable!("checked to fit at compile time")` and panic.

**Would it?** No data is lost. It's an extreme edge, but `Numeric`'s doc claim is wrong for it, and the default path panics instead of failing to compile.

**Evidence.** P5.

**Fix.** Let `FromStr` take what Postgres holds (the binary form's `u16` digit count, with `weight` checked against `i16`). Make `DefaultLiteral`'s `Digits` match what `FromStr` accepts. Add a unit test that round-trips `Display` and `FromStr` at 131,072 whole digits and 16,383 after.

### S13-10 · blocks · R-1214 · `crates/morm/src/encode.rs`

**What's wrong.** R-1214 lists what fits a field: `T` itself and `&T`, `&str`, `Box<str>` and `Cow<str>` for `String`, `&[u8]` for `Vec<u8>`, and a narrower integer or `f32` for a wider field. It then says "Anything else is a compile error". The impls add three more cases:

- `Decimal` fits a `Numeric` field.
- Each `NonZero*` fits its own base type's field (`NonZeroI32` for `i32`, which isn't narrower).
- `String`, `&str`, `Box<str>` and `Cow<str>` fit `Box<str>` and `Cow<str>` fields as well as `String` ones.

Each is lossless and harmless, but `rules.md` says "don't add features it doesn't ask for", and the step text doesn't say these compile.

**Would it?** No.

**Fix.** Either the owner accepts them and the step text's R-1214 sentence lists them (recommended, since each is lossless and natural), or the impls go. The coordinator decides which, and the fix round writes it in.

### S13-11 · blocks · R-0430, R-0207 · `README.md`

**What's wrong.** The new "Numbers and times" section is in the README twice, word for word, one after the other (the PR's README diff adds both). What users read is duplicated. The test `the_readme_says_numeric_is_slower_and_how_to_compare_times` only checks that the lines exist, so it passes.

**Would it?** No.

**Fix.** Delete one copy. Have the README test check the heading appears once.

### S13-12 · nit · PR body

The PR body's choice 5 says Postgres's `infinity` and a time past chrono's range read as `Error::OutOfRange`, which isn't so for `NaiveDate` or ranges (S13-2). Its choice 2 is superseded by the owner's answer (b), which the fix round's summary should say. Correct both in the fix round's summary.

### S13-13 · nit · records, for the fix round on the owner's answer (b)

Things that bear on `Param` encoding through `Fits<Self>`, which the fix round writes in. None of them re-decides it.

- **Missing `Fits<Self>` impls.** `str` and `[T]` have no `Fits<Self>`: `str` has `Fits<String>` and `Fits<&str>`, and `[V]` has `Fits<&[T]>`. So `Param` for `str` and `[T]` through `Fits<Self>` needs those impls, or `&str` and `&[T]` taken through `&V`'s forwarding.
- **User types.** Every user `SqlType` (a hand-written one, R-1218, and step 56's derives) will need a `Fits<Self>` too, which `contracts.md`'s `Param` and `SqlType` comments should say.
- **`Own`.** `convert::Own` (choice 2) duplicates what `Free` becomes, so `Own` can fold into `Free`.

### S13-14 · nit · `tests/src/models.rs`, `tests/ui/pass/literal_defaults_postgres_keeps.rs`

The test types `Float8(f64)` and `Meters(f64)` now list `float4` in `CARRIES`, so the step 04 and 05 tests that put them on `real` still compile (S4-11, S4-17). An `f64` on `real` isn't lossless. A user type may declare what it likes, and those tests are about exactly that case, so nothing is weakened. But the comment "A hand-written SqlType lists every column type it sits on" reads as advice to copy. A comment saying the `float4` entry is a deliberate lossy declaration, there to test S4-17, would stop that.
