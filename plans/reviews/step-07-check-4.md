# Step 07, focused check 4 (fix 3)

PR #30, branch `step-07-views`, head `6afd174`. Scope: `git diff 6e2f104 origin/step-07-views` (`values.rs`, `lib.rs`, `views_tests.rs`), against review 2's S7-11, INDEX Decisions "Step 07's review 2 choice", `plans/briefs/step-07-fix-3.md` and the PR body's "Fix 3" (choices 24 to 26). Checked 2026-12-24.

S7-11 is fixed as the owner decided: one generic impl gives every `Option`, `Vec` and `Range` nesting around a `Decimal` the strict path, and the guard can't refuse a field type that should parse. One blocking finding is left, in step 17's text: R-1301 and T-0337 don't make `OrDefault<T>` strict on every path a model's or a set's `Deserialize` takes (choice 26). No nits.

## Checks

- `check_coverage.py --step 07 --code crates tests benches fuzz .github` and plain: 1307 requirements, 342 test obligations, 0 problems. `check_step_refs.py`: 0 gaps. `budget.py`: 60 steps, 0 over the cap. `decisions_by_step.py`: 338 Decisions, 923 bindings, 0 gaps.
- CI on `6afd174`: both runs (push and pull_request) green. The runs on `de1c221` were cancelled because a newer commit replaced them.
- Merging: GitHub reports PR #30 `MERGEABLE`, `CLEAN`. `git merge-tree` of `origin/main` (`0e73a1f`) with `step-07-views` merges cleanly. It also merges cleanly on top of `origin/main` merged with PR #29's head `b926dfd`, so either PR can go first.
- Probes: I added a throwaway test module to my local copy of the PR head, ran it with `cargo test -p morm --lib --features decimal`, then deleted it. Nothing was pushed.

## S7-11 as decided

- **By construction:** `impl<T: ExactShape> Body<T> { const SEED: ExactSeed<T> }` replaces the list of shapes. `ExactShape` covers `Decimal`, and `Option<T>`, `Vec<T>` and `Range<T>` over any `ExactShape`. `Patch<T>` parses `T` through the same `Body` (its `store` is `T`), as do a `not_null` `Option` patch field (`<.. as NotNullOption>::Inner`, which normalises to the concrete type), a `secret` field (inside `SecretSeed`) and every field of a set (the same `seed_for`). Models and sets can't be generic, so `Body::<T>` always gets a concrete type, and an alias resolves to its real type.
- **Shapes the tests don't cover, probed in an `input` view, a `patch` view and `#[model(deserialize)]`:**
  - An alias `type Amt = Option<Vec<Option<Range<Decimal>>>>` at the top level.
  - `type D = Decimal`.
  - A `secret` `Decimal`.
  - A top-level `not_null` `Option<Decimal>`.
  - A flattened set holding both `Option<Vec<Option<Range<Decimal>>>>` and the `Amt` alias, in the patch view too.
  - `Option<Option<Decimal>>`.

  Each refused `12345678901234567.89` and `0.5` sent as JSON floats. The secret field gave its own message, which never shows the value. A string was read exactly: `12345678901234567.89`, and `0.1234567890123456789012345678` into the secret field. `null` on the `not_null` patch field was refused.
- **No other field type holding a `Decimal` exists:** `Box<Decimal>`, `Arc<Decimal>`, `Cow<'static, Decimal>` and `[Decimal; 2]` fail to compile as fields (not `SqlType`). `Vec<Vec<Decimal>>` fails too ("a list of lists isn't a parameter or field type"). The only `SqlType` impls over a type parameter are `Option`, `Vec`, `[T]`, `&T`, `Range` and morm's `OrDefault` and `WriteOnly`. `[T]` and `&T` can't be parsed. `WriteOnly` has no `Deserialize`: a secret field parses its inner type and wraps it afterwards. That leaves `OrDefault`, which has no `Deserialize` until step 17 (see S7-12).

## The guard (choice 24)

- **It can't refuse a type that should parse.** It fires only when every path in `type_name::<T>()` has its root in `core`, `alloc`, `std`, `morm`, `morm_core` or `rust_decimal`, and one path is `rust_decimal::…::Decimal`. Any type from the application (`app::Money<Decimal>`, `Vec<app::Money<..>>`) or another crate (`serde_json::Value`) is left alone. Every such type that can be a model field is an `ExactShape` and never reaches `PlainSeed`, so the guard can only fire on a morm bug. Its message ("…this is a morm bug, please report it") is accurate and names the type.
- **It can't miss a `Decimal` shape built from std, morm or rust_decimal types.** The real names are `core::option::Option<alloc::vec::Vec<core::option::Option<morm::types::Range<rust_decimal::decimal::Decimal>>>>` and `morm::values::OrDefault<rust_decimal::decimal::Decimal>` (probed). Both trip it. The unit test also checks names built by the compiler, so it fails if `type_name`'s spelling stops naming the crates.
- **`bypasses_exact` in `__private` is safe to expose.** It's a `#[doc(hidden)]` pure function from `&str` to `bool`, with no state, no side effects and nothing secret. Only the unit test reaches it through `__private`.

## No other type parses differently

- Without the `decimal` feature nothing changed.
- With it, a type that isn't an `ExactShape` still gets `PlainBody`'s seed: `String`, `Option<Vec<i64>>`, `Range<i32>` and `Numeric` are asserted in the unit test. `Range<T>`'s impl requires `T: ExactShape`, so `Range<i32>` isn't affected. The guard returns `false` for any name without `rust_decimal::…::Decimal`.
- Two `Decimal` shapes parse differently, as intended. `Vec<Option<Range<Decimal>>>` and `Option<Vec<Option<Range<Decimal>>>>` are now strict (S7-11). An `OrDefault<Decimal>` that reached the plain path would now be refused rather than rounded, but it can't be a field yet.

## Choice 26 and step 17

R-1301's last sentence reads: "An `OrDefault` around `Decimal`, in each shape a view's `Deserialize` parses strictly, refuses a JSON float and takes a string or an integer". T-0337 tests only "an `OrDefault<Decimal>` field in an `input` view". Neither says that `OrDefault<T>` must parse strictly wherever `Body` parses it, which is what choice 26 needs: an `ExactShape` impl, or an equivalent that goes through `Body`. Neither names a model's `Deserialize` or a set's field. So the text doesn't fully say what choice 26 claims it "already says". See S7-12.

## Findings

### S7-12 (blocks): step 17's text doesn't make `OrDefault<Decimal>` strict in a model's or a set's `Deserialize`

- **IDs:** R-1301, T-0337 (step 17), choice 26.
- **File:** `plans/plan-approved/steps/17-inserts.md`, R-1301's last sentence and T-0337's last clause.
- **What's wrong:** step 17 gives `OrDefault<T>` a plain `Deserialize` ("reading a value as `Set(v)`"). A model's `#[model(deserialize)]` and a set's `Deserialize` parse a field through `Body::<field type>::SEED`, where the field type is `OrDefault<Decimal>`. Unless `OrDefault<T>` is an `ExactShape`, that reaches `PlainSeed`, and the guard refuses every value, strings included, with "this is a morm bug". The model then can't read back what it wrote, which breaks R-1301's own round-trip promise.
  - An `input` view may parse its `OrDefault` field differently. R-1301 has it read a missing key as `OrDefault::Default`, which suggests a wrapping step around `T`, as `WriteOnly` gets. So T-0337's only `Decimal` clause, an `input` view, can pass while the model's and the set's paths are broken.
  - T-0337's round-trip tests use only `i64` and `Option<String>`.
- **Evidence:** `type_name::<OrDefault<Decimal>>()` is `morm::values::OrDefault<rust_decimal::decimal::Decimal>`, which the guard refuses (probed). `ExactShape` has no `OrDefault` impl on the PR. Today, `OrDefault<Decimal>` as a field fails to compile (no `FromSql`, `Serialize` or `Deserialize`).
- **Would it:** make the library behave wrongly if step 17 is built as its text reads: a model or set with an `OrDefault<Decimal>` field couldn't parse its own JSON. It wouldn't lose data, because the guard refuses rather than rounds. It wouldn't mislead a user beyond the error itself, which would wrongly blame a morm bug on the user's input.
- **Fix:** in R-1301, say that `OrDefault<T>` is parsed strictly whenever `T` is (an `ExactShape` over `T`, through the same `Body` path), so an `OrDefault` around any `Decimal` shape refuses a JSON float and reads a string exactly. Say this holds in an `input` view, a model's `Deserialize` and a set's `Deserialize`. In T-0337, add `OrDefault<Decimal>` and `OrDefault<Option<Decimal>>` fields, one of them in a flattened set, in a model with `deserialize` and in an `input` view. Each must refuse the float `12345678901234567.89`, take that number as a string exactly and take an integer, and the model must read back what it writes. Keep `manifest.json` in step with these changes. This is wording in one step file. No code on PR #30 changes.

## Is PR #30 ready to merge?

Not yet, because S7-12 blocks, though the code itself is ready. S7-11 is fixed as decided, CI is green on `6afd174`, every checker is clean, and the PR merges cleanly with `origin/main`, before or after PR #29. S7-12 blocks only in step 17's text. It can be closed with a wording fix to R-1301 and T-0337, committed on `step-07-views` or as a plan change to `main`, followed by a focused check. PR #30 can merge once that fix is in.
