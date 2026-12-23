# Step 07, review 1 (deep)

PR #30, branch `step-07-views`, head `5b028a1`, against `origin/main` `ecf9731`. Independent reviewer; I didn't write the step. Scope: the whole PR (`git diff origin/main...origin/step-07-views`, 27 files), read against `rules.md`, `contracts.md`, `steps/07-views.md` and proof 1 in `proofs.md` on the PR branch, and INDEX's Decisions entries "Step 07 built (2026-12-24)" and "Step 07's questions (2026-12-24)" and the PR body on `origin/main`. The owner's answers to the PR's two questions are not re-decided here. `plans/models/` was not read.

## Summary

The step is mostly built as written: each view is a real struct with its own `F`, `SELECT`, readers, `Debug`, `Serialize` and `From<Model>`; hidden fields are absent from the struct and `F`; `fields`, `input` and `patch` are allow-lists; unknown, repeated and differently-cased keys, sequences and integer keys past the list are refused; `Missing`, `Set(v)` and `Set(None)` reach Postgres as the table says on an ordinary `NOT NULL` or nullable column; a secret never reaches `Serialize` or `Debug`; derived `Debug`, `Serialize` and `Deserialize` are refused. Model `Debug` and `Serialize` moved out of `model_core` with no loss: step 04 to 13's tests pass unchanged and `deprecated` handling is kept.

Five blocking findings remain: a secret's value is echoed in `Deserialize` errors (S7-1), a crafted timestamp in a request body panics (S7-2), `null` on a `not_null` column passes a patch view (S7-3), a JSON float silently loses digits in a `Decimal` field (S7-4), and the `Deserialize` probe misses a `'static`-only impl (S7-5). S7-6 is the step-text follow-through for choice 12 and the `OrDefault` note, which the owner already directed. Four nits go to the backlog.

## Checks

- `check_coverage.py --step 07 --code crates tests benches fuzz .github`: `1306 requirements, 340 test obligations, 0 problems`. Plain: the same.
- `check_step_refs.py`: 0 gaps. `budget.py`: 60 steps, 0 over the cap. `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- `manifest.json`: unchanged by the PR (no new or changed IDs), so no INDEX entry is needed for it.
- CI on `5b028a1`: both runs (push and pull_request) green on every job: fmt, clippy, unit, trybuild, doc, coverage, msrv, features, old-server, integration on 15 to 18 over TCP and Unix sockets, pooler 15 to 18, standby 15 to 18.
- The end-to-end test, `cargo test -p morm-tests --test views`, rerun here on a throwaway PostgreSQL 18.6: passes. Only 18 is installed locally; 15 to 17 rest on CI.
- Merging: `git merge-tree` of `origin/main` (`ecf9731`) with the PR head has no conflicts, and neither does the PR head with step 28's PR #29 (`step-28-manifest`, `6c3a7c9`). PR #29 adds no derive, `secret` or view the PR's refusals would trip.
- Probes in this review were throwaway unit tests on rustc 1.99.1 (the MSRV), deleted afterwards. Each finding gives its output.

## Findings

### S7-1 (blocks): a secret's value is echoed in `Deserialize` errors

- **IDs:** R-0175, R-0244, R-0758 (and R-0157 for `#[model(deserialize)]`).
- **File:** `crates/morm-macros/src/views.rs`, `deserialize()`: every field, a `secret` one included, is parsed with `MapAccess::next_value::<#ty>`, so serde's own error text for a bad value goes out unchanged.
- **What's wrong:** serde_json's type and range errors quote the value. A client that sends the right secret in the wrong shape gets it back in the error, and a server that logs parse errors, as most do, writes the secret to its logs. The brief and R-0175 say a secret never appears outside the field; the README says `#[col(secret)]` keeps it out of "JSON or logs".
- **Evidence:** `UserIn`/`UserPatch` with `#[col(secret)] password: String` and `#[col(secret)] pin: i32`, and a `#[model(deserialize)]` `Tok` with a secret `token: String`:
  - `{"password": 12345678, ..}` → `invalid type: integer `12345678`, expected a string at line 1 column 31` (input and patch alike)
  - `{"pin": "hunter2", ..}` → `invalid type: string "hunter2", expected i32 ...`
  - `{"pin": 99999999999, ..}` → `invalid value: integer `99999999999`, expected i32 ...`
  - `{"pin": 1.5, ..}` → `invalid type: floating point `1.5`, expected i32 ...`
  - `Tok` with `"token": 4242` → `invalid type: integer `4242`, expected a string ...`
- **Would it:** mislead a user and expose a secret in logs or response bodies.
- **Fix:** parse a `secret` field through a hidden seed (`__private::SecretSeed::<T>(name)`, with `next_value_seed`) that calls `T::deserialize` and, on any error, returns one that names the field and nothing from the value, such as ``invalid value for the secret field `password` ``. Use it in input, patch and `#[model(deserialize)]`. Test each wrong form above, plus a string for a `Range` or `Timestamp` secret, and assert the error doesn't contain the value.

### S7-2 (blocks): a timestamp in a request body can panic the parser

- **IDs:** R-0241 (a request body parses into an `input` view), choice 10.
- **File:** `crates/morm/src/types.rs`, `parse_rfc3339`: it checks bytes 0, 3, 6, 9 and 12 of the text after the year, then slices `&rest[13..15]` and `&rest[15..]` by byte index. Byte 14 can start a two-byte UTF-8 character, so 15 isn't a char boundary and the slice panics.
- **What's wrong:** untrusted input panics instead of returning an error. In a web server that's the handler task gone, or the process with `panic = "abort"`. `contracts.md` holds the same rule for composite parsing ("bad input is an error, never a panic").
- **Evidence:** `serde_json::from_str::<Timestamp>("\"2026-05-01T12:00:0\u{e9}Z\"")` → panic: `end byte index 15 is not a char boundary; it is inside 'é' (bytes 14..16 of string)`, at `crates/morm/src/types.rs:208:74`.
- **Would it:** make the library behave wrongly on any `input` or `patch` view, or `#[model(deserialize)]` model, with a `Timestamp` field.
- **Fix:** refuse a non-ASCII string first (`if !s.is_ascii() { return Err(BAD) }`: RFC 3339 is ASCII), or parse on `as_bytes()` throughout. Test a multi-byte character at each slice boundary, and add a short fuzz-style loop over random byte strings asserting no panic.

### S7-3 (blocks): `null` on a `not_null` column passes a patch view

- **IDs:** R-0251, R-0248.
- **File:** `crates/morm-macros/src/views.rs`, `view()`/`view_items()`: a patch field's type is `Patch<#emit_ty>`, so an `Option<T>` field marked `#[col(not_null)]` (R-0166: NOT NULL in the database, filled by a default) becomes `Patch<Option<T>>`.
- **What's wrong:** R-0251 says `null` on a NOT NULL column is "rejected while parsing", and R-0248 types a NOT NULL column's patch field as `Patch<T>`. Here `null` parses as `Set(None)`, which step 18's `.apply()` would send as NULL and Postgres would refuse with 23502 at run time, or which would be taken as "use the default" (R-0369). Either way the parser accepts a body the plan says it refuses.
- **Evidence:** `#[col(not_null, default = "0")] pub n: Option<i32>` with `#[view(pub StockPatch, patch = "n")]`: `serde_json::from_str::<StockPatch>(r#"{"n": null}"#)` → `Ok(StockPatch { n: Set(None) })`. No test covers a `not_null` field in a view.
- **Would it:** make the library behave wrongly: a bad body gets past parsing, against R-0251.
- **Fix:** a patch view's field for a `not_null` column is `Patch<T>`, the field's inner type, so `null` is refused while parsing as it is for a plain `T`. Its reader reads `T`, which the NOT NULL column always holds. `From<Model>` maps the model's `None` (the default, not yet written) to `Missing` and `Some(v)` to `Set(v)`. An `input` view keeps `Option<T>`, where a missing key or `null` means "use the default" on insert (R-0369). Test both, and add a trybuild or unit check that the patch field's type is `Patch<T>`.

### S7-4 (blocks): a JSON float silently loses digits in a `Decimal` field

- **IDs:** R-0241, R-0157 (with R-0425's rule that floats can't hold decimal fractions exactly), choice 10.
- **File:** `crates/morm-macros/src/views.rs`, `deserialize()`: a `Decimal` field parses through rust_decimal's own serde `Deserialize` (`serde` feature, `crates/morm/Cargo.toml`), which takes a JSON number as an `f64`.
- **What's wrong:** choice 10 refuses a JSON float for `Numeric` "since it may already have been rounded", but `Decimal`, the default type for `numeric` (R-0052), still takes one. A body's `12345678901234567.89` is stored as `12345678901234568` with no error. That breaks the brief's "nothing silently drops or changes a value" and R-0425's reason for refusing floats on `numeric`.
- **Evidence:** `serde_json::from_str::<morm::Decimal>("12345678901234567.89")` → `Ok("12345678901234568")`; `"0.1"` → `Ok("0.1")`, so the loss shows only on long values and goes unseen in tests.
- **Would it:** lose data: a changed amount is written to the database.
- **Fix:** parse `Decimal` fields as `Numeric` does: a string exactly, or a JSON integer, and refuse a float. rust_decimal's impl can't be replaced, so have the macro parse every field through a hidden `__private::Body::<#ty>` seed. Its inherent impl for `Body<Decimal>` (and `Option<Decimal>`, and lists of either) takes the strict path, and a trait default uses plain `Deserialize`, the same inherent-or-trait trick `DeserializeProbe` uses, so type aliases resolve. Test a float refused, and a string and an integer accepted, in an `input` view, a `patch` view and `#[model(deserialize)]`.

### S7-5 (blocks): the `Deserialize` probe misses an impl for `'static` only

- **IDs:** R-0754, R-0241, choice 9.
- **File:** `crates/morm/src/values.rs`, `impl<T: for<'de> serde::Deserialize<'de>> DeserializeProbe<T>`.
- **What's wrong:** the probe asks for `Deserialize` for every lifetime, so `impl serde::Deserialize<'static> for Note` makes `DESERIALIZE` false. The model compiles with a hand-written `Deserialize`, and `serde_json::from_str::<Note>(&'static str)` (or a leaked buffer) parses into it. The PR body and the macro docs say a hand-written impl is a compile error.
- **Evidence:** a `#[model(table = "notes")] struct Note` with `impl serde::Deserialize<'static> for Note` compiled, and `serde_json::from_str::<Note>("1")` ran (rustc 1.99.1).
- **Would it:** mislead a user, in a narrow case: the docs' guarantee has a hole.
- **Fix:** bound the inherent impl on `T: serde::Deserialize<'static>`. Every impl general over `'de` satisfies it, and a non-generic struct can only add one for `'static`. Add the `'static` impl to `tests/ui/fail/view_deserialize_only_input_and_patch.rs`.
- **The brief's question, choice 9:** with that fix, the probe holds on the MSRV: CI's `msrv` job and the local probes ran rustc 1.99.1, and the inherent-const-over-trait-default lookup works there. On generics: `model_core` refuses a generic model ("a model can't be generic") and a generic `#[morm::columns]` set, and views take no generics, so no generic case arises. The const can't name a type parameter, but none exists.

### S7-6 (blocks): choice 12 and the `OrDefault` note aren't in the owning steps' text

- **IDs:** R-0243 (step 07), R-0172 and R-0362 (step 18), R-1301 and T-0337 (step 17).
- **Files:** `plans/plan-approved/steps/18-updates.md`, `17-inserts.md`.
- **What's wrong:**
  - **R-0243's `version` clause.** `rules.md` says a requirement holding several rules needs a test for each. Step 07's `protected()` refuses a `version` column by its `#[col]` key, but no step has that key yet (it's refused as unknown), so the clause has no test. Step 18 owns `#[col(version)]` (R-0172, R-0362). R-0362 says only "because `patch` can't list it", which doesn't make step 18 test that `input` or `patch` listing a `version` column is a compile error. So no step's text owns the test.
  - **`OrDefault` in views.** Step 17 owns `OrDefault`'s serde (R-1301, T-0337). Its text covers "a model's `Deserialize`, where it has one" and a `#[morm::columns]` set's, but not an `input` or `patch` view's. It doesn't say what a missing key means for an `input` view's `OrDefault` field, or what a `patch` view's `OrDefault` field is: `Patch<OrDefault<T>>`, which would need a JSON form for `Default`, or `Patch<T>`. It doesn't say an `input` view with an `OrDefault` field compiles from step 17 either.
  - The owner's "Step 07's questions" entry already directs the fix round to make these steps say so. This finding records that their text doesn't yet.
- **Would it:** leave a requirement's rule untested, and leave step 17 to improvise a view's `OrDefault` shape.
- **Fix:**
  - **Step 18:** add a sentence to R-0362 and a trybuild obligation (new T- ID from T-0341): `input` and `patch` listing a `#[col(version)]` column is a compile error, tagged R-0243.
  - **Step 17:** extend R-1301, T-0337 and the "Reads" list as needed: an `input` view's `OrDefault` field reads a missing key as `OrDefault::Default`, and its `Serialize` leaves the key out while it's `Default`.
  - **A patch view's `OrDefault` field** needs a design choice, which goes to the owner:
    - (a) it's `Patch<T>` by `T`'s nullability, since a patch never asks for the column's default;
    - (b) it's `Patch<OrDefault<T>>`, with a JSON form for `Default`.
  - **Recommendation:** (a). It keeps R-0247's three states, needs no new JSON form, and a client that wants the default can't name it in a patch anyway.

### S7-7 (nit): an unbounded `Range` side takes an inclusive flag and drops it

- **ID:** R-0241 (choice 10). **File:** `crates/morm/src/types.rs`, `Range`'s `Deserialize`.
- **What's wrong:** `{"lower": null, "lower_inclusive": true, ..}` parses as `Unbounded` and the `true` is dropped. `Serialize` never writes it, and Postgres treats an infinite bound as exclusive anyway, so no stored value changes. But the input isn't one `Serialize` writes and could be refused. `lower > upper` passes too, and Postgres refuses it at write.
- **Evidence:** `{"lower":null,"upper":null,"lower_inclusive":true,"upper_inclusive":true}` → `Ok(Bounds { lower: Unbounded, upper: Unbounded })`.
- **Fix:** refuse `*_inclusive: true` beside a `null` bound.

### S7-8 (nit): R-0228's third reader, `from_row_as`, has no test on a view

- **ID:** R-0228. **Files:** `tests/tests/views.rs`, `crates/morm/src/views_tests.rs`.
- **What's wrong:** each view gets `from_row`, `from_row_named` and `from_row_as`. The tagged tests run the first two only. `from_row_as` shares `crate::expand::read` with the model's, and nothing wrong was seen.
- **Fix:** read a view through `Decoders::from_slots` in `tests/tests/views.rs`.

### S7-9 (nit): the PR body claims a test of a derive above `#[model]`, which the tests can't run

- **Records:** the PR body ("a const assertion refuses a `Deserialize` the macro can't see (a derive written above `#[model]`, ...)").
- **What's wrong:** the tests crate's `serde` has no `derive` feature. `#[derive(serde::Deserialize)]` in `tests/ui/fail/view_deserialize_only_input_and_patch.rs` sits below `#[model]`, and it fails with E0433 as well as the macro's message. No derive above `#[model]` is compiled anywhere. The hand-written impls exercise the same probe, so the claim holds by the same mechanism, but the PR body says more than the tests show.
- **Fix:** say "a hand-written impl (or a derive above `#[model]`, which reaches the same check)" in the PR body.

### S7-10 (nit): the PR body's probe claim needs S7-5's caveat until the fix

- **Records:** the PR body, choice 9: "a const assertion (`DeserializeProbe`, checked on rustc 1.99.1) refuses one the macro can't see".
- **What's wrong:** true except for a `'static`-only impl (S7-5).
- **Fix:** the fix round's summary notes S7-5's bound change.

## Requirement by requirement

| ID | Built | Tests |
|---|---|---|
| R-0157, R-0245 | yes; README loud notice and macro docs | `deserialize_opts_a_full_model_in_for_trusted_data`, `repo_policy`; see S7-1, S7-4 |
| R-0175, R-0758 | `Serialize` never writes a secret, on models and every view | unit tests; S7-1 leaks it through `Deserialize` errors; the schema clause is the owner's answer 2 |
| R-0226, R-0228 | yes | unit tests and Postgres test; S7-8 |
| R-0227, R-0239 | the plan's examples compile under `deny(warnings, missing_docs)` (`groups =` is step 08's) | `ui/pass/views_compile_without_warnings.rs` |
| R-0229, R-0753 | absent from the struct and `F`; a `read_hide`-only field is a `WriteOnly` with no reader, `Debug` or `Serialize`, so `user.password` can't be read as its value | `ui/fail/view_hidden_fields.rs` |
| R-0230 | yes (`for_write` is the doc-hidden accessor a write needs, as before) | unit and ui tests |
| R-0232, R-0233 | yes | `ui/fail/view_narrowing_and_visibility.rs` |
| R-0234 | named decoding ignores extra columns | Postgres test, `SELECT *` and a reordered list |
| R-0238, R-0240 | yes | unit tests |
| R-0241, R-0242, R-0754, T-0018, T-0068 | only `input`/`patch` views parse; unknown, repeated and differently-cased keys, sequences and out-of-list integer keys are refused | unit, ui and Postgres tests; S7-5 |
| R-0243, T-0019 | each kind but `version` refused and tested | S7-6 |
| R-0244 | `WriteOnly` in `input`, `Patch<WriteOnly>` in `patch` | tests; S7-1 |
| R-0247, R-0249 to R-0251 | yes for plain and `Option` fields, stored as decided on PG 18 here and 15 to 18 in CI | S7-3 for `not_null` |
| R-0258, R-0260 to R-0262, T-0020 | yes; a derive above `#[model]` conflicts (E0119) | unit and ui tests |
| R-0265 | README section, plainly | `repo_policy` |

**Earlier steps' code:**
- **Debug and Serialize** moved out of `model_core`: same field set, `deprecated` still left out of `Serialize`; steps 04 to 13's tests are unchanged and green.
- **`WriteOnly`'s representation** (choice 5) keeps the contract's public shape (`new(T)`, no `Debug`). The one caller of `for_write` is step 07's, and `field_value!(impl<V> WriteOnly<V>)` is unaffected.
- **`Deserialize` for `Timestamp`, `Range` and `Numeric`** is new and leaves their `Serialize`, `ToSql` and `FromSql` untouched; S7-2 and S7-7 are in it.

**The agent's choices:**
- **Choices 1 to 4, 6, 7, 8 and 11** are sound and contradict nothing in the plan, `contracts.md` or a decision.
- **Choice 9** has the S7-5 gap.
- **Choice 10** is sound for `Numeric` but leaves `Decimal` open (S7-4).
- **Choice 12 and the `OrDefault` note:** S7-6 says which step owns each (18 and 17), and that neither text says so yet.

**README:** the loud notice for `#[model(deserialize)]` has all four parts. The "Views and secrets" section and its "use this when" lines cover every new option. `secret` in that section promises "never in JSON or logs", which S7-1 currently breaks.

## Is PR #30 ready apart from the owner's answers?

No. S7-1 to S7-6 block. S7-1 to S7-4 would make the library leak a secret, panic, accept a body the plan refuses, or store a changed value. S7-5 misleads in a narrow case. S7-6 is step text the owner already directed. S7-6's patch-view `OrDefault` shape is a design question for the owner, with recommendation (a). The nits S7-7 to S7-10 go to the backlog.
