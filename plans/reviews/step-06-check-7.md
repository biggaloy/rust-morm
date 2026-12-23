# Step 06, focused check 7 (main taken in)

PR #17, branch `step-06-bases-indexes`, head `9c7b267`. Scope: the merge `71a5bfb` (of `07cde0d` and main's `ccb6945`) and `git diff 71a5bfb 9c7b267`, under "Review cap" in `plans/coordinator-briefs.md`. Read: INDEX Decisions "Step 06's main take-in stopped" and "Step 06's main take-in choice", `plans/briefs/step-06-main-in-2.md`, and the PR body's "Main taken in" section. Independent checker; I didn't write the merge or the fixes.

## Verdict

The four conflicts keep both sides in full, the files git merged on its own carry both sides' changes, and the owner's choice (b) is built as decided. But one thing the merge makes reachable breaks: a rule key (`min`, `max`, `len`, `choices`, `clean`, `db_check`) on a `#[morm::base]` field doesn't compile, and the error doesn't say why (S6-21, blocks). PR #17 isn't ready to merge until S6-21 is fixed. One nit, S6-22, for the backlog.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-21 | blocks | R-0138, R-0141 (step 06); R-0292, R-0302 (step 09); `crates/morm-macros/src/rules.rs` | Any rule on a field of a `#[morm::base]` fails to compile with `cannot find value \`value\` in this scope` (and `self` for `clean`), pointing at the rule. `#[morm::base]` accepts rule keys, so the user is given no reason and no way out |
| S6-22 | nit | R-0292, R-0302; `tests/ui/fail/model_rule_default_breaks_a_bound_or_choices.rs` | This S9-10 case still uses the defaults S6-15 now refuses (`'0'` on `Option<i32>`, `'NaN'`, `'Infinity'`, `'-inf'`, `'0x10'` on float or integer `Option`s, `5` and `true` on `Option<String>`), and its comment says they're read "as Postgres stores it". It still shows the rules' refusal, which fires before S6-15's, but its "Change the default or the rule" leads to S6-15's refusal if only the value is changed |

## Checks

- `check_coverage.py --step 06 --code crates tests benches fuzz .github`: 1304 requirements, 338 test obligations, 0 problems. Plain: the same, 0 problems.
- `check_step_refs.py`: 60 steps, 217 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap.
- `decisions_by_step.py`: 302 Decisions, 856 step bindings, 0 gaps; nothing regenerated.
- CI on `9c7b267`: both `ci` runs green, the `push` run (51305566316) and the `pull_request` run (51305578153).
- PR #17 against `origin/main` (`a4c7ee5`): GitHub says `MERGEABLE`, `CLEAN`; `git merge-tree` writes a tree with no conflict. Main's commits since `ccb6945` touch only `plans/`.

## The merge

**Conflicts** (`git show --remerge-diff 71a5bfb`), each keeping both sides:

- `crates/morm-macros/src/expand.rs`: `FEATURES` holds `schema::FEATURE` then `rules::FEATURE`; the unit test expects all four names. The order is safe: the two features own disjoint `#[col]` keys, neither has a reader, and every feature's CHECKs are fitted and name-checked together in `model_core` whatever their order.
- `crates/morm-macros/src/lib.rs`: both `mod schema;` and `mod rules;`.
- `crates/morm-macros/src/model_core.rs`: `ColDef` keeps `uuid_v7` and `metas`; the constructor sets `sql_base`, `default_span`, `uuid_v7` and `metas`.
- `crates/morm/src/lib.rs`: both modules, both test modules (each under `#[cfg(test)]`), and in `__private` the union of both `model_support` lists (step 06's `DefaultBool`, `default_kind_fits`, `int_default_fits`; step 09's `same_text`) and both `rules` and `schema_support` re-exports. Nothing of either list is missing.

**Merged without a conflict.** For each of the 15 files both sides changed, I compared each side's own changes (from the merge base `321ee25`) with what the merge added over the other side. They match line for line in `Cargo.lock`, both `Cargo.toml`s, `sql_type.rs`, `model_support.rs`, `ci.yml`, `coverage.md`, `manifest.json`, `README.md` and `repo_policy.rs`. In `model_core.rs` and `model_types.rs` the only differences are the same change made on both sides (`flag`, `respan`, `string`, `take`, `text` and `probe` made `pub(crate)`), which git kept once; the rest are the conflict hunks above. `rules`' `__CHK_{table}_{column}_rules__` CHECKs go through step 06's fitting and shared-name check, which already named `_rules__`.

What the merge newly connects is step 06's bases with step 09's rules: `bases.rs` checks a base field's `#[col]` keys against every feature in `FEATURES`, so it now accepts rule keys, and the field is spliced into the model so that "every feature sees them as the model's". That is S6-21.

## The owner's choice (b)

- **S6-15 unchanged.** `git diff 71a5bfb 9c7b267` touches only `rules_tests.rs`, `tests/tests/rules.rs` and one trybuild case with its `.stderr`; no library or macro code.
- **The four `Defaulted` defaults** now fit their columns: `bare_int` (renamed from `quoted_int`) `5`, `top` `'Infinity'::float8`, `num_text` `'5.0'`, `flag_text` `'true'`, the same in both files and in the integration test's hand-written table. Each still checks what S9-10 asked: the integration test inserts a row that leaves every field to Postgres, reads back 5, infinity, `"5.0"` and `"true"`, each passing its CHECK, and `check_rules` passes the stored row. I checked that the macro's S9-10 check really reads each new form, not just lets it through, in a scratch crate on `9c7b267`: `'-Infinity'::float8` beside `min = 0` is refused ("breaks `neg`'s own `min = 0`"), so the cast is read as the literal inside (S9-12); `'abcd'` beside `len = "3..=3"` and `'maybe'` beside `choices = "true,false"` are refused; plain `'Infinity'` on `Option<f64>` is refused by S6-15, as the owner chose.
- **The extra trybuild case** `tests/ui/fail/model_rule_len_default_and_column.rs`: `num_text` now has `'5'` with `len = "2.."`, still refused for its `len` (one character), with the same message, and nothing else. It was written to show a bare number on a text field read as the text Postgres writes; S6-15 now refuses that form, so it can't be shown, and the comment says so ("S6-15 refuses a bare number there"). The case still covers what R-0292 and R-0302 ask of a text default beside `len`.
- **Step text.** No step file, `contracts.md`, `manifest.json` entry or README line names the old defaults or says they compile (searched for `quoted_int`, `'Infinity'`, and "bare number"/"quoted number" phrasing; the only `'Infinity'` hits in step text are step 60's CHECK forms, unrelated). Test and code comments still describe the forms the rules read (S6-22).
- **The PR body's "Main taken in" section** is accurate: each conflict and its resolution, the clash, choice (b), and the four defaults in a table.

## S6-21 (blocks): a rule on a base field doesn't compile

- **IDs:** R-0138 and R-0141 (step 06: custom bases are ordinary structs whose fields the model takes; `bases.rs`: "every feature sees them as the model's"); R-0292 and R-0302 (step 09: the rules and `db_check`); `crates/morm-macros/src/rules.rs` (`checks`, `clean_call` and the `FieldRules` impl that builds `fn check(value: ..)` and `fn clean(value: ..)`).
- **What's wrong:** a base's fields reach `#[model]` through the `macro_rules!` macro `#[morm::base]` writes (R-0141), so their tokens carry that macro's hygiene. The rules feature writes the check's body with identifiers it creates (`value`, and `self` for `clean`) and respans the body to the rule's tokens, so the uses take the base macro's hygiene while the bindings (`fn check(value: &T, ..)`, `fn clean(value: T)`) have the model's. The names don't resolve. Neither side could reach this alone: before the merge step 06 refused rule keys as unknown, and main had no bases.
- **Evidence** (scratch crate on `9c7b267`, `cargo build`): each of these, alone on a field of a `#[morm::base(base = "pk_only")]` used by a `#[model(base = ..)]`, fails:
  - `#[col(len = "2..=3")] code: String`, `#[col(min = 1)] n: i32`, `#[col(choices = "a,b")] c: String`, `#[col(min = 1, db_check)] n: i32`: `error[E0425]: cannot find value \`value\` in this scope`, pointing at the rule's value.
  - `#[col(clean = "crate::trim")] s: String`: the same, plus `error[E0424]: cannot find value \`self\` in this scope`.
  The same rules on the model's own fields compile. A `#[morm::columns]` set refuses rule keys on purpose, with a message saying why; a base has no such refusal and nothing in step 06 or 09 says rules don't apply to base fields.
- **Effect:** it doesn't make a compiled library behave wrongly and loses no data. It misleads a user: a model the plan says is valid is refused, with an error about a variable the user never wrote and no way out offered. Not built or tested on either side, so it changes what gets built.
- **Recommended fix** (on PR #17, before merge): keep the identifiers the rules feature creates at the model's hygiene while pointing errors at the rule, for example by respanning with `Span::call_site().located_at(rule_span)` (or `resolved_at(Span::call_site())`) instead of the rule's span, or by respanning only the user's tokens (the bound, the `clean` path) and leaving `value` and `self` at call site. Check that each existing trybuild message still points where it does now. Add tests: each rule key (`min`, `max`, `len`, `choices`, `clean`, `blocking`, `db_check`) on a field of a `#[morm::base]`, used by a model in the same crate and from another crate (`tests/src/bases.rs`), compiling, with `check_rules` refusing a bad value and the `_rules__` CHECK in the model's metadata. I didn't try the fix. If the owner would rather not support rules on base fields, the other choice is to refuse rule keys in `#[morm::base]` with a message saying why and what to do, as `#[morm::columns]` does; I recommend making them work, since the plan says base fields are the model's fields to every feature.

## S6-22 (nit): an S9-10 trybuild case still uses defaults S6-15 refuses

- **IDs:** R-0292, R-0302; `tests/ui/fail/model_rule_default_breaks_a_bound_or_choices.rs`.
- **What's wrong:** the case's fields use `'0'` on `Option<i32>` (twice), `'NaN'`, `'Infinity'` and `'-inf'` on `Option<f64>`, `'0x10'` on `Option<i64>`, and `5` and `true` on `Option<String>`, each of which S6-15 now refuses too. The case still shows the rules' refusals, since those are macro errors reported before S6-15's const assertion, and its `.stderr` is unchanged and passes. But its comment presents them as forms the rules read "as Postgres stores it", and the rules' message "Change the default or the rule" doesn't say the default must also be of the column's kind, so a user who changes `'0'` to `'7'` next meets S6-15. Only a test comment and a message's advice; nothing compiles that shouldn't.
- **Recommended fix (backlog):** reword the comment to say these forms are refused by S6-15 as well and the case shows the rules' check on them, or move the case's bounds onto casts to the column's own type (`'0'::integer`), as `Defaulted` does; optionally add "of the column's own kind" to the rules' message.

## Is PR #17 ready to merge?

No. S6-21 blocks and needs a fix on the branch with a focused check. S6-22 goes to the backlog.
