# Step 03, focused check 1 (fix rounds 8 and 9)

PR #7, branch `step-03-contracts-freeze`, head `e2da59f`, checked against `origin/main` at `be6d4e5`. This is a focused check, not a full review. Scope: only what `git diff 96518c4 origin/step-03-contracts-freeze` touched. That is `query.rs`'s `field_value!` and `IntoField`'s message, `contracts.md`'s "Registering a value type" comment, four new `trybuild` cases and three re-blessed `.stderr` files. I read review 3's S3-10 and S3-11, the INDEX Decisions "Step 03's S3-10" and "Step 03's question 17" on main, and the PR body's open-questions section, "Fix round 8", "Fix round 9" and question 17. Grades are as "Review process" in `coordinator-briefs.md` defines them. I didn't read or run `plans/models/`.

## Verdict

There are no blocking findings and one nit, S3-12, which is in the PR body only.

- S3-10 is fixed as recommended. Both of review 3's failing cases now register.
- S3-11 is fixed: the open-questions section is accurate.
- Question 17 (a) is built as decided.
- Choices 71 to 76 are sound.
- The touched lines are true against the text around them.
- CI is green on the head, and every checker passes.

**PR #7 is ready for the owner.** S3-12 can go to the backlog or be fixed with the other nits, as the owner chooses.

## Checks

| Check | Result |
|---|---|
| CI on `e2da59f` | 36/36 green: the push run and the pull-request run, 18 jobs each. GitHub reports PR #7 as `MERGEABLE`, `CLEAN`. `git merge-tree` with `be6d4e5` merges clean |
| `check_coverage.py --step 03 --code crates tests benches fuzz .github` | 1296 requirements, 335 test obligations, 0 problems |
| `check_coverage.py` | 1296 requirements, 335 test obligations, 0 problems |
| `check_step_refs.py` | 213 pairs (110 read, 103 explained), 0 gaps, on the branch and with main's INDEX |
| `decisions_by_step.py` | On the branch: 167 Decisions, 581 step bindings, 0 gaps, and the generated `decisions_by_step.md` is current. With `be6d4e5`'s `INDEX.md`: 180 Decisions, 616 step bindings, 0 gaps |
| `budget.py` | 60 steps, 0 over the cap, on the branch and with main's INDEX. Step 14 is at 178,010, step 41 at 173,657, step 03 at 87,523, step 13 at 63,501 and step 56 at 27,423, as the PR body says. `contracts.md` is 52,935 bytes |
| `cargo test -p morm --doc field_value` (rustc 1.99.1, the MSRV) | 2 passed: the plain-form example and the generic-forms example |
| Compile probes: a scratch crate downstream of `morm` and `morm-tests` at `e2da59f`, `#![deny(warnings)]` with `unused_lifetimes`, `single_use_lifetimes`, `rust_2018_idioms` and `unreachable_pub` on, plus `clippy -D warnings -W clippy::pedantic -W clippy::nursery`. Not committed | Every case below compiles and runs. No lint fires on a `field_value!` line; clippy's only hits are in my own probe code |

I didn't run the Postgres suites or `trybuild` locally. CI ran both on this head.

## S3-10 (review 3): fixed as recommended

- **Review 3's two failing cases register, read literally.** I probed both:
  - `#[derive(Clone)] pub struct W<T: Clone>(pub T); morm::field_value!(impl<T> W<T> where T: Clone);` compiles. `W` is then a `.set` value by value and by reference, and `to_field(&W("w"))` converts.
  - `#[derive(Clone)] pub struct A<const N: usize>; morm::field_value!(impl<const N: usize> A<N>);` compiles. `A::<3>` is then a `.set` value by value and by reference, and converts to `Code("3")`.
- **The macro takes what an `impl` header takes.** It takes lifetimes, type parameters and const parameters in that order, then the type and an optional trailing `where` clause, still in one line. Beyond the PR's tests, my probe registered and used each of these:
  - lifetimes only (`impl<'a> R<'a>`);
  - two lifetimes, a trailing comma and a lifetime bound (`impl<'a, 'b,> R2<'a, 'b> where 'a: 'b`);
  - two type parameters with a trailing comma;
  - two const parameters of different types (`usize`, `bool`) with a trailing comma;
  - lifetimes then consts with no type parameter (`impl<'a, const N: usize> LC<'a, N>`);
  - paths (`crate::m::Sku` in the plain form, `self::m::Wm<T>` in the generic form);
  - a higher-ranked bound in the `where` clause (`where T: 'a + Sync, for<'x> &'x T: ToString`);
  - a braced const argument (`Br<{ N }>`);
  - a `?Sized` parameter (`impl<T> Bx<T> where T: ?Sized + Send + Sync`, used as `Bx<str>`);
  - a type with a default parameter (`Df<T = i64>`).

  `morm`'s own `field_value!(impl<V> Option<V>)` goes through the new arms too, and CI's suites pass with it.
- **Doc examples for each form.** The doc on `field_value!` has the plain form (`Sku`) and one generic example of each kind: `Wrapper<T>`, `Json<T>` with a `where` clause, `Fixed<const N>`, and `Tagged<'a, T, const N>` with a `where` clause. Both blocks run as doctests and pass.
- **Compile-pass tests for each form.**
  - `registering_a_generic_type_with_a_bound` covers a `where` clause, including two bounds and a trailing comma.
  - `registering_a_const_generic_type` covers const parameters, including a trailing comma.
  - `registering_lifetimes_types_and_consts_together` covers all three kinds with a `where` clause.
  - The plain form and an unbounded generic were already covered by the test crate's `Id` and `Code`, and by morm's own `Vec<E>`, `Cow<'a, str>` and `Option<V>` (choice 73).
  - Each case runs its conversions in `main`, so `trybuild` executes them. CI's `trybuild` job is green.
- **The forms are named in `contracts.md`.** The "Registering a value type" comment gives the order and the four examples. They match the macro: the comment's `Json<T> where T: Serialize` is illustrative, and the doc uses `T: Clone` so the doctest needs no `serde`.
- **R-1296's wording is unchanged and still true.** For every type the plan lets fit a field, the macro is still one line beside the impl (see question 17 below for a type that isn't `Clone`). Step 50's row at `steps/50-readme-release.md:178` is unchanged.

## S3-11 (review 3): fixed

"Open questions for the owner" now says questions 1 to 17 are answered and built in fix rounds 1 to 7 and 9, with none open. That's accurate:

- Questions 1 to 16 were answered and built in rounds 1 to 7.
- Question 17 was raised in round 8 and built in round 9.
- INDEX on main has a Decisions entry for each group the section names.

The original texts of questions 1 to 3 still follow that line. They read as history under "none of them is open", and fix round 1 records their answers.

## Question 17 (a): built as decided

- **A registered type that isn't `Clone` converts by value and is a `.set` value by value.** The macro writes `to_field`'s bound as `for<'m> Self: Clone`. For a concrete type, that bound isn't trivially false, so the impl is accepted. My probe registered `pub struct Plain(i64);`, with neither `Clone` nor `Copy`, using the plain form. `.set(Order::F.code, Plain(1))` compiled, and `into_field(Plain(7))` gave `Code("7")`. The same held for a generic type that isn't `Clone` (`G<T>(T)` with no derive). The pass case `registering_a_type_that_isnt_clone` pins this, and no lint fires on the expansion under `deny(warnings)` and pedantic clippy.
- **A reference still needs `Clone`, and the error helps.** In `a_reference_needs_clone.stderr`, `.set(.., &plain)` fails with three pieces of help:
  - `IntoField`'s message, with the new note "a reference to a registered type converts by cloning the value, so that type has to be `Clone`";
  - rustc's "but it is implemented for `Plain`" at the `field_value!` line;
  - "consider annotating `Plain` with `#[derive(Clone)]`".

  A direct `to_field(&plain)` fails with "`Plain: Clone` is not satisfied" (choice 76).
- **A key in a write by key still needs `Clone`, as it did under S3-2.** `IntoKey` needed `V: Into<K> + Clone` at `d2ea6d0` and needs `V: IntoField<K> + Clone` now. The new doc sentence says so, and so does `contracts.md`'s `IntoKey` comment ("for every IntoField<K> + Clone value"). My probe of `update::<Order>(K(1))`, with `K` registered but not `Clone`, fails with IntoKey's message, "the trait `Clone` is not implemented for `K`", and "consider annotating `K` with `#[derive(Clone)]`". The error is clear.
- **R-1296's "one line" is true for every type the plan lets fit a field.** A field's type is `Send + Sync`, because `Model: Send + Sync`. Every such type I tried registers with one line:
  - concrete, including a type that isn't `Clone`;
  - generic, with or without bounds on its declaration;
  - with const parameters or lifetimes;
  - `?Sized` parameters;
  - default parameters;
  - a type named by path.

  By reference, a type also needs `Clone`, as any type does. The owner's decision keeps R-1296's wording for that case.
- **`contracts.md` names the bound.** It says "The macro writes that bound as for<'m> Self: Clone, so a type that isn't Clone registers and converts by value; by reference it needs Clone, as any type does". This matches the code, and the trait's own `to_field(&self) where Self: Clone` comment just before it stays true.

## The touched lines against the text around them

- The doc on `field_value!` opens with "so it can be a key … and a `.set` value, by value or by reference". The new paragraph after the example then qualifies that for a type that isn't `Clone`, and it agrees with `Changes::set`'s doc ("or a reference to one, copied or cloned").
- The new note on `IntoField` is true for every error it appears on: a `&W`, an unregistered type, a `&str`, a slice and a `List`. The two re-blessed files, `an_unregistered_value_type.stderr` and `writes_by_key_convert_the_key.stderr`, differ only by that note.
- The `@impl` arm puts `__MormField` after the type parameters and before the const parameters, and every lifetime, type parameter and const parameter keeps its trailing comma. So every combination produces a valid header. My probes cover each path through the arms.

## The fixes' choices 71 to 76

All are sound, and none contradicts the plan or a decision:

- **71: bounds go in the `where` clause only.** The doc says so and says to repeat a declaration's bounds there. `impl<T: Clone> W<T>` gives "no rules expected `:`", pointing at the user's colon. The macro also takes const parameters only after type parameters (`impl<const N: usize, T> X<N, T>` is refused at `T`), as the doc and `contracts.md` say. An `impl` header's order needn't follow the type's declaration, so `impl<T, const N: usize> X<N, T>` registers such a type. Neither is a gap.
- **72: token-at-a-time arms.** These are needed, since one matcher can't tell `const` from a type parameter's name.
- **73: `trybuild` pass cases that run their conversions.**
- **74: the note on every `IntoField` error.** It's stated generally, so it stays true where it doesn't apply.
- **75: the one doc sentence.** It's accurate, including that a key needs `Clone`.
- **76: the fail case also calls `to_field`.** It pins the method's bound.

## Findings

### S3-12 (nit): fix round 8 says all three new pass cases mirror the full set of calls

- **ID:** none (PR body).
- **File:** PR #7's body, "Fix round 8", "Tests".
- **What's wrong:** the body says the three new compile-pass cases are "each mirroring `an_unregistered_value_type`'s calls (`update` by value and by reference, `delete`, `delete_ids` and `Changes::set` by value and by reference)".
  - Two of them do: `registering_a_generic_type_with_a_bound` and `registering_a_const_generic_type`.
  - `registering_lifetimes_types_and_consts_together`'s `calls` has only `Changes::set` by value and by reference, plus the conversions in `main`. It has no `update`, `delete` or `delete_ids`.

  Nothing is untested because of it: the write-by-key path is the same `IntoField` impl the other two cases cover. Only the record is wrong.
- **Fix:** say the first two mirror those calls and the third runs `Changes::set` by value and by reference. Alternatively, add the write-by-key calls to the third case, with a key type that has lifetimes, type parameters and const parameters.

## Cleanup

My probe crates and their build directories were in `.claude/scratch/` in my worktree and are deleted. The worktree was read-only on the PR branch, and nothing was pushed to it.
