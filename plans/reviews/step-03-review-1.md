# Step 03, review 1 (deep)

PR #7, branch `step-03-contracts-freeze`, head `6a2f400`, against `origin/main` at `1f3038c` (the owner answered question 13 at `d140708` while this was being written; see "Question 13"). The whole PR (`git diff origin/main...origin/step-03-contracts-freeze`), read as `rules.md` "Independent review" and the brief `plans/briefs/step-03-review-1.md` say: `rules.md`, `contracts.md`, step 03's file and its Reads on the PR branch; INDEX Decisions "Step 03's questions" to "Step 03's fix round 3 landed" on main; the PR body. Grades as `coordinator-briefs.md` "Review process" defines them. I didn't read or run `plans/models/`. Question 13 is left to the owner; what bears on it is under "Question 13" below.

## Verdict

Five blocking findings (S3-1 to S3-5) and three nits (S3-6 to S3-8). One blocking finding, S3-2, needs an owner choice. PR #7 isn't ready for the owner until S3-1 to S3-5 are fixed, along with the owner's answer to question 13, which S3-4 underpins.

What holds: owner decisions 1 to 12 and choice 32 are built as decided, in code and in `contracts.md`, apart from S3-3's split between steps 10 and 11. No old shape is left in the 60 step files: no turbofish on a column call, no builder awaited directly, no array in `update_only` or `update_each`, no options on a `connect` or `hold` future, no string limits, no bare list in a comp. Every changed requirement keeps its meaning apart from what a decision required. Every stub names the step whose text builds it. The compile-fail cases fail for the reasons they claim. The no-allocation test proves what it says, which is building, not running. R-1295's two Postgres claims hold on 18.6. The checks are clean on the PR branch, CI is green on the head, and the tests pass locally.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 03 --code crates tests benches fuzz .github` | 1295 requirements, 329 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `check_step_refs.py` | 213 pairs (110 read, 103 explained), 0 gaps |
| `decisions_by_step.py` | 158 Decisions, 0 gaps on the branch's INDEX; **16 gaps** with main's INDEX (S3-6) |
| `budget.py` | 60 steps, 0 over the cap; step 14 at 175,996, step 41 at 171,643, step 03 at 85,441 |
| CI on `6a2f400` | 36/36 green (push and pull-request runs: fmt, clippy, msrv, unit, doc, coverage, features, trybuild, integration on 15 to 18 over TCP and Unix sockets, pooler) |
| Local, rustc 1.99.1, PostgreSQL 18.6 | `fmt`, `clippy -D warnings` with and without features, `cargo doc` with `-D warnings`, doc tests: ok. `morm-tests`: contracts 13/13, no_alloc 1/1, repo_policy 29/29, smoke 1/1, workspace 9/9. Unit tests: morm 4, morm-core 2, morm-macros 9 |
| trybuild locally | 18 of 21 match. The 3 that don't (`no_list_of_lists`, `option_fits_only_an_option_field`, `retry_needs_a_clone_closure`) differ only in the std source quotes that a toolchain with `rust-src` prints, as the PR body says. CI matches all 21 |
| R-1295's Postgres claims, on PostgreSQL 18.6 | A second session counted 1 row, not 2, while a transaction holding an inserted row was open. Its `UPDATE` of a row that transaction had updated failed after `lock_timeout = '1s'` with `55P03 canceling statement due to lock timeout`. Postgres 15 to 17 aren't installed here, so I didn't run them there |

The test harness puts its server's Unix socket under `TMPDIR`, so a long `TMPDIR` fails `pg_ctl start`. I ran it with `TMPDIR` under `~/.claude/scratch/`, as the brief allows.

## Findings

### S3-1 (blocks): `PoolStats` doesn't have every counter `contracts.md` says it has, and steps 27 and 47 share it in parallel

- **ID:** `contracts.md` › Defined in step 03, the `PoolStats` row; step 03's first Deliverable; R-0474 (step 22), R-0515 (step 27), R-0647 (step 11), R-0700 (step 12).
- **File:** `crates/morm/src/stats.rs`; `plans/plan-approved/contracts.md`.
- **What's wrong:** the row says `PoolStats` is frozen "with every counter the plan names, including …" the stale-session ones. The code has only the stale-session counters, the marker and the four settings. The plan names more counters on `pool_stats()`, and none of them is a field:
  - R-0647 (step 11): wait time, busy, idle and waiting connections, and holds.
  - R-0700 (step 12): each hold, with its age and where it was created.
  - R-0474 (step 22): deadlocks, retries, lock timeouts and `NestedConnection` errors.
  - R-0515 (step 27): outbox pending, failed and oldest-pending age.

  The struct's own doc says instead that "the step that adds a counter adds a field". So the code and `contracts.md` disagree, against the second Deliverable ("`contracts.md` matching that code exactly"). The freeze matters here: INDEX's Order runs 26, 27, 38 and 47 together. Step 27 adds R-0515's counters while step 47 publishes "pool and query metrics" from them (R-0054). The PR body's "Parallel groups" doesn't list that pair.
- **Evidence:** `grep -n 'pool_stats()' plans/plan-approved/steps/*.md`; `crates/morm/src/stats.rs`; INDEX › Order, wave 18 (26, 27, 38, 47).
- **Fix:** add the named counters to `PoolStats` as fields now: R-0647's wait time and connection counts, R-0700's holds (a list, or a count with the list's shape named), R-0474's four counts and R-0515's three outbox values (the last behind `outbox`, or present and zero when it's off). List them in `contracts.md`, and add the 27 ∥ 47 pair to the PR body's parallel groups. If some of these shouldn't be frozen, the other option is to narrow the row to what's frozen and name the step that adds each of the rest. That changes the approved contract text, so it's the owner's call. I recommend adding the fields.

### S3-2 (blocks, needs an owner choice): `Target::Id` and `Target::Ids` hold `M::Pk`, but update and delete by key take any value that fits the key, and nothing turns that value into `M::Pk`

- **ID:** R-0492 (step 24: `Target<Self>`'s `Id(id)` and `Ids(ids)`); R-0494 and R-0496 (the update and delete hook order); R-0500 (step 25); R-1227; choice 24 (`KeyArg`).
- **File:** `crates/morm/src/query.rs` (`KeyArg`); `crates/morm/src/conn.rs` (`update`, `delete`, `delete_ids`); `crates/morm/src/hooks.rs` (`Target`, `Changes`); `contracts.md`.
- **What's wrong:** `update<M: Hooks + HasPk>(id: impl KeyArg<M::Pk>)`, `delete` and `delete_ids` are frozen to take any value `V: Fits<M::Pk>`, such as an `i32` on an `int8` key, as `KeyArg`'s blanket impl says. Before the statement, steps 18 and 24 must hand `pre_update` and `pre_delete` a `Target::Id(M::Pk)` or `Target::Ids(Vec<M::Pk>)`. The frozen traits give no way to make an `M::Pk` from a `V`:
  - `KeyArg` is an empty marker.
  - `Fits` has only `encode` and the hidden `is_list`.
  - `PkValue` asks for no conversion or decoding.

  R-0028 rules out reading the key back first ("hooks receive only what the statement contains"). So `db.delete::<Order>(7_i32)` on a model with a `pre_delete` hook compiles now, and step 18 can't build it without changing a frozen bound or `Target`'s shape. `Changes<M>` has the same gap: it holds each value as the field's own `T` (choice 11), so step 18's `.set(column, v)` can't record a narrower `v` in `Changes` either. `.set` isn't frozen, but the contract should say what it takes. (`delete_by` and `delete_where` can still reach `Target::Filter`: `Condition`'s inside is private, so step 18 can add a clause that holds the encoded value.)
- **Evidence:** `query.rs`: `impl<K: SqlType + PkValue, V: Fits<K> + Send> KeyArg<K> for V {}`. `hooks.rs`: `pub enum Target<M: Model> { Id(M::Pk), Ids(Vec<M::Pk>), .. }` and `Changes::set<T, C>(&mut self, column: Column<M, T, C>, value: T)`. `tests/tests/contracts.rs` builds `conn.update::<Order>(7_i32)` and `conn.delete_ids::<Order>(&[1, 2, 3])`, whose `Pk` is `Id`.
- **Options:**
  - (a) A hidden `IntoKey<K>` that morm implements for every `V: Into<K>` and for tuples element by element. `update`, `delete`, `delete_ids` (and `tx.lock`, for symmetry) take `impl KeyArg<M::Pk> + IntoKey<M::Pk>`. Reads keep `KeyArg` alone. `db.delete::<Product>(42)` still compiles for an `i64` key, and a user's key newtype implements `From` for what it accepts. `.set` takes `impl Into<T>` for the same reason.
  - (b) Writes by key take `M::Pk` exactly, or a tuple of exact key types, and reads keep fitting values. This is simplest, but `db.get::<User>(id32)` and `db.delete::<User>(id32)` would then differ.
  - (c) `Target::Id` and `Ids` hold the key as given, type-erased, like `Condition`'s values. This changes R-0492's `Id(id)`, and hooks would downcast.
- **Recommendation:** (a). The values a key takes stay the same as now wherever the conversion exists, it costs nothing at run time, and it only narrows writes. Freeze the bound in code and `contracts.md`, with a compile-fail case for a value that fits but doesn't convert, and say in `contracts.md` that `.set` takes `impl Into<T>`.

### S3-3 (blocks): `contracts.md` gives `.min()` and `.max()` to step 11, but step 10's R-0333 and R-0334 need them

- **ID:** R-0333 and R-0334 (step 10, kind `code`); `contracts.md` › Shared types, "Opening a pool and holding a connection"; choice 45.
- **File:** `plans/plan-approved/contracts.md`.
- **What's wrong:** `contracts.md` says "step 10 `.connect()`, `.connect_as(name)` and `.connect_to(url)` on ConnectOptions, step 11 `.min(n)`, `.max(n)` and `.recycle_when(..)`". But step 10 owns R-0333 (`Db::options().min(10).max(90).connect_to(url).await?`) and R-0334 ("`.min()` and `.max()` work with each through `Db::options()` … as in `Db::options().max(4).connect_as("jobs").await?`"). Step 10 must build and tag a test for both (`rules.md`: "Build all of it"), and it runs before step 11. So the contract tells step 10 that someone else writes calls its own requirements need. `recycle_when` (R-0640) is step 11's, which is right.
- **Evidence:** `manifest.json`: R-0333 and R-0334 are `code`, step `config`. `contracts.md`: "Each builder's step writes its endings and options: step 10 … step 11 .min(n), .max(n) and .recycle_when(..)".
- **Fix:** give `.min(n)` and `.max(n)` to step 10 in `contracts.md`, as options that set the pool's `min` and `max` the way `[pool]` does (step 10 already loads them), with step 11 applying them. Correct choice 45's record in the PR body to match.

### S3-4 (blocks): `Some(List(..))` compiles in a comp on an `Option` column and reads as one value, so it would be bound with the scalar cast

- **ID:** owner decision 12 (R-1222, R-1227, T-0283); choice 49 (`is_list()`).
- **File:** `crates/morm/src/convert.rs` (`impl<T, V: Fits<T>> Fits<Option<T>> for Option<V>`).
- **What's wrong:** the comp's renderer picks the list cast and list carrier only when `is_list()` is true (choice 49, and how `a_list_in_a_comp_binds_with_the_columns_list_cast` binds). `Option<V>`'s `Fits` impl defines only `encode`, so `is_list()` falls back to `false` for `Some(List(&ids))`. On a nullable column, `List(&ids)` fits only if the list is `FitsList<Option<T>>`. A user who wraps it as `Some(List(&ids))` gets code that compiles, and step 15's comp would write `($1::cast)` with the scalar carrier while `List` encodes a whole list. That fails at run time with the driver's or the server's error, though it should work or not compile. This is the behaviour decision 12 meant to rule out.
- **Evidence:** a probe I didn't commit (`tests/tests/zz_review_probe.rs` in a local copy of the branch) compiles `conn.get_where(Order::F.note, "<> ALL($1)", &[&Some(List(&labels))])` on `Order::F.note: Column<Order, Option<Code>, _>`. It asserts `(&Some(List(&labels)) as &dyn Fits<Option<Code>>).is_list() == false` and `(&List(&labels) as &dyn Fits<Code>).is_list() == true`, and it passes.
- **Fix:** forward it in the `Option` impl: `fn is_list(&self) -> bool { self.as_ref().is_some_and(Fits::is_list) }`. A `None` then binds as `NULL` with the scalar cast, which is harmless. Add a test beside `a_list_in_a_comp_binds_with_the_columns_list_cast` that `Some(List(..))` reads as a list, and say in `contracts.md`'s `List` comment that `Option` forwards it. Question 13's option (b) depends on this too (below).

### S3-5 (blocks): `Cache` is public in the docs, but `contracts.md` says it's hidden

- **ID:** `contracts.md` › Defined in step 03: "`Conn::run`, with `morm::{Query, Cache, RowSink}` (hidden)".
- **File:** `crates/morm/src/conn.rs`.
- **What's wrong:** `Query` and `RowSink` carry `#[doc(hidden)]`, but `pub enum Cache` doesn't, so rustdoc shows an internal enum as public API with no "use this when" line. The second Deliverable asks for `contracts.md` to match the code exactly.
- **Evidence:** `grep -n -B4 'pub enum Cache' crates/morm/src/conn.rs` shows no `#[doc(hidden)]`.
- **Fix:** add `#[doc(hidden)]` to `Cache`, which is what `contracts.md` says.

### S3-6 (nit): `decisions_by_step.py` finds 16 gaps once the branch meets main's INDEX

- **ID:** INDEX Decisions "Step 03's fix round 3 landed (2026-12-09)", on main.
- **File:** `plans/plan-approved/tools/decisions_by_step.py` (`SPANS`), or the INDEX entry.
- **What's wrong:** the coordinator's record of fix round 3 quotes `.connect_as()` and `.connect_to()`. No step file holds those spans (they hold `connect_as("jobs")` and `.connect_to(url)`), and `SPANS` doesn't explain them. So the check reports 2 gaps for each of steps 03, 10, 11, 12, 14, 15, 17 and 18 once the PR is merged. CI doesn't run this check. The PR body's "0 against main's INDEX" was true before that entry was written.
- **Evidence:** this branch's `plans/` with main's `INDEX.md` (`1f3038c`) copied in: "164 Decisions, 573 step bindings, 16 gaps", every one `` `.connect_as()` `` or `` `.connect_to()` `` in "Step 03's fix round 3 landed".
- **Fix:** add both spans to `SPANS` ("the record's names for the builder's endings; steps 10 to 12 write them with their arguments"), or reword the INDEX entry with arguments. Rerun the check against main's INDEX before merge.

### S3-7 (nit): R-0116's manifest `text` and its `coverage.md` row still have the old shape

- **ID:** R-0116 (step 15).
- **File:** `plans/plan-approved/tools/manifest.json`; `plans/plan-approved/coverage.md`.
- **What's wrong:** fix round 2 updated R-0116's `block` (`let replica = db.pool("replica").await?;`, then `replica.select::<Order>()...`) but not its `text`. Its `coverage.md` row still reads `` `db.pool("replica").select::<Order>()...` ``, the shape decision 7 replaced. Every other changed ID has both `text` and `block` updated. The checker passes because `text` and `coverage.md` agree with each other.
- **Evidence:** comparing main's `manifest.json` with the branch's: R-0116 is the only changed ID whose `text` didn't change. `grep -n R-0116 plans/plan-approved/coverage.md`.
- **Fix:** update R-0116's `text` and its `coverage.md` row to the new wording.

### S3-8 (nit): stale lines in the PR body and test comments, and public calls without a "use this when" line

- **File:** PR #7's body; `tests/tests/contracts.rs`; `tests/tests/no_alloc.rs`.
- **What's wrong:**
  - The body's stub list ("Entry points a later step fills in panic with …") stops at round 0. Since rounds 1 to 3 it misses the stubs for steps 10, 11, 12, 15, 21, 22, 26 and 27.
  - "Parallel groups" still says 15 ∥ 17, 18 ∥ 23, 19 ∥ 20 and 26 ∥ 27 ∥ 47 are "not covered", though fix round 1 froze their entry points. S3-1 adds the PoolStats share between 27 and 47.
  - The body, `tests/tests/contracts.rs:630` and `:748` and `no_alloc.rs` say "`Db` has no constructor until step 11", but `Db::connect` is step 10's stub.
  - `rules.md` asks for a "use this when" line for every new public call, and some visible calls have none: `morm::convert`'s `Free`, `Field::new`, `FieldList::new`, `Owned::new` and `OwnedList::new`, `Decoders::slot` and `slots`, `ValidationErrors::errors` and `is_empty`, `Mask::global` and `scoped`, `GlobalGroup::bit`, `Changes::columns`, `len` and `is_empty`, and `Condition::is_empty`. `morm::convert` is for `sql!` and the builders, not users.
- **Fix:** correct the records in place (`coordinator-briefs.md` "Review process" 2). Either mark `morm::convert`'s constructors and `Decoders`' accessors `#[doc(hidden)]` (and say so in `contracts.md`), or give each a line. Add lines for the rest.

## Question 13

I wrote this review against `1f3038c`, where question 13 was still with the owner. While I was finishing, the owner answered it on main (`d140708`, INDEX "Step 03's question 13"): option (b), where every place that binds one value checks `is_list()` first and returns a new `Error` variant naming the call. I haven't re-litigated that. What I found tells the fix round where that check must reach:

1. **`KeyArg` takes `List` too.** Its blanket impl covers every `V: Fits<K>`, so `db.get::<Order>(List(&ids))`, `tx.get_for_update`, `update`, `delete`, `delete_ids(&[List(..)])` and `tx.lock(&[List(..)])` all compile. The PR body names `get` but not the others. Each needs the check, or, under S3-2's option (a), the write calls refuse `List` at compile time, because it doesn't convert into a key.
2. **`Condition::by` takes `V: Fits<T> + 'static`**, so `List<'static, _>`, such as `List(&STATIC_IDS)`, compiles in `.by` and is stored as one value. The check must reach `Condition` too, which hooks build directly.
3. **`Some(List(..))` hides `is_list()`** (S3-4). The owner's check would miss it unless S3-4's forwarding lands. So S3-4 is needed for the decision to hold, not only for comps.

## Requirement by requirement

Step 03 has no IDs of its own. Its three Deliverables:

- **Everything in `contracts.md`, compiled:** built, apart from S3-1 (`PoolStats`) and S3-5 (`Cache`). Every trait has a hand-written implementation in `tests/src/contracts.rs`: a model with one key, one with a composite key, one with no key, an enum and a `Conn` over a real client. `tests/tests/contracts.rs` runs them on Postgres, which is the end-to-end check. Every `unimplemented!` names a step whose text builds that call, in `crates/morm/src/conn.rs` and the five `morm-core` functions: `fit_name` and `object_name` 06, `cast_name` 13, `scan_fragment` 14, `connection_budget` 11, the `connect` calls 10, `pool` and `pool_stats` 11, `hold`, `close` and `Held::run` 12, `Db::run` 14, `Tx::run` and `confirmed_transaction` 17, `get`, `get_by` and `get_where` 15, the transaction API, settings, `set_local` and `get_for_update` 20, `ExtraConn::run` 21, `advisory_lock` 22, `Groups::run` 26, `emit` and `emit_keyed` 27.
- **`contracts.md` matching the code:** the listings match the code item for item, apart from S3-1, S3-3 (who writes `.min` and `.max`) and S3-5. The code allows S3-2's call that can't be built, but the code and `contracts.md` agree with each other.
- **INDEX's parallel groups:** confirmed for the entry points since fix round 1. The 26 ∥ 27 ∥ 47 share through `PoolStats` isn't (S3-1).

Owner decisions:

| Decision | Built as decided |
|---|---|
| 1. Freeze the entry points | Yes: every `db.`/`tx.` call in steps 15 to 27 is frozen |
| 2. `PoolStats` settings | Yes, as `R-1262`'s four, with the types of choice 31 |
| 3. The stub exception | Yes, in `rules.md` |
| 4. Step 14's Reads narrowed | Yes; step 14 is under the cap |
| 4 (API). Column calls with no turbofish | Yes; `column_calls_take_no_turbofish` |
| 5. Builders end in a method | Yes, with no `IntoFuture`; `builders_end_in_a_method` and `no_alloc` |
| 6. `update_only` takes a tuple | Yes; `update_only_takes_a_tuple` |
| 7. `db.pool` is an `async fn` returning `Result<Db>` | Yes; `pool_opens_at_the_call` |
| 8. Limits take a `Duration` | Yes; `limits_take_a_duration` |
| 9. `db.extra_conn()`'s notice | Yes: R-1295 has all four parts, and its claims hold on 18.6 |
| 10. Opening and holding | Yes, apart from S3-3; `opening_and_holding_take_options_from_a_builder` |
| 11. `update_each` takes a column or a tuple | Yes; `update_each_takes_a_column_or_a_tuple` |
| 12. `morm::List` | Yes, apart from S3-4; `a_list_in_a_comp_is_wrapped_in_list` |
| Choice 32 | Yes |

The fix rounds' choices 1 to 50 are sound, except where S3-2 (choices 11 and 24), S3-3 (choice 45) and S3-4 (choice 49) say otherwise.

Plan text: R-0116, R-0210, R-0333, R-0334, R-0335, R-0340, R-0378, R-0381, R-0384, R-0403, R-0435, R-0453, R-0472, R-0511, R-0640, R-0699, R-1222, R-1227 and T-0283 changed only as decisions 4 to 12 required, and R-1295 is new (decision 9). The quotes in steps 11, 12, 18, 19 and 42 match their sources. `manifest.json` and `coverage.md` match, apart from S3-7.

Loud notices and "use this when" lines: R-1295 is the one call that silences a check, and it has its loud notice. Every new call has its line, apart from S3-8's list.
