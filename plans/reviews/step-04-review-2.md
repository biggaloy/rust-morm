# Step 04, review 2 (a check)

PR #8, branch `step-04-model-core`, head `dc2ddc4`. This is review 2 under "Review cap" in `coordinator-briefs.md`: a check, not a second deep review. Scope: fix rounds 1 and 2, `git diff d398a2b origin/step-04-model-core`. I read `rules.md`, `contracts.md`, step 04's file and its Reads (`proofs.md` › 8) on the PR branch, plus the parts of steps 05, 06, 13 and 17 the fixes changed, and step 07's R-0230, which R-1300's error message points to. On origin/main I read `reviews/step-04-review-1.md`, INDEX's step 04 Decisions entries (built, questions, review 1, review 1 choices, fix rounds 1 and 2, the owner's answers to questions 3 and 4) and the PR body. Grades follow "Review process": *blocks* changes what gets built or what users are told, and *nit* touches only records. I didn't read or run `plans/models/`. Question 5 (how `OrDefault::Default` is written as JSON) is with the owner, and I don't decide it. S4-10 is queued, and I don't raise it again.

## Verdict

Review 1's nine blocking findings are fixed as recommended or as the owner decided. The owner's answers to questions 1 to 4 are built as decided. Nothing earlier regressed. CI is green and every plan check is clean on the branch.

PR #8 still isn't ready to merge, question 5 aside. Four findings block and one is a nit:

- S4-11 is a code fix with no new decision.
- S4-13 is a wording fix with no new decision.
- S4-12 and S4-14 need an owner choice.

None of them loses data.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-11 | blocks | R-0367, R-0775 (choices 14, 24) | Two gaps in the literal checks. The scale check misses `dec(p,s)` and `"pg_catalog".numeric(p,s)`. The float range check, which counts digits, refuses some literals a float holds, and lets through an `f32` literal that becomes infinity |
| S4-12 | blocks (owner) | R-0775 | A quoted default that `char(n)` pads, or that `char(n)` or `varchar(n)` cuts, leaves the model's `Default` different from what Postgres stores. This is question 4's case for text |
| S4-13 | blocks | R-0367, R-1301; `contracts.md` | "`OrDefault<T>` counts as `T` for nullability, `Default` and `new`" is true only for nullability. The code, the owner's S4-5 (a) and `#[model]`'s doc all start the field as `OrDefault::Default`, and `new` never takes it |
| S4-14 | blocks (owner) | R-0169, R-0185 (choice 17, T-0336) | `flatten` refuses every option beside it, `was` included. Renaming a flattened field renames all of its columns, and there's no way to give migrations the rename hint |
| S4-15 | nit | PR body | Fix round 1's S4-5 bullet and choice 19 still say `WriteOnly` counts as its inner type. Fix round 2 voided both, but neither is marked in place |

## Review 1's findings

| Finding | As decided | Where |
|---|---|---|
| S4-1 | Fixed | `DefaultLiteral` (`model_support.rs`) with a const assertion at the `default`. Tested on `Cents` (`model_tests.rs`), on `Int8` on Postgres (`a_numeric_default_reaches_a_type_that_isnt_rusts_own`) and in `ui/fail/model_numeric_default_must_fit.rs`. Step 13's R-1299 and Deliverables name `Decimal` and `Numeric`. The two gaps left are S4-11 |
| S4-2 | Fixed | `Timestamp` derives `Default`, the epoch, and has a test. `contracts.md` says so. `DefaultForUnsent` and `DefaultForModel` are spanned at the field's type, with a reason (`ui/fail/model_fields_need_default.rs`). `#[model]`'s doc says so |
| S4-3 | Fixed | One name per column across stored, `expr`, `deprecated` and flattened columns (`every_result_column_has_its_own_name`, and the `Clash` case in `model_flatten_names_are_checked.rs`) |
| S4-4 (a) | Fixed | Step 05's R-1298 and Deliverables. Step 05's Out of scope names step 13's part. Step 13's R-1213 says step 05 builds the inferred types' impls. `model_tests.rs`'s header and block say step 05 deletes them |
| S4-5 (a) | Fixed in code | `unwrap` and `Wrapper::OrDefault`: inner nullability, `OrDefault::Default` in `Default`, `new` and reads, and an R-0367 exception. `WriteOnly` became R-1300's refusal under question 3. The requirement wording is S4-13 |
| S4-6 | Fixed | The README notice has all four parts, beside `keep_case`'s |
| S4-7 | Fixed | The PR body's lines for `new`, `F`, the SQL constants, `#[morm::columns]` and `flatten` |
| S4-8 | Fixed | `ui/fail/model_metadata_only_in_morm_mgr.rs`, and `tests/tests/model_meta.rs` run by the `unit` job under `RUSTFLAGS="--cfg morm_mgr"` with a `1 passed` grep. `repo_policy.rs` pins both commands |
| S4-9 (a) | Fixed | Step 06's R-1297 names the check `__CHK_{table}_{name}__` by R-0326, through `object_name` with `NameKind::Check`, shortened by R-0328. R-0127 moved to step 06. `NameKind::Check` is in `morm_core::names` and in `contracts.md`'s table |

## The owner's answers

- **Question 1, `flatten` (a):**
  - `#[morm::columns]` writes a salted `macro_rules!` that's re-exported at the set's path. The model calls it back with `__flatten(field, {..})`. The columns are `<field>_<column>`, reached as `F.shipping.city`.
  - Each prefixed name goes through the 63-byte, lowercase and one-name checks.
  - T-0336's cases are in `ui/pass/a_set_flattened_twice.rs` and `ui/fail/model_flatten_*.rs`. Probe P1 confirms the path forms a user writes: a set in one module, flattened from another through `use crate::address::Addr;` and through a written-out `crate::address::Addr`. Both compile.
  - On Postgres: `a_flattened_set_runs_on_postgres`.
  - The prefix's rename hint is S4-14.
- **Question 2 with S4-9:** see S4-9 above.
- **Question 3 (a):**
  - `holds_write_only` refuses `WriteOnly` alone, in `Option` or in `OrDefault`, on a model and on a set (`ui/fail/model_write_only_field.rs`, `a_write_only_field_is_refused`). The message points at a view's `read_hide`, which matches step 07's R-0230.
  - Step 17's new R-1301 and T-0337 give `OrDefault` `FromSql` and `Serialize`. Step 04's Out of scope names that work.
  - `OrDefault` already derives `Debug`, which a model's `Debug` needs.
- **Question 4 (a):**
  - `numeric_scale` and `fits_scale` refuse, at the `default`, a literal past the scale or, under a negative scale, a literal that isn't a multiple of `10^-s` (`ui/fail/model_default_past_the_scale.rs`, two unit tests).
  - I reran the premise on throwaway Postgres 18.6 and 17.11: `numeric(12,2) default 1.005` stores `1.01`.
  - The spellings it misses are S4-11.

## Choices 14 to 28

- **Sound:** 15, 16, 18, 19 with 23, 20, 21, 22, 25, 26, 27 and 28. Choice 28's `SPANS` line is a record, explained.
- **Need a correction:**
  - 14 claims floats "refuse a number past their range", and 24 lists the spellings the scale check reads. S4-11 covers both.
  - 17 says "`flatten` stands alone on its field". S4-14 covers it.
- **Placed and worded right:**
  - R-0127 and R-1297 (step 06, with Deliverables lines).
  - R-1298 (step 05). R-0186 already keeps `Decimal` and `Numeric` out, so its exceptions agree.
  - R-1299 (step 13, with a Deliverables line).
  - R-1300 (step 04).
  - R-1301 and T-0337 (step 17).
  - T-0336 (step 04).
- **Manifest:** `manifest.json`'s diff against `d398a2b` changes exactly the IDs the PR body lists:
  - R-0127 moved.
  - R-0169, R-0170, R-0367, R-0775 and R-1213 reworded.
  - R-1297 to R-1301, T-0336 and T-0337 added.
  - Step 06's frame gains its new heading.
  - `master_sha256` is unchanged.
- **Wording:** R-0367's and R-1301's is S4-13.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` (branch) | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py` (branch) | 0 problems |
| `check_step_refs.py` | 60 steps, 213 pairs (110 read, 103 explained), 0 gaps |
| `decisions_by_step.py` | On the branch: 182 Decisions, 621 bindings, 0 gaps. On a copy of the branch's `plans/` with origin/main's INDEX (`0eac3ee`): 191 Decisions, 653 bindings, **4 gaps** (steps 04, 13, 14 and 17). All four come from the term `OrDefault::Default` in "Step 04's fix round 2 landed", which names question 5. No step text has that term yet. The PR body's 0 was against `0370960`, before that record. The round that writes question 5's answer in should clear these, by that term in R-1301's text or by the record's wording |
| `budget.py` | 60 steps, 0 over the cap |
| CI on `dc2ddc4` | 36/36 green: push run 48506246955 and pull-request run 48506256017, 18 jobs each. GitHub reports the PR mergeable, CLEAN |
| Probes | A scratch crate downstream of `morm` and `morm-tests` at `dc2ddc4`, rustc 1.99.1: P1 (flatten paths), P2 (float range), P3 (`dec`). Throwaway Postgres 18.6 and 17.11 for S4-11 and S4-12. None of it is committed |

## Findings

### S4-11 (blocks): two gaps in the literal checks

- **IDs:** R-0775, R-0367; choices 14 and 24.
- **Files:** `crates/morm-macros/src/model_core.rs` (`numeric_scale`); `crates/morm/src/model_support.rs` (`float_literal!`, `takes_decimal`, `takes_int`).
- **What's wrong:**
  1. **Two spellings of `numeric(p, s)` aren't read.** `numeric_scale` knows `numeric`, `decimal`, `"numeric"` and an unquoted `pg_catalog.` prefix. It misses two spellings Postgres takes for the same type:
     - `dec(p, s)`, an SQL synonym in Postgres's grammar;
     - the quoted schema `"pg_catalog".numeric(p, s)`.

     A literal past the scale on either compiles, and Postgres stores it rounded. That's the disagreement the owner's question 4 answer exists to stop.
  2. **The float range check counts digits, which isn't the range.** `DECIMAL` is `whole: 38` for `f32` and `whole: 308` for `f64`, so the check refuses every number with 39 or 309 digits before the point. Some of those numbers fit:
     - `f64` holds up to about `1.797e308`, so `default = "1e308"` and `"1.7e308"` are refused, though `f64` and Postgres's `double precision` both hold them.
     - At the small end, `default = "1.5e-45"` on `f32` is refused. It has 46 digits after the point, and the limit is 45. Postgres stores it in `real` as `1e-45`.

     Choice 14 also gives the floats `ABOVE_ZERO = BELOW_ZERO = u128::MAX`. So an integer literal from `f32::MAX` plus half an ulp up to `u128::MAX` passes the check, and `as f32` turns it into infinity. Postgres refuses the same default, so choice 14's "refuse a number past their range" doesn't hold for `f32`.
- **Evidence:**
  - P3: `#[col(sql = "dec(12,2)", default = "1.005")]` and `#[col(sql = "\"pg_catalog\".numeric(12,2)", default = "1.005")]`, each on an `Option<Int8>` field, compile. Changing the first to `numeric(12,2)` gives the expected error.
  - Postgres 18.6 and 17.11: `create table t_dec (a dec(12,2) default 1.005, b "pg_catalog".numeric(12,2) default 1.005)` stores `1.01` in both, and `format_type` gives `numeric(12,2)`.
  - P2: `takes_decimal::<f64>(309, 0, 309)` is `false`, which is what `default = "1e308"` asks. `takes_int::<f32>(false, 340282356779733661637539395458142568448)` is `true`, and `<f32 as DefaultLiteral>::int` of it is `inf`. The same holds for `u128::MAX`.
  - Postgres 18.6 and 17.11:
    - `select 1.7e308::float8` gives `1.7e+308`, and `default 1e308` on a `double precision` column stores `1e+308`;
    - `select 1.5e-45::real` gives `1e-45`;
    - `create table t_f4 (y real default 340282356779733661637539395458142568448)` fails with `is out of range for type real`.
- **Would it make the library behave wrongly, lose data or mislead a user?**
  - The `dec` and quoted-schema spellings behave wrongly in the way R-0775 forbids. The model's default differs from the stored value, quietly. No data is lost: the row stores what the column's own default would store.
  - The float gaps are wrong compile results at the edges of each type's range, and no data is lost. An `inf` default can't reach a table, because Postgres refuses it at `CREATE TABLE`.
- **Fix:**
  - Read `dec` as `numeric`, and strip a quoted `"pg_catalog".` as an unquoted one is stripped. Add both to the unit test and to `ui/fail/model_default_past_the_scale.rs`.
  - Check a float literal by value, not by digit count. For example, the macro could parse the literal's text as `f32` and as `f64`, which rounds as Postgres's `float4in` and `float8in` do. It would then pass the check whether each gives a finite value that isn't zero for a non-zero literal, and each float's impl would read its own result.
  - Give the floats an integer bound that rounds to a finite value, or send every float through that value check.
  - Correct choice 14's record.

### S4-12 (blocks, owner choice): a text default that `char(n)` or `varchar(n)` changes on the way in

- **IDs:** R-0775; the owner's question 4 answer ("so the model's default always equals what Postgres stores").
- **File:** `model_core.rs`, where question 4's check sits in `parse_col`.
- **What's wrong:** Postgres changes a quoted default on the way in, as it changes a number past the scale:
  - `char(n)` pads a shorter string with spaces;
  - `char(n)` and `varchar(n)` silently cut a longer one when the cut-off part is only spaces.

  `String` carries `bpchar` and `varchar` (R-1213), and a quoted literal goes into `Default` and `new` through `From<&str>` as written. So `#[col(sql = "char(3)", default = "'a'")] pub code: String` has `Default` holding `"a"`, while Postgres's default stores and returns `"a  "`. R-0775 is the rule, and the owner's answer to question 4 gave its reason as the model's default always equalling what Postgres stores. The rule now covers only `numeric(p, s)`. The length, like the scale, is known from `sql` at compile time.
- **Evidence:** Postgres 18.6 and 17.11:
  - `create table t_ch (c char(3) default 'a')` stores 3 bytes, and `select c` returns `a  `.
  - `create table t_vc (v varchar(3) default 'abc   ', c char(3) default 'xy   ')` stores `abc` and `xy ` (3 bytes each), with no error.
- **Would it make the library behave wrongly, lose data or mislead a user?** It behaves wrongly in the way R-0775 forbids. A freshly built model differs from the row it becomes, quietly. No data is lost.
- **Options:**
  - **(a)** Refuse, at the `default`, a quoted literal that the column's `char(n)`, `character(n)`, `nchar(n)` or `bpchar(n)` would pad or cut, or that `varchar(n)` or `character varying(n)` would cut, counting characters. Bare `char` and `character` mean `char(1)`. The message says to write the default as Postgres stores it, padded to `n`, as question 4's message does. R-0775's text gains this.
  - **(b)** Pad or cut the literal in the generated `Default` and `new` as Postgres would, so it agrees with no error.
  - **(c)** Leave text out of the check, and reword R-0775 and the question 4 record to say only `numeric(p, s)` is checked.
- **Recommendation:** (a). It's question 4's rule and message applied to text. It keeps the literal as the user wrote it, and it leaves no hidden rewriting to explain.

### S4-13 (blocks): "counts as `T` for `Default` and `new`" says what the code doesn't do

- **IDs:** R-0367 (step 04), R-1301 (step 17); `contracts.md`'s `OrDefault` comment.
- **What's wrong:** R-0367's last sentence is "morm's wrapper `OrDefault<T>` counts as `T` for nullability, `Default` and `new`". Read literally, an `OrDefault<String>` field with no literal default would be what a `String` field is: an argument of `new`, filled by `String`'s `Default`. The code does what the owner decided in S4-5 (a), "`OrDefault::Default` in `Default` and `new`":
  - `ColDef::required` is `false` for every `OrDefault` field;
  - `default_value` gives `OrDefault::Default`.

  The unit test `or_default_takes_its_inner_types_nullability_and_defaults` asserts this: `pub fn new (e : String)` doesn't take `c: OrDefault<String>`. `#[model]`'s doc says it right: "takes `T`'s nullability, and starts as `OrDefault::Default`". Two more places carry the loose wording: R-1301's "counting it as `T`" and `contracts.md`'s "`#[model]` counts it as `T`".
- **Would it make the library behave wrongly, lose data or mislead a user?** No. The code is right. The text could mislead a later step's agent or reviewer, such as step 17 building R-1301.
- **Fix (wording only):** R-0367: "`OrDefault<T>` takes `T`'s nullability; `Default` and `new` start it as `OrDefault::Default`, and `new` never takes it as an argument". Use the same words in R-1301's opening clause and in `contracts.md`'s comment. Keep `manifest.json` and `coverage.md` in step.

### S4-14 (blocks, owner choice): no rename hint for a flattened field's prefix

- **IDs:** R-0169, R-0185 (`was`); choice 17; T-0336's "`flatten` beside another option ... fail".
- **File:** `model_core.rs`, `parse`: "`flatten` stands alone".
- **What's wrong:** a flattened set's columns are named `<field>_<column>` from the Rust field's name. Renaming the field (`shipping` to `ship_to`) renames every column of the set. `was` (R-0185) is how a model tells migrations about a rename, but `flatten` refuses every option beside it, `was` included. A set field's own `was` can't stand in: it's prefixed with the *current* field name. `Address`'s `was = "postcode"` on its `zip` column names `ship_to_postcode`, not the old `shipping_zip`. Migrations then see the set's columns dropped and new ones added. That's the case R-0185 exists for, and it now has no way out. The owner's answer to question 1 set the prefix and said nothing about options beside `flatten`. The refusal is choice 17, which T-0336 wrote into the plan.
- **Would it make the library behave wrongly, lose data or mislead a user?** It can't express a rename, and every other column can. Whether a migration without the hint would drop the old columns' data depends on the migration steps' drop rules, which aren't in this review's reading set. Whatever those rules do, the model gives no error or warning when the field is renamed.
- **Options:**
  - **(a)** Allow `was = "<old field>"` beside `flatten`. Each of the set's columns then gets `<old field>_<column>` as a `was` name, beside its own `was` from the set, prefixed by the old field and by the new. T-0336 keeps refusing every other option beside `flatten`, and gains a pass case for `was`.
  - **(b)** As (a), and also allow `name = "<prefix>"` beside `flatten`, so a Rust field's name can differ from an existing table's prefix.
  - **(c)** Keep `flatten` alone, and say in R-0169 that renaming a flattened field is a drop and an add.
- **Recommendation:** (a). It gives a flattened column what R-0185 gives every other column, and it changes nothing about the decided prefix.

### S4-15 (nit): fix round 1's record of `WriteOnly`

- **File:** PR body, "Fix round 1": the S4-5 bullet ("`OrDefault<T>` and `WriteOnly<T>` count as `T` ...") and choice 19 ("`WriteOnly` stays secret").
- **What's wrong:** fix round 2 refuses `WriteOnly` (R-1300) and calls choice 19 void (choice 23). Neither earlier line is marked in place, as choices 7 and 12 are. "Review process" 2 asks for a wrong record to be corrected in place.
- **Fix:** append "*(Fix round 2: `WriteOnly` is refused, R-1300; choice 23.)*" to both.

## What holds

- **Unchanged since review 1, and still right:** the names, the struct and field options, the SQL constants, `F`'s capabilities, `Model` and `HasPk`. The flattened columns join each statement in field order (`a_flattened_set_is_expanded_inline_with_prefixed_names`, and `Parcel` on Postgres).
- **The non-literal default check:** it runs on a flattened column under the model's `no_default`, and on a set's own fields only once flattened, which is right, since the set can't know the model's options.
- **`new` and `Default` with a set:** `new` takes a set whole when one of its columns is required, and `Default` builds it through `__morm_new`. The metadata's `field` is the Rust path.
- **The README:** the `db_set` notice names `OrDefault` as the way out. A model can't hold that field type until step 17's R-1301. The README says morm has no public API yet, and step 17 lands before any release, so I don't raise it.

## Cleanup

All of my scratch was inside my worktree's `.claude/scratch/`, and I removed it after this review was pushed:

- a detached worktree of the PR branch;
- the probe crate and its target directory;
- the plan-check copy.

The throwaway Postgres 18.6 and 17.11 servers ran under `~/.claude/scratch/s04r2`, because the worktree path is too long for a Unix socket. I stopped them and removed their data.
