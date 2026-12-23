# Step 05: Type inference and decoding

- **Phase:** Models
- **Depends on:** 04
- **Can run beside:** 10, 11, 12
- **Crates:** `morm-macros`, `morm`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 6. Borrowed `ProductRef<'r>`: pass

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Map Rust types to columns, and decode rows with no needless allocation.

## Deliverables

- Type inference, the integer table with range CHECKs in metadata, the compile error for `identity` on a non-integer column, `from_row`, `from_row_named`, `ProductRef`, `from_row_as`, capability markers on `F`, the conversion layer
- `SqlType` for the types it infers (R-1298), and deleting the test-only `SqlType` impls in `crates/morm/src/model_tests.rs` that stood in for them

## End-to-end check

A model with every inferred type decodes rows from a real Postgres table created by hand, borrowed and owned, except the types steps 13 and 56 own: `Decimal`, `Numeric`, `Range<T>`, `IpAddr`, enums, domains and composite types. Each compile-time rule is proven with `trybuild`.

## Out of scope

- Encoding exactness and `Decimal` (step 13)
- The rest of each type's `SqlType`: the wider `CARRIES` lists, `Decimal`, `Numeric`, `IpAddr` and `Range<T>` (step 13)
- The decoders for a column whose type differs from the one the field was built against (step 13), and choosing them per statement (step 14). This step's `from_row_as` reads through whatever decoder the statement chose, and is tested here with the choice for matching types
- The decoders for a field on an explicit `sql` of another type it carries, such as `DateTime<Utc>` on `timestamp`, `String` on `jsonb` or `f32` on `double precision` (step 13)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Models / Type inference

**R-0186** `i16` → smallint, `i32` → integer, `i64` → bigint, `f32` → real, `f64` → double precision, `bool` → boolean, `String`, `Box<str>` and `Cow<str>` → text, `Vec<u8>` → bytea, `Timestamp` → timestamptz, with the `time` feature, on by default, `OffsetDateTime` → timestamptz, `PrimitiveDateTime` → timestamp, `Date` → date and `Time` → time, and with the opt-in `chrono` feature `DateTime<Utc>` → timestamptz, `NaiveDateTime` → timestamp, `NaiveDate` → date and `NaiveTime` → time, `Uuid` → uuid, `serde_json::Value` → jsonb, `Vec<T>` → `T[]`, `IpAddr` → inet, `morm::Range<T>` → the matching range type, such as `tstzrange` or `int8range`. `Option<T>` → nullable. Anything else requires an explicit `sql`, including `Decimal` and `Numeric`, which need their precision stated (section 8).

- **R-0190** **Integers Postgres has no exact type for** map to the smallest column that holds every value, with a generated range CHECK named `__CHK_{table}_{column}_range__`, so nothing outside the Rust type can be stored by any client. A list of one of these types gets the same CHECK on each element, written with `ALL`, such as `CHECK (0 <= ALL ("c") AND 65535 >= ALL ("c"))` for `Vec<u16>`, and so does a `Vec<u8>` on an integer array's `sql`, a list of `u8`; a list of `char` on a `text` or `varchar` array gets `CHECK ("c"::text[] = "c"::varchar(1)[]::text[] AND '' <> ALL ("c"))`, which holds each element to one character, since the cast cuts a longer one, and on a one-character `bpchar` array none. Every list field's array column also gets a shape CHECK named `__CHK_{table}_{column}_shape__`, `CHECK (array_ndims("c") = 1 AND array_position("c", NULL) IS NULL)`, or only `array_ndims("c") = 1` when the element is an `Option`, so it holds no second dimension and no `NULL` element the field can't read; an empty list and a `NULL` column pass:

| ID | Rust | Column | CHECK |
|---|---|---|---|
| R-0191 | `i8` | `smallint` | -128 to 127 |
| R-0192 | `u8` | `smallint` | 0 to 255 |
| R-0193 | `u16` | `integer` | 0 to 65,535 |
| R-0194 | `u32` | `bigint` | 0 to 4,294,967,295 |
| R-0195 | `u64` | `numeric(20,0)` | 0 to `u64::MAX` |
| R-0196 | `i128` | `numeric(39,0)` | `i128::MIN` to `i128::MAX` |
| R-0197 | `u128` | `numeric(39,0)` | 0 to `u128::MAX` |
| R-0198 | `NonZero*` | As the base type | Adds `<> 0` |
| R-0199 | `char` | `text` | `char_length = 1` |

- **R-0200** **`usize` and `isize` are compile errors,** because their size depends on the machine, so a value could fit on one build and not another. Use a fixed-width type.
- **R-0201** **A column must hold the whole Rust type.** An explicit `sql` can only widen: `u32` on `numeric` compiles, while `u64` on `bigint` or `i64` on `integer` is a compile error, so a value can't wrap or fail at runtime. An integer type on a `numeric` with a scale above 0, such as `numeric(10,2)`, is a compile error too, because that column stores fractions. A list of an integer type or of `char` needs an array `sql`, and a single one an `sql` that isn't. A `Vec<u8>` or `Option<Vec<u8>>` compiles only on `bytea`, in any spelling, with no shape CHECK, or on an integer array these rules read, such as `int2[]`, with its range and shape CHECKs; Postgres's own names for those arrays (`_int2`, `_int4`, `_int8`, `_numeric`, quoted or after `pg_catalog.`) are taken exactly as their `[]` spellings, with the same CHECKs and reads. Any other `sql` is a compile error naming the field and saying to write `int2[]` or `bytea`, a domain among them, since its `sql` doesn't say what it's over. Step 13's `SqlType` check decides every other type's column. `char` sits only on `text`, `varchar` or a one-character `bpchar` (`char`, `character` or `char(1)`, in any spelling); any other column, a longer or unbounded `bpchar` among them, is a compile error naming the field.
- **R-0202** **A wider column gets the range CHECK too,** so `i32` on `bigint` can't store a value the field can't read. If one still arrives, because the CHECK was removed outside morm, decoding returns `Error::OutOfRange` naming the column, never a wrapped value. On `numeric` with no precision the CHECK also requires a whole number, `"c" = trunc("c")`, and on an array of it each element, `"c" = "c"::numeric(1000,0)[]`, since `trunc` takes no array; a wider array's elements get the range as R-0190's lists do. `char` on a one-character `bpchar` gets no CHECK: Postgres holds exactly one character there, padding `''` to `' '`.
- **R-0203** **`numeric` is larger and slower than `bigint`,** so `u64`, `i128` and `u128` columns and their indexes cost more. Use `i64` when values fit. `#[col(sql = "uuid")]` on `u128` is a compact alternative for ids and hashes: 16 fixed bytes, with no arithmetic in SQL.
- **R-1131** **`identity` needs an integer column.** `identity` on a field whose SQL type, from `sql` or inferred, isn't `smallint`, `integer` or `bigint`, under any of their names, is a compile error, so `u64`, `i128` and `u128` can't be identity keys. Postgres allows identity, and sequences, only on those three types: on Postgres 18.6 and 17.11, `CREATE TABLE`, `ALTER COLUMN ... TYPE` and `ADD GENERATED ... AS IDENTITY` each refused a `numeric` identity column with `identity column type must be smallint, integer, or bigint`, so no generated key can count past `bigint`'s maximum. Scratch's error is the backstop for a type the macro can't see.
- **R-1298** **`SqlType` for the inferred types.** Each type R-0186 infers and each integer type in R-0190's table, apart from `IpAddr` and `morm::Range<T>`, implements `SqlType` here, with `PkValue` beside it where it can be a key: its cast and carrier, its list cast and list carrier, `READ_AS` and `READ_AS_LIST` (empty for each), and `CARRIES` with its own column type, so `#[model]` writes each statement's casts and `F`'s typing from these impls. The wider `CARRIES` lists, the conversions, `Decimal`, `Numeric`, `IpAddr` and `Range<T>` are out of scope here. The test-only impls in `crates/morm/src/model_tests.rs`, for `i64`, `i32`, `f64`, `bool` and `String` with `PkValue` for `i64`, are deleted when these land, or they would collide.

### Models / Generated per model

- **R-0215** positional decoding (`from_row`), name-based decoding for raw queries (`from_row_named`), and a borrowed `ProductRef<'r>`

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0763 | A Rust type wider than its column, or `usize` on a column | Compile error |

### Risks, open items and later work / Later: field-level encryption

**R-0923** Encrypted columns, including per-user keys and rotation, are not designed yet. Nothing in 0.1 is built for them. These choices, which 0.1 needs anyway, keep them possible without breaking changes:

- **R-0924** `F` columns carry capability markers checked by the query API, so a column can refuse `.by()` or `set_expr`.
- **R-0925** Encode and decode go through one per-column conversion layer, so a column's Rust type can differ from its stored type. Generated code calls `ToSql` and `FromSql` directly through static dispatch, with no pointer or allocation. A field has one decoder for each column type its family accepts, as `check_schema` lists them, and which one a column uses is chosen once per statement from the column's real type when the statement is prepared, never per row. When every column has the type the binary was built against, the statement's rows go through `from_row`, and that path is unchanged: no branch, pointer, allocation or per-row state. Otherwise they go through `from_row_as`, which `#[model]` generates beside `from_row` and which reads each field through the decoder the statement chose. The choice is held by the statement, not the row, so that path adds one branch per value on the statement's choice and no per-row state. `from_row_named` and `ProductRef` work the same way. A parameter is always sent as the column type the binary was built against, and Postgres converts it to the column's real type. A benchmark against hand-written tokio-postgres decoding checks that the unchanged path adds no cost.

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0023 | trybuild | columns narrower than their Rust type |
| T-0024 | trybuild | `usize` and `isize` |
| T-0237 | trybuild | `identity` on a `u64` field, and on a field whose `sql` is `numeric(20,0)`, `text` or `uuid`, each fail with a message naming the field and the three types identity allows, while `identity` on `smallint`, `integer`, `bigint`, `int4` and `int8` compiles |
