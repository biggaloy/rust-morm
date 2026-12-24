# Step 07, review 2 (check)

PR #30, branch `step-07-views`, head `6e2f104`, against `origin/main` `fe4943f`. Independent reviewer; I didn't write the step. This is review 2 under "Review cap": a check of fix rounds 1 and 2 (`git diff 5b028a1 origin/step-07-views`, 23 files), not a second deep review. Read against `rules.md`, `steps/07-views.md` and the changed text of steps 17, 18, 23 and 26 on the PR branch, and on `origin/main` review 1, INDEX's Decisions from "Step 07 built" to "Step 07's fix 1 questions", `briefs/step-07-fix-1.md` and `-fix-2.md`, and the PR body. Settled owner decisions and the queued nits S7-7 and S7-8 are not raised again. `plans/models/` was not read.

## Summary

Review 1's six blocking findings and the owner's four answers are built as decided, with one gap left in S7-4: two of the column shapes a `Decimal` can take still parse a JSON float through rust_decimal's own `Deserialize`, so digits are lost without an error (S7-11). Everything else checked holds: no secret value reaches an error, `Debug` or `Serialize`, a set can't hold a secret or a column a body mustn't set, the every-field `Body::<T>::SEED` path parses every other type exactly as before, and the changed plan text says what the code does or what the later step must build. One blocking finding, no nits.

## Checks

- `check_coverage.py --step 07 --code crates tests benches fuzz .github`: `1307 requirements, 342 test obligations, 0 problems`. Plain: the same.
- `check_step_refs.py`: 0 gaps. `budget.py`: 60 steps, 0 over the cap. `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps (PR branch's INDEX).
- CI on `6e2f104`: both runs (push and pull_request) green.
- `cargo test -p morm-tests --test views` on a throwaway PostgreSQL 18.6 at the PR head: all three tests pass (`request_bodies_parse_into_views_and_rows_read_back_through_them`, `a_flattened_set_parses_as_a_nested_object`, `a_set_and_a_not_null_option_write_and_read_back_through_views`). Only 18 is installed here; 15 to 17 rest on CI.
- Merging: `git merge-tree` of the PR head with `origin/main` (`fe4943f`) is clean, and so is the PR head with step 28's PR #29 (`step-28-manifest`, `16529c4`). With both merged into `origin/main` locally (not pushed): `check_coverage.py` (both forms) 0 problems, `decisions_by_step.py` 352 Decisions, 957 bindings, 0 gaps, `check_step_refs.py` 0 gaps, `budget.py` 0 over the cap (step 41 at 100%, under the cap), `cargo test --workspace --lib` and `cargo test -p morm-tests --test repo_policy` pass.
- Probes in this review were throwaway unit tests in `crates/morm/src/views_tests.rs`, deleted afterwards. S7-11 gives the output.

## Review 1's findings and the owner's answers

| Finding or answer | Fixed as decided | Notes |
|---|---|---|
| S7-1 secret echoed in errors | yes | `SecretSeed` replaces every error inside the value, syntax errors included (choice 13); input, patch and `#[model(deserialize)]`, 15 shapes tested. A secret `Decimal` takes `SecretSeed(Body::<T>::SEED)`, so it's strict and redacted. Key errors (unknown, duplicate, missing) name keys only. |
| S7-2 timestamp panic | yes | `is_ascii` before any slice; the review's input, every position, and the sweep. |
| S7-3 `null` on `not_null` in a patch | yes | `Patch<T>` in a patch view, also through a type alias (`<T as NotNullOption>::Inner`, probed: a float is still refused through `Body`'s inherent `SEED` after the projection); readers and `From<Model>` map `None` to `Missing`; `input` keeps `Option<T>`. |
| S7-4 float into `Decimal` | partly | the ten shapes listed in choice 14 are strict; two more aren't, see S7-11. |
| S7-5 `'static`-only impl | yes | the probe bounds on `Deserialize<'static>`; the impl is in `ui/fail/view_deserialize_only_input_and_patch.rs`; CI's `msrv` job is green. |
| S7-6 and `OrDefault` (a) | yes | R-0362 and T-0342 (step 18), R-1301 and T-0337 (step 17), `Patch<T>` by `T`'s nullability. |
| Question 1 (b), sets as nested objects | yes | see below. |
| Question 2, then Q4 (b), request schemas | yes | R-0175, R-0259, R-0483 and T-0341 agree: listed with `writeOnly` and no value only in an `input` or `patch` view's request schema, never in a response schema or a model's or another view's. |
| Q3 (a), a secret in a set | yes | refused at the key with its own message (`model_core.rs`, `parse_col`); unit test and `ui/fail/view_options_are_checked.stderr`. |

**Column sets (R-1307, choices 16, 17, 19):**
- Unknown and repeated keys inside the nested object are refused by the same `FieldSeed` and duplicate check as at the top level; a missing key is `None` for an `Option` and an error otherwise in `input` and `#[model(deserialize)]`, as at the top level. In a `patch` view every key must be present (choice 16), which R-1307 states; `null` on a `not_null` `Option` set field is refused.
- No hidden or protected column can be set through the nested object: a set's fields take only `sql`, `default`, `not_null`, `name`, `keep_case`, `help` and `was` (no `pk`, `identity`, `generated`, `expr`, `version`, `auto_now`, `deprecated` or `secret`), a `#[col(flatten)]` field only `flatten`, `name` and `was`, sets don't nest, and `check_input` now refuses a set whose flattened column is `created_at` or `updated_at` (`ui/fail/view_protected_columns_in_input_and_patch.rs`).
- A set with no `secret` field means nothing in its `Debug`, `Serialize` or `Deserialize` can show one.

**`Body::<T>::SEED` (choice 14) for other types:** `PlainSeed<T>` calls `T::deserialize`, which is what `next_value::<T>` did, and the only inherent `SEED`s are the `Decimal` shapes under the `decimal` feature, so every other type parses as before. Steps 04 to 13's unit and integration tests are unchanged and green.

**Choices 13 to 23** are sound and contradict nothing, except that choice 14's list of shapes is incomplete (S7-11).

**The changed and new IDs:** R-1307, T-0341, T-0342, R-0175, R-0259, R-0362, R-0483, R-1301 and T-0337 say what the code does (R-1307, R-0175's `Debug` and JSON output) or what step 17, 18, 23 or 26 must build, and nothing more. `manifest.json` and `coverage.md` match the step files.

**Nothing earlier regressed**: steps 04 to 13's tests pass unchanged, and a `#[model(deserialize)]` model with a flattened set, refused before, now parses it as the owner decided.

## Findings

### S7-11 (blocks): a `Decimal` range in a list still takes a JSON float and loses digits

- **IDs:** R-0241, R-0157 (S7-4, choice 14).
- **File:** `crates/morm/src/values.rs`, `exact_body!`: it lists ten shapes, but a model field can also be `Vec<Option<Range<Decimal>>>` or `Option<Vec<Option<Range<Decimal>>>>` (a `numrange[]` with NULL elements: `Vec<T>` and `Option<T>` are `SqlType` for any `SqlType` `T`, and `Range<Decimal>` is one). Neither has an inherent `Body` `SEED`, so `Body::<T>::SEED` falls back to `PlainBody`, rust_decimal's own `Deserialize`, which reads a JSON number as `f64`.
- **What's wrong:** the README says "A JSON number with a fraction is refused", and the macro docs and the PR body say a `Decimal` refuses a JSON float wherever a body is parsed. For these two shapes it's taken and rounded.
- **Evidence:** a model with `pub bands: Vec<Option<crate::Range<crate::Decimal>>>`, in an `input` view, a `patch` view and under `#[model(deserialize)]`, given `{"bands": [{"lower": 12345678901234567.89, "upper": null, "lower_inclusive": true, "upper_inclusive": false}], ..}`:
  - input: `Ok([Some(Bounds { lower: Included(12345678901234568), upper: Unbounded })])`
  - patch: `Ok(Set([Some(Bounds { lower: Included(12345678901234568), upper: Unbounded })]))`
  - model: `Ok([Some(Bounds { lower: Included(12345678901234568), upper: Unbounded })])`
  - The same model's `Option<Decimal>` alias field and `not_null` `Option<Decimal>` set field refuse the float, so the gap is only in the list.
- **Would it:** lose data: a changed amount is written to the database, with the docs saying it can't be.
- **Fix:** add `Vec<Option<Range<Decimal>>>` and `Option<Vec<Option<Range<Decimal>>>>` to `exact_body!` (`ExactShape` already covers them through its `Option` and `Vec` impls). So the list can't fall behind again, test every shape a `numeric` and a `numrange` column take (the six of `decimal_probe!` and the six range ones) in an `input` view, a `patch` view and `#[model(deserialize)]`, each refusing a float and taking a string and an integer; and correct choice 14's list in the PR body.

## Is PR #30 ready to merge?

No: S7-11 blocks. It's a two-line fix with a test, and changes no plan text. Everything else review 1 raised, and the owner's answers, are built as decided, CI is green, and the PR merges cleanly with `origin/main` and beside PR #29.
