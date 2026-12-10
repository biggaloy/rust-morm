# Step 04, review 1 (deep)

PR #8, branch `step-04-model-core`, head `d398a2b`, against `origin/main` at `c477d8c`. This is review 1 under "Review cap" in `coordinator-briefs.md`, the deep one. Scope: the whole PR (`git diff origin/main...origin/step-04-model-core`). I read `rules.md`, `contracts.md`, step 04's file and its Reads (`proofs.md` › 8) on the PR branch. On main I read INDEX's "Step 04 built (2026-12-10)" and, because it landed while I worked, "Step 04's questions (2026-12-10)". I also read the PR body. Where a choice leaves work for a later step, I read that step's text to check it names the work: steps 05, 06, 07, 13, 17, 18 and 24, in part. Grades follow "Review process": *blocks* changes what gets built or what users are told, and *nit* touches only records. I didn't read or run `plans/models/`.

## Verdict

PR #8 isn't ready. Eight findings block and one is a nit. Two of the blocking findings need an owner choice: S4-4 (which step owns the primitive `SqlType` impls) and S4-9 (the check-constraint name the owner just chose contradicts R-0326). Every other blocking finding has a recommended fix that needs no new decision.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-1 | blocks | R-0367, R-0775, R-0161 | A numeric default reaches only Rust's primitive types. `default = "0"` on a `Decimal` field, as in R-0119, doesn't compile |
| S4-2 | blocks | R-0181, R-0218, R-0212, R-0173 | Every `db_set`, `identity`, `generated`, `expr` or `deprecated` field needs `Default`, even under `no_default`. `morm::Timestamp` has no `Default`, so R-0181's own `created_at` can't compile |
| S4-3 | blocks | R-0120, R-0183, R-0168 | Two read columns can share a name. `from_row_named` then reads the wrong one |
| S4-4 | blocks (owner) | choice 12, R-1213 | The test-only `SqlType` block clashes at step 05, not 13, and neither step's text says so |
| S4-5 | blocks (owner) | R-0367, R-0166, R-0369 | Nullability and R-0367's check see only a bare `Option<..>`, so `OrDefault<Option<T>>` would be recorded `NOT NULL` |
| S4-6 | blocks | R-0181, R-0367 | `db_set` silently drops the field's value on insert. R-0367's error points users at it, and there's no loud README notice |
| S4-7 | blocks | rules "When a step is done" 5 | "Use this when" lines are missing for `Product::new(..)`, `Product::F` and the SQL constants |
| S4-8 | blocks | R-0223 | Nothing tests that the metadata is compiled only into `morm-mgr`, or that `--cfg morm_mgr` from outside turns it on |
| S4-9 | blocks (owner) | R-0127, R-0170, R-0326 | The owner's `<table>__CHK_<column>` contradicts R-0326's `__CHK_{table}_{name}__`, which the question didn't mention |
| S4-10 | nit | PR body | It says 10 model tests (there are 11), and question 2 says the naming has no check kind |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` (PR branch) | 1296 requirements, 335 test obligations, 2 problems: R-0127 and R-0169, the two owner questions, as the PR says. R-0170 passes on its `generated` and `identity` tags, though `check` isn't built (question 2) |
| `check_coverage.py` (PR branch) | 0 problems |
| `check_step_refs.py` | 213 pairs (110 read, 103 explained), 0 gaps, on the branch and on main |
| `decisions_by_step.py` | On the branch: 182 Decisions, 620 bindings, 0 gaps. On main at `c477d8c`: 184 Decisions, 624 bindings, **14 gaps**, all from "Step 04's questions (2026-12-10)". Its terms (`#[morm::columns]`, `<field>_<column>`, `NameKind::Check`, ..) aren't yet in steps 04 or 06. That's expected before the fix round writes the decision in, which the fix round must then do |
| `budget.py` | 60 steps, 0 over the cap. Step 04 at 21,147 (12%) |
| `git diff origin/main...origin/step-04-model-core -- plans/` | No plan file changed; `manifest.json` is untouched |
| CI on `d398a2b` | 36/36 green: 18 jobs each on the push and pull-request runs (coverage, fmt, clippy, unit, trybuild, doc, integration on 15 to 18 over TCP and Unix, pooler, msrv, features, ci) |
| Local, rustc 1.99.1 | `cargo test -p morm --lib model_tests`: 11 passed. `cargo test -p morm-macros`: passed |
| Local Postgres | `cargo test -p morm-tests --test models` on throwaway servers: Postgres 18.6, 2 passed; Postgres 17 (`/opt/pgsql-17`), 2 passed. Both servers were stopped and their data removed by the harness |
| Compile probes | A scratch crate downstream of `morm` and `morm-tests` at `d398a2b` (P1 to P3, cited below; not committed) |

## Findings

### S4-1 (blocks): a numeric default reaches only Rust's primitive types

- **IDs:** R-0367, R-0775, R-0161; R-0119 (`info`) shows the case.
- **File:** `crates/morm-macros/src/model_core.rs`, `literal_tokens`.
- **What's wrong:** R-0367 says the macro reads literal defaults, numbers among them, into `Default`. The expansion writes a number as a bare Rust literal (`0`, `1.5`). A bare literal types only as a primitive integer or float. `numeric` maps to `Decimal` (R-0035, R-0186), so R-0119's own field doesn't compile: `#[col(sql = "numeric(12,2)", default = "0")] pub price: rust_decimal::Decimal`. Nor does any other number type that isn't a primitive. rustc's help makes it worse by suggesting `default = Dec("0")`. Choice 7 says such a literal is "rustc's error, pointing at the `default`", but this is the one numeric type morm documents for `numeric`. The tests sidestep it: `model_tests.rs` declares `price: f64`.
- **Evidence:** probe P3 is a `Dec` type with `SqlType`, `Default` and `From<i64>`, used as `#[col(sql = "numeric(12,2)", default = "0")] pub price: Dec`. It fails with `E0308 expected Dec, found integer` at the `default`.
- **Fix:** write numbers through a hidden conversion that a type opts into, for example `morm::__private::DefaultLiteral` with `fn int(i128) -> Self` and `fn decimal(&'static str) -> Self`. morm implements it now for the primitive integers and floats, keeping today's range errors as compile errors where it can (for example a typed literal for primitives). Add a unit test on a non-primitive number type. Write into step 13's text that `Decimal` and `Numeric` implement it. Step 13 owns those types, and its Deliverables don't name this.

### S4-2 (blocks): fields `new` doesn't take need `Default`, and `Timestamp` has none

- **IDs:** R-0181, R-0218, R-0212, R-0173, R-0170, R-0168.
- **File:** `model_core.rs`, `default_value`, `new_values` and `reads`.
- **What's wrong:** `new` fills every field that isn't its argument with `default_value`. That is `Default::default()` for a `db_set`, `identity`, `generated` or `expr` field with no literal, and it's emitted even under `no_default`. `from_row` fills a `deprecated` field the same way. So each such field's type must implement `Default`. `morm::Timestamp` doesn't: it derives only `Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash` (`crates/morm/src/types.rs:9`). R-0181 names exactly this case: "Bases set it on `created_at` and `updated_at`", which are `Timestamp`s in R-0119 and R-0210. The error also says nothing useful: `the trait bound Stamp: Default is not satisfied`, pointing at the `#[model]` line. Every test uses `i64` or `Int8` for these fields, so none hits it.
- **Evidence:** probe P2 is a `Stamp` type like `Timestamp` (SqlType, FromSql, Serialize, no `Default`) in `#[model(no_default)] struct Note { #[col(pk, identity)] id: Int8, #[col(db_set, default = "now()")] created_at: Stamp }`. It fails with `E0277 Stamp: Default`, spanned at the `#[model]` line.
- **Fix:** implement `Default` for `morm::Timestamp` as the epoch, matching R-0368's "0 until inserted" for ids and nil for uuids. That's a trait impl on a frozen type, so `contracts.md`'s `Timestamp` line should say so. Also add a per-field bound check spanned at the field, so a type without `Default` gets an error naming the field and why. The doc comment on `#[model]` should say these fields' types need `Default`. Add a test with a `db_set` `Timestamp` field (`Timestamp` has no `SqlType` until step 13, so use a stand-in without `Default` for the error, and check `Timestamp::default()`).

### S4-3 (blocks): result columns can share a name

- **IDs:** R-0120, R-0183, R-0168.
- **File:** `model_core.rs`, `parse`'s duplicate check.
- **What's wrong:** "two fields use column" is checked only between stored columns (`col.stored() && other.stored()`). An `expr` field can be named like a stored column (`name = "total"`), or two `expr` fields can share a name. Each compiles, and `SELECT` returns two result columns with one name. tokio-postgres's `Row::try_get(&str)` takes the first column with that name, so `from_row_named` silently gives the second field the first field's value. That's a wrong read with no error.
- **Evidence:** probe P1, `Dup { #[col(pk)] id, total, #[col(expr = "\"total\" * 2", name = "total")] doubled, #[col(expr = "1", name = "x")] x1, #[col(expr = "2", name = "x")] x2 }`, compiles, and its `SELECT` is `"id", "total", ("total" * 2) AS "total", (1) AS "x", (2) AS "x"`.
- **Fix:** refuse a name used twice among all of a model's columns: stored, `expr` and `deprecated` alike. Add a unit test for an `expr` against a stored column and for two `expr`s.

### S4-4 (blocks, owner choice): choice 12's test-only `SqlType` block clashes at step 05

- **IDs:** choice 12; R-1213 (step 13); R-0186 and step 05's end-to-end check.
- **File:** `crates/morm/src/model_tests.rs:16-37`; INDEX "Step 04 built"; steps 05 and 13.
- **What's wrong:** `#[model]` needs `SqlType` on every field type, because `F`, the casts and `READ_AS` come from it (contract, choice 2). Only `&T`, `Option<T>`, `Vec<T>` and `[T]` have it on main. R-1213 ("`SqlType` for every type morm maps") is step 13's, so step 04 added test-only impls for `i64`, `i32`, `f64`, `bool` and `String`, and the record says "step 13 must delete that block". But step 05 depends on 04 and comes before 13 (13 depends on 05). Step 05's end-to-end check is "a model with every inferred type decodes rows from a real Postgres table", which needs `SqlType` for `i16`, `i64`, `String`, `Vec<u8>` and the rest before step 13 exists. Step 05's text doesn't mention `SqlType`, step 13's doesn't mention the block, and only INDEX's record does, naming the wrong step. Step 05 must either add its own scaffolding or bring R-1213 forward, and whichever it does, the first real impl for `i64` clashes with `model_tests.rs`.
- **Options:**
  - (a) Step 05 owns `SqlType` for R-0186's inferred types: cast, carrier, `READ_AS`, and `CARRIES` as each type's own column. Step 05's text gains a line that it deletes `model_tests.rs`'s block. Step 13's R-1213 keeps the wider `CARRIES` lists, the conversions, `Decimal`, `Numeric` and the rest.
  - (b) Keep R-1213 whole in step 13. Step 05 adds test-only impls for the types it tests too. Step 13's text names both blocks for deletion.
  - (c) Bring R-1213's primitive impls into step 04's fix round and delete the block now.
- **Recommendation:** (a). Inferring a column type from a Rust type *is* `SqlType::CAST`, so step 05 needs it anyway. It also leaves no scaffolding to remember.

### S4-5 (blocks, owner choice): wrappers aren't seen through

- **IDs:** R-0367, R-0166, R-0218; R-0369 (step 17), R-1208 (step 13).
- **File:** `model_core.rs`, `is_option`, `nullable`, `required` and R-0367's check.
- **What's wrong:** nullability, `new`'s arguments, `Default` and R-0367's exception all ask only whether the field's type is a bare `Option<..>`. R-0369 makes `morm::OrDefault<Option<T>>` the way to declare a nullable column with a default. R-1208 says morm's wrappers (`Option`, `OrDefault`, `WriteOnly`) take their inner type's `SqlType`. Once step 13 lets such a field compile, step 04's code will do four things wrong:
  - It records the column `NOT NULL` in the metadata, so migrations would build the wrong schema with no error.
  - It refuses a non-literal default such as `now()` under R-0367, though `OrDefault::Default` sends nothing.
  - It makes the field an argument of `new`.
  - It fills `Default` with `<OrDefault<_> as Default>::default()`, which doesn't exist.

  `WriteOnly<Option<T>>` (step 07's R-0230) gets the same nullability. Step 17's text says only "`OrDefault`" in its Deliverables, and nothing names `#[model]`'s side.
- **Options:**
  - (a) Step 04's fix round treats `morm::OrDefault<X>` and `morm::WriteOnly<X>` as `X` for nullability. `OrDefault<..>` counts as an R-0367 exception, because its `Default` state sends nothing, with `OrDefault::Default` in `Default` and `new`. R-0367's exception list gains `OrDefault<T>`.
  - (b) Write the same rule into step 17's text (R-0369) and step 07's (R-0230).
- **Recommendation:** (a). The rules are step 04's, the types are frozen already, and the metadata half would otherwise be silently wrong.

### S4-6 (blocks): `db_set` needs a loud README notice

- **IDs:** R-0181, R-0367.
- **File:** `README.md`; R-0367's error in `model_core.rs`.
- **What's wrong:** R-0367's compile error tells the user to "Mark the field `db_set` if Postgres always sets it". `db_set` then makes the insert ignore whatever the field holds: R-0181 says "the field's value is ignored", and `RETURNING` overwrites it. So a user who adds `db_set` only to make the error go away loses the values they set on insert, with no error. The owner's rule wants a loud notice for anything that silences a check. `keep_case` has one; `db_set` has only a "use this when" line.
- **Fix:** add a README notice beside `keep_case`'s, covering:
  - **What it does:** the column is never sent on insert, and Postgres's value is read back into the field.
  - **When it's right:** only when Postgres always sets the value, through a default, identity or trigger, and the app never chooses it.
  - **What you give up:** a value you set before `insert` is discarded.
  - **How to proceed:** for a value you sometimes set, use `Option<T>` with `not_null` (or `OrDefault`) instead.

### S4-7 (blocks): "use this when" lines for the generated public calls

- **IDs:** rules "When a step is done" 5; R-0212, R-0214, R-0216.
- **File:** PR body, "Use this when" lines.
- **What's wrong:** the PR lists lines for the attribute and every option, but none for the public items it generates: `Product::new(..)`, `Product::F`, and the constants `SELECT`, `GET`, `INSERT`, `DELETE`, `RETURNING` and `ORDER_BY` (contracts: "Macro-generated items are public API"). These lines are the input to step 50's README table. A nit would go to the backlog, which runs after step 50, so the lines would miss the README. That's why I grade this *blocks*.
- **Fix:** add a line each, from the reader's side. For example:
  - `Product::new(..)`: you build a row in code and want the compiler to ask for every field the database won't fill.
  - `Product::F.<field>`: a builder or `sql!` needs a column, checked at compile time.
  - The SQL constants: you run a model's statements yourself, such as in raw `tokio-postgres` or a test.

### S4-8 (blocks): R-0223's "compiled only into `morm-mgr`" is untested

- **IDs:** R-0223.
- **File:** `crates/morm/src/lib.rs` (`__model_meta!`), `crates/morm/src/model_tests.rs`.
- **What's wrong:** R-0223 has three rules: schema metadata, compiled only into `morm-mgr`, no model list. Only the first is tested, and only through morm's own `cfg(test)` arm of `__model_meta!`. Nothing shows the two arms a user actually meets:
  - An app build carries no `__MORM_META`.
  - A downstream crate built with `--cfg morm_mgr` gets it.

  `rules.md`: "A requirement that holds several rules needs tests for each of them".
- **Fix:** add a `trybuild` fail case reading `Purchase::__MORM_META` from a crate built normally. Add a CI step, or an integration test that runs `cargo` with `RUSTFLAGS=--cfg morm_mgr`, that reads a `morm-tests` model's metadata from outside morm. Tag both R-0223. The no-model-list rule is step 28's `use <crate> as _` and proof 10's, so it needs nothing here.

### S4-9 (blocks, owner choice): the owner's check name contradicts R-0326

- **IDs:** R-0127, R-0170 (`check`); R-0326, R-0327, R-0328 (step 06); R-0190 (step 05); R-1055 (step 56).
- **File:** INDEX "Step 04's questions (2026-12-10)" (2); PR body question 2.
- **What's wrong:** question 2 said "the `__UNQ_`, `__IDX_`, `__FK_` convention has no check kind". It does. Step 06's naming table has R-0326, "Check: `__CHK_{table}_{name}__` (new; python-morm has no convention for it)", with R-0327 (`{name}` is the given name or the column names joined by `_`) and R-0328 (the 63-byte shortening). The plan's other generated checks follow the same form: R-0190's `__CHK_{table}_{column}_range__` (step 05) and R-1055's `__CHK_{table}_{column}_enum__` (step 56). The owner chose option (a), `<table>__CHK_<column>`, which contradicts R-0326 and doesn't match R-0190 or R-1055. Step 04's agent couldn't have seen R-0326, because step 04's Reads don't name step 06. Moving `check` and R-0127's test to step 06, where `object_name` and R-0326 live, is sound either way. `NameKind` is `#[non_exhaustive]` (`crates/morm-core/src/names.rs`), so adding `Check` breaks nothing.
- **Options:**
  - (a) Keep the decision's move to step 06 and `NameKind::Check` through `object_name`, but name the constraint by R-0326: `__CHK_{table}_{column}__` for a column's `check`, shortened by R-0328.
  - (b) Keep `<table>__CHK_<column>`, and rewrite R-0326, R-0190 and R-1055 to match.
- **Recommendation:** (a). It's the convention the plan already approved, it matches the two other generated checks, and it changes no other requirement.

### S4-10 (nit): two statements in the PR body

- **File:** PR body.
- **What's wrong:**
  - "End-to-end result" says `model_tests` has 10 tests. It has 11 (`cargo test -p morm --lib model_tests`: 11 passed).
  - Question 2's premise is wrong (S4-9).
- **Fix:** correct both in the next body edit.

## Bearing on the owner's answers

Both questions were answered on main (`c477d8c`) while this review ran. Some points the fix round should carry:

- **`flatten` (question 1):** step 06's R-0144 already says "`flatten` remains for a nested reusable struct, as in `order.shipping.city`", and R-0141's `macro_rules!` mechanism is how `#[morm::columns]` can hand its fields to `#[model]`. The fix round should run each prefixed name `<field>_<column>` through the 63-byte and lowercase checks (R-0121, R-0128), and through S4-3's uniqueness check across flattened and plain columns. A flattened field also needs to work in `SELECT`'s order, `from_row`, `INSERT`, `Default`, `new` and the metadata. It needs a `trybuild` case where two embeddings of one struct don't collide, and one where a prefixed name goes over 63 bytes.
- **`check` (question 2):** see S4-9. The fix round edits step 06's text, so it should write the name by R-0326 unless the owner chooses (b).
- **Reads:** step 04's text still says R-0127 ("keep their `__UNQ_` style"). Once R-0127 moves, step 04 no longer relies on step 06's naming table. If anything about names stays in step 04, step 06's "Indexes / Names" section belongs in step 04's Reads.

## What holds

Requirement by requirement, apart from the findings above:

- **Names (R-0120 to R-0124, R-0128, R-0145, R-0146, R-0183, R-0184):** every table and column name is quoted, `"` doubled, in `TABLE`, `SELECT`, `GET`, `INSERT`, `DELETE`, `RETURNING`, `ORDER_BY` and `__MORM_AUTO_NOW`. An `expr` is the user's SQL and is left as written. Uppercase in `table`, `name` or a field's own name is refused with a message that says why and names `keep_case`. `keep_case` keeps the name exactly. A name over 63 bytes is refused, counting bytes, not characters (`é` × 32 tested). The default table name is snake_case. These are proven on Postgres 15 to 18 in CI and on 17 and 18 locally: `"order"`, `"type"`, and `"userID"` beside an unquoted `userid`.
- **Struct options (R-0149, R-0150, R-0156):** `ordering` gives `ORDER BY "a", "b" DESC`. An unknown column there is R-0224's check, in step 06's text. `was` is in the metadata. `no_default` drops `Default` and keeps `new` (`trybuild`).
- **Field options:**
  - `sql`, `default`, `pk` (composite, at most 12), `not_null`, `expr`, `generated`, `identity`, `deprecated`, `help` (falls back to the doc comment), `auto_now` (step 18's R-0360 consumes `__MORM_AUTO_NOW`), `db_set`, `name`, `keep_case` and `was` are each built and each tested for what it sends, reads, returns and records.
  - The contradictory combinations in choice 9 are refused with clear messages.
- **Generated items (R-0209, R-0211, R-0212, R-0214, R-0216, R-0218):** zero extra bytes (a `size_of` test); no `save` (`trybuild`). `F` holds per-column marker types (proof 8) with `By`, `Set` and `SetExpr` where they belong (`trybuild`, using step 03's `on_unimplemented` messages). `Default`, `new`, `Debug` and `Serialize` are generated, and `Serialize` leaves out `deprecated` fields. `Model` and `HasPk` are implemented, with `HasPk` absent without a key (T-0006).
- **Defaults (R-0367, R-0775):** the literal parser is careful: doubled quotes, signs, `.5`, `5.`, exponents, and `'a'::text` refused as a non-literal. A non-literal default on a non-`Option` field is refused unless `db_set`, `not_null` on an `Option`, or `no_default` (T-0011, unit tests). An `Option` field's `None` agrees with R-0366 and R-0369 (step 17): `None` on a defaulted column is left out of the insert.
- **T-0001, T-0006, T-0011, T-0022:** each tag exercises what it claims.
- **The agent's choices:**
  - 1 and 2: step 05's Deliverables name `from_row`, `from_row_named`, `from_row_as` and the markers on `F`. Step 13's R-1212 says `#[model]` calls `cast_name`, and R-1208 adds the `SqlType` check. Both later-step rewrites are named.
  - 3 to 11 and 13 are sound and contradict nothing in the plan, `contracts.md` or a decision. `ColumnMeta`'s new `identity` and `generated` fields are additions `meta.rs` allows. Making `serde` non-optional, with `std`, is a justified dependency change (R-0218), and `tests/tests/workspace.rs` records it.
  - 12: see S4-4.
- **README:** the `keep_case` notice has all four parts. Step 24's R-0222 owns the empty `impl Hooks`, so not emitting one here is right.

## Cleanup

My scratch is inside my worktree, `.claude/scratch/`: a detached worktree of the PR branch, the probe crate and a target directory. Throwaway Postgres ran under `~/.claude/scratch/s04r1`, because the worktree path is too long for a Unix socket. All of it is removed when this review is pushed.
