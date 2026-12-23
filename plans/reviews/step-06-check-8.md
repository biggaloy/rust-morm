# Step 06, focused check 8 (fix 7)

PR #17, branch `step-06-bases-indexes`, head `3a2cb9a`. Scope: `git diff 9c7b267 origin/step-06-bases-indexes`, under "Review cap" in `plans/coordinator-briefs.md`. Read: `plans/reviews/step-06-check-7.md` (S6-21), INDEX Decisions "Step 06's check 7 choice", `plans/briefs/step-06-fix-7.md`, R-0140 on the branch, and the PR body's "Fix 7" section (choices 33 to 36). Independent checker; I didn't write the fix.

## Verdict

S6-21 is fixed as the owner decided in (a). Every rule key step 09 accepts (`min`, `max`, `len`, `choices`, `clean`, `blocking`, `db_check`) works on a base's field as on a model's own field, with the base in the same crate, in another crate, and inherited through a base in a third crate. Choices 33 to 36 are built as the PR body says. Nothing blocks. One nit, S6-23, for the backlog. **PR #17 is ready to merge.**

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-23 | nit | R-0292 (step 09), R-0140; `crates/morm-macros/src/rules.rs` (`respan_bound`, `base_cleans`) | `clean = "value"` naming a user's function `value` is shadowed by the parameter the rules code writes, so it doesn't compile, on a base's field and on a model's own field. Refused at compile time with rustc's own "shadowed by the local binding" hint, and `self::value` works |

## Checks

- `check_coverage.py --step 06 --code crates tests benches fuzz .github`: 1304 requirements, 338 test obligations, 0 problems. Plain: the same, 0 problems.
- `check_step_refs.py`: 60 steps, 217 pairs, 0 gaps.
- `budget.py`: 60 steps, 0 over the cap.
- `decisions_by_step.py`: 302 Decisions, 856 step bindings, 0 gaps; nothing regenerated.
- CI on `3a2cb9a`: both `ci` runs green, 26/26 jobs each: the `push` run (51323858683) and the `pull_request` run (51323871461).
- PR #17 against `origin/main` (`57dcfa5`): GitHub says `MERGEABLE`, `CLEAN`; `git merge-tree --write-tree` writes a tree with no conflict.
- Local on `3a2cb9a` (Postgres 18.6, servers the tests start, under `~/.claude/scratch/` since the worktree's path is too long for a Unix socket): `cargo test -p morm-tests --features mgr --test schema` under `--cfg morm_mgr`: 4 passed, `every_rule_key_works_on_a_base_field_here_and_from_another_crate` among them. Trybuild: `model_rule_on_a_base_field.rs` and `model_clean_takes_the_fields_type.rs` pass; the suite fails locally only on the four cases fix 7's PR body names (this machine's `rust-src` prints a note CI's doesn't), and CI's trybuild job is green. No Postgres 15 to 17 here; CI covers them.

## S6-21 (a): rules on a base's fields

**What the fix does.** In `rules.rs`, `respan_bound` replaces `respan` in the three places the rules code writes `value` or `self` next to the rule's tokens (`checks`' read, `clean_call`, the `FieldRules::clean` call). It gives every token the rule's span, as before, except the identifiers `value` and `self`, which take `Span::call_site().located_at(rule_span)`: the generated code's hygiene, where their bindings (`fn check(value: ..)`, `fn clean(value: ..)`, `&mut self`) are, pointed at the rule. A base's field's `clean` is called through a new hidden `BaseClean<I>` that `#[morm::base]` implements where the base is written (`bases.rs`, `rules::base_cleans`), an inherited field's through its parent's, and `ColDef` carries the field's base and position to the model's rules (`model_core.rs`).

**The PR's tests** (`tests/tests/schema.rs`): `RuledHere` (a base in the test crate) and `morm_tests::bases::RuledThereToo` (a base in the library crate, extending `RuledThere`), each with every key, used by `RuledNear` and `RuledFar`, each with a rule and a `clean` of its own. For each: `check_rules` refuses each value at each boundary and nothing on a good row, `clean` and `clean_blocking` run the base's private functions and the model's, `RULES`, `CLEAN` and `CLEAN_BLOCKING` are set, every `__CHK_{table}_{field}_rules__` is in the metadata, Postgres refuses each bad value by that CHECK (23514, the constraint named), and takes the good row. Passes here and in CI.

**Cases the tests don't have**, in a scratch workspace of three crates against the branch's `crates/morm` (`--cfg morm_mgr`):

- `basea` holds `Shared` (on `pk_only`): `min = 1, max = 10, db_check` on `i32`; `clean = "trim_it"` (a private fn); `clean = "Self::norm"` (a private method on the base); `clean = "self::inner::upper", blocking` (a `pub(crate)` fn in a module); `len = "1..=3", db_check` on a 57-byte column name. And `Child` extending `Shared`: `choices = "x,y", db_check`; `min = 0, db_check` on `Option<i32>`; `len = "1..", clean` on `Option<String>`.
- **One base, models in two crates:** `modb::BOne` and `modc::COne` both on `basea::Shared`. Both compile without warnings; `check_rules` refuses `qty = 0` (BOne) and `qty = 11` with `"abcd"` (COne) on the right fields; `clean` gives `"n"`, `"<t>"` and, after `clean_blocking`, `"C"`, in both crates. So a private function, a private method by `Self::`, and a `pub(crate)` function by `self::` each resolve where the base is written, from either crate.
- **Inherited across three crates:** `modb::Grand` extends `basea::Child` (which extends `basea::Shared`) and adds `max = 3, db_check` on `i16`; `modc::CTwo` uses `Grand` and has its own `clean`. Refused: `pick`, `opt`, `level`, each by its rule; every inherited `clean` runs; the `Option` fields' rules and CHECKs work (`"opt" >= '0'`).
- **Name fitting:** a base field's `db_check` name goes through step 06's fitting: on table `c_one_table_name_that_is_long_enough_to_need_a_fitted_name`, both base CHECKs are cut to 63 bytes with a hash (`__CHK_c_one_table_name_that_is_long_enough_to_need_a_19bbe1ba__`, `..._57d83342__`), distinct; on short tables the long column's name is fitted and the short ones kept (`__CHK_c_two_qty_rules__`).
- **Clash detection:** a model on `Shared` with `checks(constraint = "__CHK_c3_qty_rules__", sql = "qty > 0")` is refused at compile time by `no_shared_name`, naming both definitions. (`checks(name = ..)` is prefixed, so it can't clash.)
- **A field the model or a second base redefines:** `name` with a `clean` of its own, in a model on `Shared` or a base extending it, is refused by R-0142's message ("a field is defined once, in the base or in the model" / "in the base that extends it"), so a `clean` on a field can't come from two places.

**Choice 34** (a rule on a model's own field when the model uses a base): `RuledNear`, `RuledFar`, `COne` and `CTwo` all have one, and it works.

## Hygiene (choice 35)

- Only the identifiers `value` and `self` change span, and both bindings are the generated code's own, so the change can only make the rules code's uses meet its own bindings. The user's tokens the rules code splices are literals (bounds, `len`, `choices`, all parsed as literals only, `bound` in `rules.rs`) and a `clean` path parsed from a string. A path through a module named `value` (`clean = "value::wrap"`) and `self::value` work on a base's field and a model's own field (checked: `{}`/`[]` from each), since only a bare `value` is looked up as a local. A bare `clean = "value"` is S6-23.
- Error spans: `model_rule_on_a_base_field.stderr` points each error at the rule in the base (`max = 4`, `min = 1` on `String`, the `clean` path), with the messages a model's own field gets. `model_clean_takes_the_fields_type.stderr` keeps its spans and messages, with one added "in this attribute macro expansion" note, as choice 35 says.

## `BaseClean<I>` (choice 33)

- Hidden: the trait is in the private `rules` module and re-exported only from `morm::__private` (`#[doc(hidden)]`, "Not public API"), as `BaseField` is.
- Resolves where the base is written: the impl is written by `#[morm::base]` at the base, so its path is read there (checked above with a private fn, a private `Self::` method and a `pub(crate)` fn from two other crates). A private function behind it stays private in the base's crate; it is reachable from outside only through the hidden `__private` trait, the same exposure `BaseField` already has for a base's field types.
- A `clean` of the wrong signature is refused where the base is compiled, pointing at the rule (trybuild case above).

## R-0140, CI and `repo_policy.rs`

- R-0140's new text ("with every `#[col]` option, the validation rules and `clean` included ... What an option names, such as an `fk` target or a `clean` function, resolves where the base is written") says what the code does; for an inherited field that is where its own base is written, which is what `BaseClean` through the parent does. Step file, `manifest.json` `text` and `block`, and `coverage.md` agree.
- `ci.yml` and `repo_policy.rs` now expect `4 passed` from `tests/tests/schema.rs`, which has four `#[tokio::test]`s; locally 4 passed.

## S6-23 (nit): a `clean` function named `value`

- **IDs:** R-0292 (step 09's `clean`), R-0140; `crates/morm-macros/src/rules.rs` (`respan_bound`, `base_cleans`).
- **What's wrong:** the call the rules code writes is `#path(value)` inside `fn clean(value: T)`. When the path is a bare `value`, it names the parameter, not the user's function. With `fn value(s: String) -> morm::Result<String>` and `#[col(clean = "value")]`, each of a base's field, a model's own field on a base model, and a plain model's field fails with `error[E0618]: expected function, found String`, and rustc adds "this function of the same name is available here, but it's shadowed by the local binding". On a plain model this was so before fix 7 too (`respan` gave the path and `value` one span); fix 7's `respan_bound` makes it so on every kind of field.
- **Effect:** refused at compile time with a hint that says why, and `self::value` or `crate::value` works. Nothing compiles wrongly, so not blocking.
- **Recommended fix (backlog):** name the generated parameter something a user can't write in a path (for example a `value` ident made with `Span::mixed_site()` at both the binding and the use), or refuse a bare `value` in `clean` with a message saying to write `self::value`.

## Is PR #17 ready to merge?

Yes. Nothing blocks; S6-23 goes to the backlog.
