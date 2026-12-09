# Step 03, review 3 (the last full review)

PR #7, branch `step-03-contracts-freeze`, head `96518c4`, checked against `origin/main` at `7610f45`. This is review 3 under "Review cap" in `coordinator-briefs.md`, the last full review. Scope: the changes since review 2's head (`git diff f5cf794 origin/step-03-contracts-freeze`, fix rounds 6 and 7), and anything blocking left in the PR. I read `rules.md`, `contracts.md`, step 03's file and its Reads on the PR branch. On main I read review 2, INDEX Decisions from "Step 03's review 2 (2026-12-09)" on, and the PR body. Grades are as "Review process" defines them. I didn't read or run `plans/models/`.

## Verdict

One blocking finding, S3-10, and one nit, S3-11. Neither needs an owner choice.

- **S3-10:** `morm::field_value!` can't register a generic type whose declaration has a bound, or one with a const parameter. So the README's "add this one line" (R-1296) fails for those types, and nothing else supported can make them a key or a `.set` value. The fix is small.
- **S3-11:** the PR body's "Open questions for the owner" still calls question 16 open.

Everything else holds:

- S3-9 is fixed as review 2 recommended.
- Questions 15 and 16 (a) are built as decided.
- Choices 61 to 70 are sound.
- R-1296 is in the README table's style.
- Nothing earlier regressed.

PR #7 is ready for the owner once S3-10 is fixed. That fix changes code, so it gets a focused check, not another full review.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 03 --code crates tests benches fuzz .github` | 1296 requirements, 335 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `check_step_refs.py` | 213 pairs (110 read, 103 explained), 0 gaps |
| `decisions_by_step.py` | On the branch: 167 Decisions, 581 step bindings, 0 gaps, and the generated `decisions_by_step.md` is current. With main's `INDEX.md` (`7610f45`): 175 Decisions, 606 step bindings, 0 gaps |
| `budget.py` | 60 steps, 0 over the cap, also with main's INDEX. Step 14 is at 177,847, step 03 at 87,360, step 13 at 63,338 and step 56 at 27,260, as the PR body says |
| CI on `96518c4` | 36/36 green: 18 jobs each on the push and pull-request runs. GitHub reports the PR as mergeable and clean |
| Compile probes (rustc 1.99.1, `cargo check` on a scratch crate downstream of `morm` and `morm-tests`, not committed) | See "What holds" and S3-10 |

I didn't run the Postgres suites locally. CI ran them on this head.

## S3-9 (review 2)

Fixed as recommended. T-0330 (step 15), T-0331 (16), T-0332 (18) and T-0333 (22) are each `integration`, at the end of their step's table, and carried in `manifest.json` and `coverage.md`. Each names the calls `contracts.md` gives that step, and each of those calls is in the named step's own `Conn` line or requirement:

- **T-0330, step 15:** `get_all_by`, and `get_q`'s and `select`'s `.by` and `.qc`. Step 15 owns `get_all_by`, `get_q` and `select`, and R-1222 binds them.
- **T-0331, step 16:** `load_related`'s keys and `sql!`'s `${v: M::F.field}` through `db.sql()` and `db.raw()`. These are R-1225 and R-0415. A list given as `${v: M::F.field[]}` isn't refused.
- **T-0332, step 18:** `delete_by`, `.version(v)` (R-0362), and `update_q`'s and `delete_q`'s `.by`, through `Condition::check()`. No row may change.
- **T-0333, step 22:** `tx.lock` (R-0456), whose frozen signature takes `&[impl KeyArg<M::Pk>]`, so a `List` compiles there and has to be refused at run time.

Each requires `ListOutsideComp` naming the call "before anything is sent". Each also requires the same call to run when given one value, so a check that refuses everything fails. `contracts.md`'s comment under `List` names T-0330 to T-0333. Choice 62 is right: a key is never an `Option` field, so `Some(List(..))` doesn't compile as a key, and T-0333 doesn't test it.

## Questions 15 and 16 (a)

Built as decided:

- **Writes by key and `.set` take references.** `IntoKey<K>` goes through the hidden `IntoField<K>`, element by element for a tuple, and `Changes::set` takes `V: Fits<T> + IntoField<T>`. `IntoField` is implemented once per type by `morm::field_value!`, with `Into`. morm adds a blanket for `&W` that clones `W`, `Option<V>` by its own `Into`, `&str`, and `&[T]` (choice 65). `contracts.md` writes in the decision's examples, `db.delete::<User>(&id)` and `.set(F.price, &price)`.
- **Reads by key take references.** `Fits<T> for &V` is in `param.rs` and forwards `is_list()`. `contracts.md` says it's step 13's impl, brought forward. R-1214's "`T` itself and `&T`" still reads true.
- **No allocation for plain keys.** `no_alloc.rs` runs every entry point by reference at zero allocations. The new `converting_a_plain_key_by_reference_allocates_nothing` covers `&i64`, `&&i64`, `&i32`, `&Some(4)` into `Option<i64>`, `IntoKey` by reference, and a composite key of references.
- **Who registers what:**
  - Step 03 registers what exists now, in `query.rs` and listed in `contracts.md`.
  - Step 13 registers the types it adds. T-0334, `suite`, in step 13's table, covers every type R-1213 lists, by value and by reference, as `Changes::set` values and as keys of `update`, `delete` and `delete_ids`, in a crate with no line of its own.
  - Step 56's four derives register their types. T-0335, `suite`, in step 56's table, covers each derive and a `PgDomain` key.
  - A hand-written `impl morm::SqlType` adds the line. R-1296 sits beside R-1218 in step 50's "use this when" table.
- **The compile-fail message helps.** In `an_unregistered_value_type`, an unregistered type given by value or by reference to `update`, `delete`, `delete_ids` or `Changes::set` gets IntoKey's or IntoField's message, and the message names `morm::field_value!(Type);`. A probe gave a registered type that fits but has no `From` into the field type. The leading error then names the missing `From<..>` and points at the `field_value!` line that requires it, which is the right fix to suggest.
- **`&List` is still refused.** Reads by key refuse it at run time: `reads_by_key_take_a_reference_and_still_refuse_a_list` checks `get`, a composite `get` and `get_by`, on Postgres. Writes refuse it at compile time. My probe of `update(&list)`, `delete_ids(&[&list])` and `Changes::set(.., &List(..))` failed each with IntoKey's or IntoField's message.
- **Nothing a user could reasonably pass under S3-2 now fails without a decision saying so.** Under S3-2, a value needed `Fits<T>` and `Into<T>`. R-1214 lists every value that fits a field: `T`, `&T`, `&str`, `Box<str>` and `Cow<str>` for `String`, `&[u8]` for `Vec<u8>`, and narrower integers and `f32`. Each of these is registered, or covered by the `&W`, `&str` or `&[T]` impl. Question 16 narrows S3-2 to registered types on purpose, so a value type with a hand-written `Fits` and no registration is refused, as the decision says. My probe compiled:
  - `Changes::set` on an `Option<Code>` field with `None`, `Some(c)`, `c`, `&c`, `&Some(c)` and `&&c`.
  - On a `Code` field, `"x"`, `&"x"`, `s.as_str()` and `&c`.
  - `update::<Order>` with `7`, `7_i32`, `&7_i32` and `&&id`.
  - `delete::<Order>(&id)`.
  - `delete_ids::<Order>` with `&Vec<Id>`, `&Vec<&Id>` and `&[&id, &id]`.
  - `update::<Line>((&id, 3))`, and `get::<Order>` with `&id` and `&&id`.

  S3-10 is the one exception: some generic types can't be registered at all.

## The fixes' choices 61 to 70

All sound, and none contradicts the plan or a decision:

- **61:** each obligation also requires the call to work given one value.
- **62:** T-0333 has no `Some(List)` case.
- **63:** the new rows go at the end of each table.
- **64:** `Option<V>` converts by its own `Into`, so `None` infers. `Some(3_i32)` on an `Option<i64>` is refused, as it was under S3-2.
- **65:** `&[T]` keeps `.set(F.tags, &v[..])`, which S3-2 allowed.
- **66:** the types registered now. `isize` and `usize` aren't mapped by R-1213, and `Patch<T>` reaches the database through `.apply()`, not `.set`.
- **67:** `to_field` asks `Self: Clone` on the method, so `WriteOnly<T>` can be registered.
- **68:** Rust's own types go through `IntoField` until step 13.
- **69:** T-0334 and T-0335, so a forgotten registration fails a test.
- **70:** the messages.

## Findings

### S3-10 (blocks): `field_value!` can't register a generic type with a bound on its declaration or a const parameter

- **ID:** owner decision "Step 03's question 16"; R-1296; `contracts.md`'s "Registering a value type" comment.
- **File:** `crates/morm/src/query.rs` (`macro_rules! field_value`); `plans/plan-approved/contracts.md`.
- **What's wrong:** the decision, `contracts.md` and R-1296 tell a user with a hand-written `impl morm::SqlType` to add "the one line", `morm::field_value!(T)`, or `field_value!(impl<T> W<T>)` for a generic type. The generic arm takes only lifetimes and bare type parameters, and it writes no bounds. Two kinds of type can't be registered:
  - **A bound on the declaration**, such as `struct Json<T: Serialize>(T)`. The impl the macro expands to doesn't meet the bound, and `impl<T: Clone>` doesn't parse.
  - **A const parameter**, such as `struct Fixed<const N: usize>`.

  Under S3-2 both types worked as a key or a `.set` value with no line at all. Now nothing supported makes them work: `IntoField` is hidden and "not public API". The README line would mislead such a user, who adds the line and gets a compiler error inside the macro. The library doesn't behave wrongly at run time or lose data. This changes the code and what users are told, so it blocks.
- **Evidence:** a scratch crate downstream of `morm` at `96518c4`:
  - `#[derive(Clone)] pub struct W<T: Clone>(pub T); morm::field_value!(impl<T> W<T>);` fails with E0277: "the trait bound `T: Clone` is not satisfied … required by a bound in `W`".
  - `morm::field_value!(impl<const N: usize> A<N>);` fails with "expected identifier, found `<`".
  - The same `W<T>` with no bound on its declaration compiles. So does every non-generic type.
- **Fix:** let the generic arm take what an `impl` header takes, still in one line:
  - const parameters (`$(const $c:ident: $ct:ty),*`);
  - an optional trailing `where` clause, passed into the impl's `where` (`field_value!(impl<T> Json<T> where T: Serialize)`).

  Give each form a doc example on `field_value!`, and a compile test that passes in the test crate with a bounded generic and a const-generic type. Name the forms in `contracts.md`'s comment. R-1296 needs no change: its line stays one line. This needs no design choice: it builds the decision's "one macro line" for every type a hand-written `SqlType` can be written for.

### S3-11 (nit): the PR body still calls question 16 open

- **ID:** none (PR body).
- **File:** PR #7's body, "Open questions for the owner".
- **What's wrong:** that section says "Question 15 is answered …, and question 16, how to build it, is open: see fix round 6". The owner answered question 16 ("Step 03's question 16"), and fix round 7 built it and says "Open questions: none".
- **Fix:** say questions 1 to 16 are answered and built in fix rounds 1 to 7, with none open.

## What holds

- **Nothing earlier regressed.**
  - The two re-blessed `.stderr` files fail for their old reasons. In `entry_point_bounds`, the `IntoKey` message now comes first, beside the `KeyArg` error, and one note line is added for `IntoField`. In `writes_by_key_convert_the_key`, IntoKey's and IntoField's messages replace the bare `From` errors.
  - S3-1 to S3-5, question 13, S3-2 and question 14 are as review 2 found them. Fix rounds 6 and 7 didn't touch `stats.rs`, the list checks or the hold location.
  - `conn.rs`'s and `hooks.rs`'s docs match the new bounds. No doc or `contracts.md` line still says `.set` takes `impl Into<T>`. S3-2's span has a `SPANS` entry that says question 16 replaced it.
- **The PR body's rounds 6 and 7 are accurate**, apart from S3-11:
  - Check totals, CI, budget figures and `contracts.md`'s size (52,397 bytes) match the branch.
  - The 17 tests in `contracts.rs` match.
  - Choice 57's record is corrected in place.
  - "174 Decisions" against main's INDEX was true when written. Main now has 175, also with 0 gaps.
- **For the owner's awareness, not a finding:**
  - Under S3-2 and still now, `.set` on an `Option` field takes `None`, `Some(v)`, `v`, `&v` and `&Some(v)` of the field's own type. It refuses a `Some` of a value that converts, such as `Some("x")` on an `Option<Code>` or `Some(3_i32)` on an `Option<i64>`, because Rust's `Option<V>` doesn't convert element by element.
  - My probe confirmed it: `Some("x")` fails with "`Option<Code>: From<Option<&str>>` is not satisfied", and `Some(Code::from("x"))` compiles.
  - Choice 64 explains why: an element-wise impl would make a bare `None` fail to infer, and the decision lists `None`. The value can be converted first, as in `Some(Code::from("x"))`.
