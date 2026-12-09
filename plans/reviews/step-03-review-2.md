# Step 03, review 2 (a check)

PR #7, branch `step-03-contracts-freeze`, head `f5cf794`, checked against `origin/main` at `44f353b`. This is review 2 under "Review cap" in `coordinator-briefs.md`: a check, not a second deep review. Scope: the changes since review 1's head (`git diff 6a2f400 origin/step-03-contracts-freeze`), leaving out the plan files `d2ea6d0` brought in from main. I read `rules.md`, `contracts.md`, step 03's file and its Reads on the PR branch; review 1, INDEX Decisions from "Step 03's question 13" on, and the fix round 4 brief on main; and the PR body. Grades are as "Review process" defines them. I didn't read or run `plans/models/`.

## Verdict

One blocking finding, S3-9. It needs no owner choice, and the fix is small. Review 1's S3-1 to S3-5 are fixed as recommended, S3-2 as the owner decided. Question 14 is built as decided. Question 13 is built and every place is named, but the later steps' checks carry no test obligation, though the option the owner took included one (S3-9). Nothing earlier regressed. PR #7 is ready for the owner once S3-9 is fixed.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 03 --code crates tests benches fuzz .github` | 1295 requirements, 329 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `check_step_refs.py` | 213 pairs (110 read, 103 explained), 0 gaps |
| `decisions_by_step.py` | On the branch: 167 Decisions, 581 step bindings, 0 gaps. With main's `INDEX.md` (`44f353b`): 170 Decisions, 587 step bindings, 0 gaps |
| `budget.py` | 60 steps, 0 over the cap, also with main's INDEX. Step 14 is at 177,156, step 41 at 172,803 and step 03 at 86,669, as the PR body says |
| CI on `f5cf794` | 36/36 green: 18 jobs each on the push and pull-request runs (fmt, clippy, msrv, unit, doc, coverage, features, trybuild, integration on Postgres 15 to 18 over TCP and Unix sockets, pooler). GitHub reports the PR as mergeable and clean |
| Compile probe (rustc 1.99.1, `cargo check`, not committed) | `Changes::set(Order::F.note, None)` still infers and compiles under the new `V: Fits<T> + Into<T>` bound, so setting a nullable field to `NULL` didn't regress. `conn.delete::<Order>(7)` and `delete_ids::<Order>(&[1, 2, 3])` compile with an unsuffixed literal. `conn.delete::<Order>(&id)` fails with the `IntoKey` message (see "What holds") |

I didn't run the Postgres suites locally. CI ran them on this head.

## Review 1's findings

| Finding | Fixed as decided or recommended | Evidence |
|---|---|---|
| S3-1 `PoolStats` | Yes | `stats.rs` has R-0647's `wait_time`, `busy`, `idle` and `waiting` (plus `size`, choice 51), R-0700's `holds: Vec<HoldStat>`, R-0474's four counters and R-0515's three (behind `outbox`). `contracts.md` lists each field and the step that fills it. The PR body's "Parallel groups" has the 26 ∥ 27 ∥ 47 share. Tested in `contracts.rs` and in `stats.rs`'s unit test (with the outbox feature) |
| S3-2 (a) | Yes | Hidden `IntoKey<K>`, implemented for every `Into<K> + Clone` value and for tuples of 2 to 12 element by element. `update`, `delete` and `delete_ids` take `impl KeyArg<M::Pk> + IntoKey<M::Pk>`, and reads keep `KeyArg`. `Changes::set` takes `V: Fits<T> + Into<T>` and stores `T`. `contracts.md` says step 18's `.set` takes `impl Into<T>`. New compile-fail case `writes_by_key_convert_the_key`, where every error is the missing `From`/`IntoKey`, not something else |
| S3-3 | Yes | `contracts.md` and the docs on `Db::options` and `ConnectOptions` give `.min`/`.max` to step 10, with step 11 applying them. Choice 45 corrected in place |
| S3-4 | Yes | `Fits<Option<T>> for Option<V>` forwards `is_list()`. Tested for `Some(List)` and `None`, and through `get_by` and `Condition::by` |
| S3-5 | Yes | `Cache` is `#[doc(hidden)]` |

S3-6 to S3-8 were handled on main or queued. I haven't raised them again.

## Question 13 (b)

Every place that binds one value either checks now or names the step that writes the check, and each named step owns that call in its own text:

- **Checks now:** `get`, `get_by` and `tx.get_for_update`, each calling `one_value(..)?` before its `unimplemented!`. The first two are tested on Postgres, including a key tuple holding a `List` and `Some(List)` on an `Option` column.
- **Step 15:** `get_all_by`, and `.by` and `.qc` on `get_q` and `select`. Step 15's R-1222 names all of them.
- **Step 16:** `load_related`'s keys (R-1225), and `db.sql()` and `db.raw()` for `sql!`'s `${v: M::F.field}` through `Params::has_list` (R-0415). Only `raw` and `sql` take an `AsSql`, so no other entry point accepts `sql!` output.
- **Step 18:** `delete_by`, `.version(v)`, and `.by` on `update_q` and `delete_q` (R-1227, R-0362).
- **Step 22:** `tx.lock` (R-0456).
- **Conditions:** every statement that renders a `Condition` calls its hidden `check()` first. Only steps 15 and 18 render one. Hooks get `&Target`, so they can't add a clause to the statement's filter.
- **Compile-time refusals:** writes by key and `.set` refuse a `List`, because it converts into nothing.

I found no other place that binds one value through a field. `set_local` and `emit_keyed` take `&dyn Param`, which `List` isn't. `advisory_lock` takes `&[&str]`. `.q()` and `set_expr` take free values, and `List` isn't `ToSql`.

## Question 14 (a)

`Db::hold` and `HoldOptions::hold` are `#[track_caller]` functions returning `impl Future<Output = Result<Held>> + Send`. They aren't `async fn`s and box nothing. `Location::caller()` is taken in the function body, before the future is returned, and `HoldOptions::hold` passes its caller's location through `db.hold()`. `HoldStat::created_at: &'static Location<'static>` is in the code and in `contracts.md`. The unit test `conn::tests::a_hold_records_the_callers_file_and_line` asserts that both calls record the test's own file and line, so the hold location is the caller's. Step 03's Deliverables bullet and `contracts.md` match the code.

## The fix rounds' choices 51 to 60

Choice 57 is unsound as it stands; see S3-9. The other nine are sound and don't contradict the plan or a decision:

- **51:** `size` is needed for T-0311's and step 20's "the pool's size". "holds" is `holds.len()`.
- **52:** R-0515's counters are compiled out with the outbox.
- **53:** `to_key` is for `delete_ids`' slice.
- **54:** `Fits` and `Into` both, which keeps R-1214's refusals.
- **55:** `tx.lock` isn't among the decision's writes by key, and it runs no hook.
- **56:** the method names.
- **58:** `HoldOptions::hold` is in the code, with a complete body.
- **59:** the stub's text is as `rules.md` words it. The thread-local is test-only.
- **60:** `&'static Location`.

## Findings

### S3-9 (blocks): the later steps' list checks carry no test obligation, though the option the owner took included "a test in each step"

- **ID:** owner decision "Step 03's question 13" (option b); choice 57; steps 15, 16, 18 and 22 (R-1222, R-1225, R-0415, R-1227, R-0362, R-0456).
- **File:** `plans/plan-approved/contracts.md` (the comment under `List`); the step files of steps 15, 16, 18 and 22.
- **What's wrong:** the option the owner took, as PR #7's body put it, reads: "every place that binds one value … checks `is_list()` first and returns an error before anything is sent, … with a new `Error` variant such as `ListOutsideComp { call: &'static str }` … **and a test in each step**". Choice 57 drops the test: "No new ID or test obligation for the later steps' checks". `contracts.md` says only that each place "checks is_list() first and returns Error::ListOutsideComp". Under `rules.md`, only a requirement or a test obligation must end in a tagged test, and a step's review goes "requirement by requirement" through its step file. Nothing therefore makes step 15, 16, 18 or 22 test its check, and `check_coverage.py` can't see a missing one. A missed check is the behaviour decision 12 and question 13 were meant to rule out: a `List` bound with the scalar cast, failing at run time with the driver's or the server's error. Step 03 tests only the three calls it checks now and the hidden markers.
- **Evidence:** PR #7's body, "Question 13" option (b) and choice 57. `contracts.md` on the branch, lines 150 to 155. `rules.md` › Tests and › Independent review. `git diff 6a2f400 origin/step-03-contracts-freeze -- plans/plan-approved/tools/manifest.json` is empty, so no step gained an obligation. `rules.md` › Changing the plan also wants a decision that binds a step without changing its text to go into that step's Reads, and none did. `decisions_by_step.py` passes only because `contracts.md`, which every step reads, holds the decision's spans.
- **Fix:** add one test obligation to each of steps 15, 16, 18 and 22, with the next free T-IDs (T-0330 on, unless the coordinator has used them since). Each names the calls the step checks, as `contracts.md` lists them:
  - 15: `get_all_by`, and `.by` and `.qc` on `get_q` and `select`.
  - 16: `load_related`, and `db.sql()` and `db.raw()` with `${v: M::F.field}`.
  - 18: `delete_by`, `.version(v)`, and `.by` on `update_q` and `delete_q`, each through a `Condition`'s `check()` where one is rendered.
  - 22: `tx.lock`.

  Each obligation reads like: "an `integration` test that each returns `ListOutsideComp` naming the call, given a `List` and `Some(List(..))`, before anything is sent". Update `manifest.json` and `coverage.md`, and add the span to `contracts.md`'s comment ("each with a test in that step"). Then the checker enforces each test, and each step's review sees it in the step file. That is a plan-text change with new IDs, not a design choice. The lighter option is to change only `contracts.md`'s comment to say each named step tests its check. That is wording only, but nothing enforces it, so I recommend the T-IDs.

## What holds

- **Nothing earlier regressed.** The three re-blessed `.stderr` files (`builders_end_in_a_method`, `column_capabilities`, `entry_point_bounds`) still fail for their original reasons. The only change in them is the longer `impl KeyArg<..> + IntoKey<..>` type, the new `set<T, C, V>` signature and the `IntoKey` error beside the `KeyArg` one. `no_alloc` is unchanged in what it measures. The manifest and `coverage.md` didn't change, as the PR body says, and no step text changed except step 03's Deliverables bullet, which has no ID.
- **The PR body's sections for rounds 4 and 5 are accurate.** Their tests, check totals, budget figures, CI, `contracts.md`'s size (50,116 bytes) and choices match the branch. The stale lines review 1 found (S3-8) are queued, not new.
- **A consequence of the S3-2 decision, for the owner's awareness, not a finding.** A key or `.set` value given by reference to a type with no `From<&T>` doesn't compile in a write by key or `.set`. Examples are `db.delete::<User>(&id)` and `.set(F.price, &price)`. Once step 13 lets `&T` fit (R-1214), the same reference does compile in `db.get` and `.by`. `IntoKey`'s error says to pass the key type. No plan example passes one by reference.
