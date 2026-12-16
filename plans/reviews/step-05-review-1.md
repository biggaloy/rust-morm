# Step 05, review 1 (deep)

PR #14, branch `step-05-model-types`, head `598753a`, merge base `d52fdbc`; `origin/main` at `6864f89` when this was written. This is review 1 under "Review cap" in `coordinator-briefs.md`, the deep one. Scope: the whole PR (`git diff origin/main...origin/step-05-model-types`). I read `rules.md`, `contracts.md`, step 05's file and its Reads (`proofs.md` › 6) on the PR branch, and the PR body. On main I read INDEX's "Step 05 built (2026-12-16)", the step 04 entries the step relies on (S4-4 especially, and S4-1, S4-11 to S4-17 for the SQL-type reader), and, because it landed while I worked, "Step 05's questions (2026-12-16)". Where a choice leaves work for a later step, I read that step's text: step 13 (R-1103, R-1207, R-1208, R-1212, R-1213, R-1214) and the "Depends on" lines of steps 06 to 09. Grades follow "Review process": *blocks* changes what gets built or what users are told, and *nit* touches only records. I didn't read or run `plans/models/`.

## Verdict

PR #14 isn't ready, apart from the owner's four answers, which the fix round writes in anyway. Nine findings block and two are nits. Four blocking findings need an owner choice: S5-1 (an integer on a `numeric` with a scale), S5-3 (`char` on `char(n)`), S5-4 (who decodes a field on an explicit `sql` of another type it carries) and S5-7 (step 05's edits to `model_core` against the contract's expansion layout). The others have a recommended fix that needs no new decision. The core of the step is sound: every inferred type, the integer table, the CHECK texts, the widening rule for integer columns, `usize`/`isize`, the `identity` rule with an `sql`, the borrowed row type and the zero-allocation claim all hold on Postgres 18.6 and 17.11. A value the column holds that the field can't is never decoded silently wrong in any case I tried: it is `OutOfRange` or the driver's error.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S5-1 | blocks (owner) | R-0190, R-0202, R-0201 | On `numeric` with no precision, or `numeric(p,s)` with `s > 0`, the range CHECK lets a fraction in: `1.5` is stored under `u32`'s CHECK |
| S5-2 | blocks | R-0201, R-0763, choice 8 | A scalar integer on an array `sql`, or a list on a scalar one, compiles: its CHECK is SQL Postgres refuses, or every read fails |
| S5-3 | blocks (owner) | R-0199, R-0201 | `char` on `char(1)` can't store `' '` (the CHECK refuses it); on `bpchar` the CHECK passes `'y '`; on `int4` it compiles |
| S5-4 | blocks (owner) | R-0925, out of scope, R-1103, R-1213 | `DateTime<Utc>` on `timestamp`, `String` on `jsonb`, `f32` on `double precision` and the like compile, and every read fails; no step's text builds their decoders |
| S5-5 | blocks | R-1131 | With no `sql`, `identity` accepts only the spellings `int2`, `int4`, `int8`, so a user type whose `CAST` is `bigint` is refused |
| S5-6 | blocks | R-0201, R-0203 | `u64` on `uuid` is refused as "narrower than its Rust type", which is false |
| S5-7 | blocks (owner) | `contracts.md` "Expansion layout", choice 10 | Step 05 edits `model_core`'s shared functions, which the contract says a model step doesn't |
| S5-8 | blocks | choice 9, `contracts.md` `Column` | A list field's column has list cast `""` and list carrier `unknown`, a sentinel no contract or later step names |
| S5-9 | blocks | merge | The branch conflicts with main (step 10 merged): `Cargo.lock`, `crates/morm/Cargo.toml`, `tests/tests/workspace.rs` |
| S5-10 | nit | PR body, rules "When a step is done" 5 | "Use this when" lines are missing for `{Model}Ref::from_row_named` and `from_row_as`; the `decisions_by_step.py` count is stale |
| S5-11 | nit | R-0200, `lib.rs` | `__private::pg_error` is now unused; `usize` through an alias gives five generic errors that don't say why |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 05 --code crates tests benches fuzz .github` (PR branch) | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py --code crates tests benches fuzz .github` and plain (PR branch) | 0 problems each |
| `check_step_refs.py` (PR branch) | 60 steps, 214 pairs (110 read, 104 explained), 0 gaps |
| `budget.py` (PR branch) | 60 steps, 0 over the cap |
| `decisions_by_step.py` | The branch's plan with main's INDEX at `4966921`: 220 Decisions, 718 bindings, 26 gaps, in steps 04 (2), 10 (11), 14 (4), 41 (7) and 50 (2), none in step 05; they are the branch's old copies of the step 10 files. Main's own plan at `4966921`: 0 gaps. The PR body's 34 is from an older main |
| `git diff origin/main...origin/step-05-model-types -- plans/` | Empty: no plan file, `manifest.json` or `coverage.md` changed, as the PR says |
| CI on `598753a` | 18/18 green (coverage, fmt, clippy, unit, trybuild, doc, integration on 15 to 18 over TCP and Unix, pooler, msrv, features, ci). It ran before main took step 10; with the conflicts of S5-9 it hasn't run on a merge with main |
| Local, rustc 1.99.1 | `cargo test --workspace --all-features --no-run` builds. `cargo test -p morm -p morm-macros -p morm-core`: all pass |
| Local Postgres | `cargo test -p morm-tests` on throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`), through `MORM_TEST_PG_BIN`: every suite passes on both, `model_types` 3 passed, `no_alloc` 3 passed |
| Benchmark | `cargo bench -p morm-tests --bench decode` on 18.6 over a Unix socket: hand-written 666,161 ns, `from_row` 638,289 ns, ratio 0.958, in line with the PR's 0.962 to 0.968 |
| Probes | SQL on 18.6 and 17.11 through `psql`, and a throwaway test file in `tests/tests/` with models P3 to P7, run on both servers, then deleted (not committed). Cited below |
| `cargo deny` | Not run (not installed; it runs nightly). The new crates are MIT or Apache-2.0 as far as I know; `syn` 2 joins `syn` 3 through `windows-implement`, which `multiple-versions = "warn"` allows |

## Requirement by requirement

- **R-0186, R-1298:** each type's `SqlType` (`infer.rs`) has the cast, carrier, list cast and carrier, `CARRIES` with its own type, empty `READ_AS`/`READ_AS_LIST`, `TEXT_FORM` true only for `String`; `PkValue` beside the key types (choice 5 leaves out floats and `jsonb`, which is sound). The test-only block in `model_tests.rs` is deleted (S4-4 (a)). `Vec<u8>` is `bytea` through `u8`'s list constants. Built and tested; the end-to-end model decodes every type the step owns, at both ends of each range, owned and borrowed, by position, name and decoder slot.
- **R-0190 to R-0199:** each inferred column and CHECK text is pinned in `model_types_tests.rs` and run on Postgres (one past each edge refused with 23514 and the right constraint name). Built, apart from S5-1 (fractions) and S5-3 (`char` on `bpchar`).
- **R-0200:** refused naming the field, in `Option` and `Vec` too; through an alias it doesn't compile (S5-11 on the message).
- **R-0201, R-0763, T-0023:** narrower integer columns are refused through a const assertion that sees through an alias. Gaps: S5-2, S5-6.
- **R-0202:** a wider column gets the CHECK; a value past the field with the CHECK removed is `OutOfRange` naming the column, by position, by name and borrowed; `1.5`, `NaN` and the infinities in a `numeric` are `OutOfRange` too. Built; S5-1 is about storing.
- **R-0203:** `u128` and `NonZeroU128` on `uuid`, 16 big-endian bytes, nil refused for `NonZeroU128`. Built.
- **R-1131, T-0237:** with an `sql`, every spelling `int_column` reads; the four failing cases name the field and the three types; the five passing spellings compile. Gap with no `sql`: S5-5.
- **R-0215:** `from_row`, `from_row_named`, `{Model}Ref<'r>` with three readers, `Debug` and `Serialize` matching the model's (deprecated fields left out). Proof 6's 0 allocations reproduced (the test passes on both servers).
- **R-0923, R-0924:** the capability markers refuse `set_expr` on a `generated` and an `expr` column and `.by()` on an `expr` column (`ui/fail/model_column_capabilities.rs`).
- **R-0925:** each field reads through one decoder chosen at compile time from its `sql`; `from_row_as` reads at each slot's column; the benchmark holds. Gap: S5-4.

## Findings

### S5-1 (blocks, owner): the range CHECK lets a fraction into a `numeric` with a scale or with no precision

- **IDs:** R-0190, R-0202, R-0201; step 13's R-1103 bears on it.
- **File:** `crates/morm-macros/src/model_types.rs`, `range_check`; `crates/morm/src/infer.rs`, `holds` and `check_kind`; `crates/morm-macros/src/sql_type.rs`, `whole`.
- **What's wrong:** R-0190's CHECK exists "so nothing outside the Rust type can be stored by any client", and R-0202 so a wider column "can't store a value the field can't read". On `numeric` with no precision (which R-0201 says `u32` may sit on) and on `numeric(p,s)` with `s > 0` (which choice 8 accepts, as `p - s` whole digits), the CHECK is only `>= MIN AND <= MAX`, so another client can store `1.5`. Reading it is then `OutOfRange`, never a wrong value, but the database holds a row the model can't read, which is what the CHECK is for. R-1103 (step 13) also says an integer field "never" reads "a `numeric` with a scale".
- **Evidence:** on 18.6 and 17.11, `create table f (a numeric CHECK ("a" >= 0 AND "a" <= 4294967295), b numeric(5,2) CHECK ("b" >= 0 AND "b" <= 255))` took `(1.5, 1)` and `(1, 2.25)`; `NaN` and `Infinity` were refused, as the PR says. With `AND "a" = trunc("a")` added, `1.5` was refused and `3.000` and `7` went in, on both versions.
- **Fix:** an owner choice. (a) Refuse an integer type on `numeric(p,s)` with `s > 0` at compile time, as R-1103's family already reads, and on `numeric` with no precision add `AND "c" = trunc("c")` to the CHECK (with `<> 0` after it for `NonZero*`). (b) Keep `numeric(p,s)` with `s > 0` and add the `trunc` term there too. **Recommend (a):** it matches R-1103 and keeps the inferred `numeric(20,0)` and `numeric(39,0)` CHECKs as they are. Either way, pin the new CHECK text in `model_types_tests.rs`, add the refused spelling to `ui/fail/model_column_narrower_than_its_type.rs`, and run a fraction against the CHECK on Postgres.

### S5-2 (blocks): the list form of `sql` isn't checked against the field

- **IDs:** R-0201, R-0763; choice 8.
- **File:** `model_types.rs`, `rules` and `sql_column` (the list flag from `int_column` is dropped); `infer.rs`, `holds`.
- **What's wrong:** choice 8 says an integer field on an `sql` that isn't an integer column is refused, and R-0201 that "a value can't wrap or fail at runtime". But `int_column`'s list flag is thrown away. A scalar `u16` on `sql = "int4[]"` compiles and writes `CHECK ("c" >= 0 AND "c" <= 65535)` on an array column, which Postgres refuses at `CREATE TABLE`, and every read fails. A `Vec<u16>` (or `Vec<i64>`) on `sql = "int4"` compiles, and every read is `Error::Postgres` (wrong type). The same holds for `char` on `text[]`.
- **Evidence:** probes P3 (`#[col(sql = "int4[]")] scalar_on_list: u16`) and P4 (`#[col(sql = "int4")] list_on_scalar: Vec<u16>`) compile. P4's read on 18.6 and 17.11: `Postgres(Error { kind: FromSql(1), cause: Some(WrongType { postgres: Int4, rust: "morm::decode::Read<alloc::vec::Vec<u16>, 2>" }) })`. `create table l (a int4[] CHECK ("a" >= 0 AND "a" <= 65535))` on both: `ERROR: operator does not exist: integer[] >= integer`.
- **Fix:** keep the list flag and compare it with the field's kind in the const assertion (`Kind::Int`/`Char` need a scalar `sql`, `IntList`/`CharList` a list one), refusing with a message naming the field, its type and the `sql`. Add both shapes to the narrower-column ui case.

### S5-3 (blocks, owner): `char` on `char(n)` or `bpchar`, and on a column that isn't text

- **IDs:** R-0199, R-0201; step 13's R-1213 (`char` carries `bpchar`).
- **File:** `infer.rs`, `check_kind` (`Kind::Char` always gets `char_length = 1`); `model_types.rs`, `rules` (no check of a `char` field's `sql`); `decode.rs`, `char`'s `Decode`.
- **What's wrong:** `char_length` on a `bpchar` ignores trailing spaces. On `char(1)` (and bare `char` or `character`, which are `char(1)`), the CHECK refuses `' '`, a `char` the field holds, so the column doesn't hold the whole Rust type. On unbounded `bpchar` or `char(n)` with `n > 1`, it passes `'y '`, which then reads as `OutOfRange`. And `char` on `sql = "int4"` compiles, with a `char_length` CHECK on an integer column, and every read fails.
- **Evidence:** on 18.6 and 17.11, `create table c (a char(1) CHECK (char_length("a") = 1), b bpchar CHECK (char_length("b") = 1))` refused `(' ', 'x')` and `('x', ' ')` with 23514 and took `('x', 'y ')`, where `octet_length(b)` is 2. Probe P6 (`#[col(sql = "int4")] letter: char`) compiles.
- **Fix:** an owner choice. (a) On a one-character `bpchar` (`char`, `character`, `char(1)` and their spellings), write no CHECK: Postgres already holds exactly one character there and pads `''` to `' '`. Refuse `char` at compile time on any other `bpchar` length and on any column that isn't `text`, `varchar` or `bpchar(1)`, naming the field. (b) Refuse `char` on every `bpchar` now, leaving `text` and `varchar`, and leave `bpchar` to step 13's `CARRIES`. **Recommend (a)**, written into step 13's R-1213 so its `CARRIES` for `char` says `bpchar` means `char(1)`.

### S5-4 (blocks, owner): no step decodes a field on an explicit `sql` of another type it carries

- **IDs:** R-0925; step 05's "Out of scope"; step 13's R-1103 and R-1213.
- **File:** `decode.rs` (only integers and `char` have morm's own decoder; every other type goes through its own `FromSql`); `model_types.rs`, `read`.
- **What's wrong:** R-0925 says a field reads through the decoder for the column it was built against. Step 05's out of scope hands step 13 only "a column whose type differs from the one the field was built against". A field whose explicit `sql` is one of R-1213's wider types is built against that column, so its decoder falls to neither step: step 05 built them only for integers (choice 3), and step 13's R-1103 lists the families a field reads, says "there are no others", and doesn't list these pairs. So today a `DateTime<Utc>` on `timestamp`, a `NaiveDateTime` on `timestamptz`, a `String` on `json` or `jsonb`, or an `f32` on `double precision` compiles, and every read fails with the driver's wrong-type error. Reading `f32` from `float8` also rounds, against R-1103's "Nothing read is rounded", so it needs a decision.
- **Evidence:** probe P5 on 18.6 and 17.11, with a table of those columns: `at`, `wall`, `doc` and `ratio` each fail, for example `WrongType { postgres: Timestamp, rust: "chrono::datetime::DateTime<chrono::offset::utc::Utc>" }` and `WrongType { postgres: Float8, rust: "f32" }`; `String` on `varchar(10)` and `serde_json::Value` on `json` read.
- **Fix:** an owner choice. (a) Step 13 builds these decoders and its text names each pair and how it reads: an instant from `timestamp` as its UTC wall time and a `NaiveDateTime` from `timestamptz` in UTC (the reverse of R-1207's encodings), `String`/`char` from `json`, `jsonb`, `citext` and `bpchar`, `serde_json::Value` from `json`, and `f32` from `double precision` returning an error for a value that doesn't round-trip exactly; R-1103's "there are no others" is reworded. (b) Step 05 builds them now. (c) Step 05 refuses these `sql` values at compile time until step 13. **Recommend (a)**, since `CARRIES` and the conversions are step 13's; step 05's PR body then names it.

### S5-5 (blocks): `identity` with no `sql` takes only the `intN` spellings

- **IDs:** R-1131.
- **File:** `infer.rs`, `identity_column`; `model_types.rs`, `rules` (the no-`sql` branch).
- **What's wrong:** R-1131 refuses `identity` on a SQL type, "from `sql` or inferred", that isn't one of the three "under any of their names". With no `sql`, the inferred type of a user type is its `SqlType::CAST`, and `identity_column` takes only the four-byte `int2`, `int4`, `int8`. A user type whose `CAST` is `bigint`, `integer` or `smallint`, which are valid casts (R-1212 keeps their spelling), is refused with an error that says its type maps to another.
- **Evidence:** `morm::__private::identity_column("bigint")` is `false` (probe, 18.6 and 17.11 runs). `infer.rs`'s test lists `int` among the refused names.
- **Fix:** accept every spelling of the three in `identity_column` (`smallint`, `int2`, `integer`, `int`, `int4`, `bigint`, `int8`, case-insensitive, quoted and `pg_catalog`-qualified, as `int_column` reads them), and add a unit test and a pass case with a user type whose `CAST` is `bigint`.

### S5-6 (blocks): `u64` on `uuid` is called narrower

- **IDs:** R-0201, R-0203.
- **File:** `model_types.rs`, `rules` (the `_` arm of the message match).
- **What's wrong:** an integer that isn't `u128` on `uuid` gets "`uuid` is narrower than its Rust type". A `uuid` has 16 bytes; it's refused because R-0203 lets only `u128` sit there. The message tells the user something false and suggests a wider column.
- **Evidence:** `tests/ui/fail/model_column_narrower_than_its_type.stderr`, the `not_u128: u64` case.
- **Fix:** a message of its own for `IntCol::Uuid`: only `u128` and `NonZeroU128` sit on `uuid`, 16 bytes with no arithmetic in SQL, so use `u128` or an integer column. Update the `.stderr`.

### S5-7 (blocks, owner): step 05 edits `model_core`'s shared functions

- **IDs:** `contracts.md`, "Defined in step 03", the "Expansion layout" row; `crates/morm-macros/src/expand.rs`'s module doc; the PR's choice 10.
- **File:** `crates/morm-macros/src/model_core.rs`, `metadata` and `expand`.
- **What's wrong:** the contract says "`#[model]` calls one module per feature, so model steps add a module and don't edit one shared function", and `expand.rs` repeats that a step "doesn't edit another feature's code or a shared function". Step 05 edits `model_core`'s `metadata` (the inferred column and the `constraints` list) and `expand` (each reader, the scope and `F`'s list constants). Choice 10 explains why, but the PR doesn't ask to change the contract, and steps 06 to 09 will need the same places (step 06's indexes and named constraints go into the same `constraints:` expression).
- **Evidence:** `git diff origin/main...origin/step-05-model-types -- crates/morm-macros/src/model_core.rs`.
- **Fix:** an owner choice. (a) Amend the contract's row to name the hooks a feature may give `model_core` (a field's reader, its inferred column, its metadata constraints), so later model steps plug in the same way and step 05's edits are those hooks. (b) Move them into `expand::Feature` (for example a function returning a column's constraints that `model_core` collects from every feature) so no later step edits `model_core`. **Recommend (b)** for the constraints, which step 06 will add to, and (a) for the reader, which only one feature can own.

### S5-8 (blocks): the empty list cast of a list field is an unrecorded sentinel

- **IDs:** choice 9; `contracts.md`'s `Column` and `SqlType` comments ("A list of lists has none: using one is a compile error").
- **File:** `infer.rs`, `Probe<Vec<E>>::LIST_CAST`/`LIST_CARRIER` and `Probe<Option<Vec<E>>>`; `model_core.rs`'s `F` column.
- **What's wrong:** to make list fields compile, a list field's column now has `cast_list() == ""` and `list_carrier() == &Type::UNKNOWN`. The contract says a list of lists "has none: using one is a compile error", but nothing makes it one: `sql!` concatenates `cast_list` at compile time for `${v: M::F.field[]}`, which would write `($n::)`, and no contract line or later step says to refuse a column whose list cast is empty.
- **Evidence:** `infer.rs` lines for `impl<E: SqlType> Probe<Vec<E>>`; `contracts.md`'s `Column` comment names `cast_list` and `list_carrier` with no such case.
- **Fix:** write the convention into `contracts.md`'s `Column` comment (a list field's `cast_list()` is `""` and `list_carrier()` is `unknown`, and `sql!`'s `[]` form and `.any` refuse such a column at compile time, naming the field), so the steps that build them do; or give a list field's column a type-level marker that those calls refuse. A test that the constants are as recorded.

### S5-9 (blocks): the branch conflicts with main

- **IDs:** merge; `rules.md` "When a step is done" 3 and 7.
- **What's wrong:** step 10 merged into main (`c20c02d`) after this branch started. `git merge-tree origin/main origin/step-05-model-types` conflicts in `Cargo.lock`, `crates/morm/Cargo.toml` (step 10's `runtime` feature, `tokio`, `rustls` and `tls`, against this PR's chrono, uuid and serde_json features; main still has `serde_json` as a dev-dependency, which this PR moves to `[dependencies]`) and `tests/tests/workspace.rs` (both add to `morm`'s allowlist). CI hasn't run on the two together.
- **Fix:** merge main into the branch, keep both sides' dependencies and allowlist entries, drop the now-duplicate `serde_json` dev-dependency, regenerate `decisions_by_step.md` if it conflicts, and get CI green on the merge.

### S5-10 (nit): the PR body's "use this when" lines and checker count

- **IDs:** `rules.md` "When a step is done" 5; PR body.
- **What's wrong:** `{Model}Ref::from_row_named` and `{Model}Ref::from_row_as` (and `Model::from_row_as`, now built) are public calls with no line; only `{Model}Ref::from_row` and `Model::from_row_named` have one. The body's "`decisions_by_step.py` reports 34 gaps" is from an older main (26 now, none in step 05).
- **Fix:** add the lines (for `from_row_as`, that it's what morm calls with a statement's choice, not for direct use) and update the count.

### S5-11 (nit): a dead helper and the alias error for `usize`

- **IDs:** R-0200; `crates/morm/src/lib.rs`.
- **What's wrong:** `morm::__private::pg_error` lost its only caller (the readers now go through `Probe::read`) and is left unused. A `usize` through a type alias is refused, as R-0200 asks, but with five errors (`usize: SqlType`, `FromSql`, two `ListOf`) that don't say why or name the field.
- **Fix:** delete `pg_error`. Optionally, a `#[diagnostic::on_unimplemented]` note on `SqlType` that mentions a field type morm can't map, such as `usize`.

## The owner's four answers

The owner answered on main at `6864f89` while this review ran; the fix round writes them in. What I found that bears on them:

- **(1) CHECK names over 63 bytes:** confirmed on 18.6 that Postgres truncates with only a NOTICE: `__CHK_customer_shipping_addresses_delivery_attempt_count_range__` became 63 bytes, dropping the last `_`. The 14 bytes of `__CHK_`, `_` and `_range__` leave 49 for table and column, so ordinary models pass the limit; two columns sharing a 49-byte prefix would collide until step 06 lands.
- **(2) Element CHECKs on integer lists:** `Vec<u8>` on an integer array `sql` (such as `int2[]`) has `Kind::Other`, since `u8` isn't an `Elem`, so a CHECK keyed on `Kind::IntList` would skip it; it decodes each element with a range check (`decode.rs`), so it needs the element CHECK too. A wider array column (`Vec<i16>` on `integer[]`) needs it as the scalar case does. S5-2's list check sits beside it.
- **(4) A `u8` list binds as `int2[]`:** a `Vec<u8>` field with `sql = "int2[]"` compiles and its owned model decodes `{1,2}`, but its `F` column's cast and carrier are `bytea` (probe P7: `("bytea", Bytea)`), and `{Model}Ref` maps it to `&'r [u8]`, which fails on `int2[]` (`WrongType { postgres: Int2Array, rust: "&[u8]" }`) on 18.6 and 17.11. Step 13's binding and step 05's `{Model}Ref` mapping (keep `Vec<u8>` owned when its `sql` is an array) should follow the answer.
- **(3) The benchmark in `bench.yml`:** reproduced here at 0.958; the bench file's doc already says `bench_metrics.py` reads it, which becomes true in step 48.

## Cleanup

Throwaway Postgres 18.6 and 17.11 servers under `~/.claude/scratch/` were stopped and removed; the probe test file and scratch files in the worktree were deleted.
