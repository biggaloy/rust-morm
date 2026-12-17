# Step 09, review 1 (deep)

PR #16, branch `step-09-validation`, head `4b206eb`, merge base `3f61bdf`; `origin/main` at `01bd680` when this was written. This is review 1 under "Review cap" in `coordinator-briefs.md`, the deep one. Scope: the whole PR (`git diff origin/main...origin/step-09-validation`). I read `rules.md`, `contracts.md` (step 09 reads it whole), step 09's file (its Reads list is "nothing else") on the PR branch; on `origin/main`, INDEX's "Step 09 built (2026-12-17)" entry and the step 04 and 05 entries it builds on; and the PR body. To check what the PR leaves to later steps I also read the parts of steps 06 (R-0326, R-0328, R-1297), 13 (R-1208, R-1212, R-1213, R-1302), 17 (R-0366, R-0369, R-1301) and 24 (R-0237, R-0253, R-0293 to R-0301, R-0482) that name rules, `clean`, CHECK names or the types rules read.

## Verdict

The core is sound: every rule is inline code with no function pointer or trait object, a field without rules adds nothing, a model without rules gets an empty impl, and on plain `text`, `integer`, `bigint`, `real`, `double precision`, `bytea` and `text[]` columns the CHECKs refuse exactly what the app refuses (the PR's 34 rows, rerun on 18.6 and 17.11, and my own probes). The changes to step 04 and 05 code are visibility and one cloned field, with their tests whole.

PR #16 isn't ready. Seven findings block, three of them with an owner choice (S9-2, S9-5, S9-6), and two are nits. The blocking ones, in short: rules on fields the app never writes refuse every new row (S9-1); on `char(n)` and `citext` the app and the CHECK disagree (S9-2); on `json`, `jsonb`, an unknown type or `u128` on `uuid` the CHECK is SQL Postgres refuses, so the table can't be made (S9-3); a literal `default` that breaks the field's own rule compiles (S9-4); and three things the PR leaves to steps 24, 13 and 06 aren't in those steps' text (S9-5 to S9-7).

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-1 | blocks | R-0176, R-0292, choice 11 | Rules and `clean` on `identity`, `db_set` and `deprecated` fields compile, and check the placeholder the app never writes: `#[col(pk, identity, min = 1)] id: i64` refuses every new row |
| S9-2 | blocks (owner) | R-0302, choices 6, 7, 10 | On `char(n)` the CHECK's `char_length` and `IN` ignore trailing spaces and the app doesn't; on `citext` `IN` ignores case and the app doesn't. Each side takes values the other refuses |
| S9-3 | blocks | R-0302, choice 10 | `len` with `db_check` on a `String` over `json`, `jsonb` or a type morm doesn't know (`ltree`, `hstore`), and `min`/`max` with `db_check` on `u128` over `uuid`, compile, and their CHECK is SQL Postgres refuses |
| S9-4 | blocks | R-0302, R-0292, choice 3 | A literal `default` that breaks the field's own rule compiles; an `Option` field left `None` takes the default (R-0366, R-0369), which the app never checks and the CHECK refuses |
| S9-5 | blocks (owner) | R-0291, R-0295, open question 1; step 24's R-0253, R-0296, R-0299, R-0237, R-0482 | `Rules` is whole-row only (`check_rules(&self)`, `clean(&mut self)`), but step 24 needs per-field rules and `clean` (updates check only what `.set()` sends; `changes.set` cleans as it's set; `set_blocking`; views). Neither that nor open question 1 is in step 24's text or `contracts.md` |
| S9-6 | blocks (owner) | R-0292, choice 4 | Choice 4 says step 13 implements `RuleBound` for `Decimal` and `Numeric` "if they're to take bounds"; step 13's text says nothing of it, so a money field's `min = 0` is neither built nor planned |
| S9-7 | blocks | R-0302, choice 12; step 06's R-0328, R-1297 | Step 06's R-0328 fits the `_range__` and `_shape__` CHECK names but doesn't name `_rules__`; and `__CHK_{table}_{column}_rules__` is also R-1297's name for a `check` on a column called `{column}_rules` |
| S9-8 | nit | choice 3, PR body | `NonZero*` takes no `min`/`max` and `char` no `choices`, with an error saying `min` and `max` take "Rust's integers"; the PR body lists `Box<str>` and `Cow<str>` fields, which no model can have before step 13 |
| S9-9 | nit | PR body | The end-to-end block says "Postgres 18.6 and 17"; the test's CHECK texts are copied, not read from the metadata (pinned word for word by `rules_tests.rs`, so this only needs saying) |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR branch) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR branch) | 0 problems |
| `check_step_refs.py` (PR branch) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR branch) | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR branch) | 240 Decisions, 751 bindings, 0 gaps |
| `git diff origin/main...origin/step-09-validation -- plans/` | Empty: no plan file, `manifest.json` or `coverage.md` changed; no new IDs, as the PR says, so there's no manifest change to match to INDEX |
| CI on `4b206eb` | Green on both runs (push and pull request): coverage, fmt, clippy, unit, trybuild, doc, integration on 15 to 18 over TCP and Unix, pooler, msrv, features, ci |
| Merge with main | `git merge-tree` of `origin/main` and the branch: no conflicts; GitHub says `MERGEABLE`, `CLEAN` |
| Local, the PR's tests | `cargo test -p morm --lib rules_tests`: 7 passed. `cargo test -p morm-macros rules`: 7 passed. `cargo test -p morm-tests --test rules` against throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`) through `MORM_TEST_DSN`: 1 passed on each |
| Probes | Throwaway test files in `tests/tests/` of a scratch checkout of the PR head, built with `RUSTFLAGS="--cfg morm_mgr"` to print each model's CHECK text from `__MORM_META`, and SQL through `psql` on 18.6 and 17.11; deleted afterwards, nothing committed. Cited per finding |

## Requirement by requirement

- **R-0176** (the seven keys). Built: `min`, `max`, `len`, `choices`, `clean`, `blocking`, `db_check`, each parsed by the new feature, which owns the keys in `expand::FEATURES`. Misuse is refused with a message at the key: bad numbers and suffixes, `min` above `max`, empty or all-holding ranges, empty or repeated choices, a non-path `clean`, `blocking` without `clean`, `db_check` without a declarative rule, and rules on `expr` and `generated` fields (`bounds_that_cant_work_are_refused`, `other_rules_that_cant_work_are_refused`). Gap: fields the app doesn't write other than `expr` and `generated` (S9-1).
- **R-0291** (one mechanism). Built: declarative rules and `clean` in one generated `Rules` impl. Tests prove it. Whether the shape serves step 24's write paths is S9-5.
- **R-0292** (the plan's example). `the_plans_example_accepts_and_rejects_at_each_boundary` uses the plan's four lines word for word and checks each boundary; `min_and_max_hold_at_their_bounds_for_every_number` covers every integer type at its own limits, `f32` and `f64` around each bound with the next float either side, NaN and the infinities; `len_counts_characters_and_elements_at_its_bounds` covers multi-byte text (2-, 3- and 4-byte characters at each bound) and lists. `None` and `OrDefault::Default` are not checked, `Some` and `Set` are (`rules_read_through_each_wrapper_and_text_type`). `OrDefault` is only tested through `Ruled` directly: no model can have an `OrDefault` field before step 17 (R-1301), as my probe confirms (`OrDefault<i32>: SqlType` isn't satisfied); see S9-5's last bullet. `clean` is `fn(T) -> Result<T>`, called by path; a wrong signature or error type is a compile error at the `clean` (`model_clean_takes_the_fields_type.rs`).
- **R-0295** (no function pointers; nothing for a field without rules). Built and proven: the generated tokens hold no `fn (`, `dyn ` or `as fn`; a model without rules expands to `impl Rules for S {}` and names none of the rule traits; `check` returns at once on `!M::RULES`; errors are `&'static str` and `ValidationErrors` allocates only on a push.
- **R-0302** (`db_check` as a real CHECK). Built: one CHECK per field, `__CHK_{table}_{column}_rules__`, bounds as quoted literals read as the column's type, `char_length`, `cardinality` or `octet_length` (a `Vec<u8>` on `bytea`, `Option` included: my probe printed `octet_length("c")` for `Option<Vec<u8>>` and `cardinality("c")` for `Vec<u8>` on `smallint[]`), `IN` with quotes doubled, NaN refused beside a float's lone `min`, and an `f32` on `double precision` whose bound the two read differently refused at compile time (`model_db_check_bound_reads_as_the_column.rs`). The Postgres test's 34 rows agree on 18.6 and 17.11. Gaps: column types whose comparison or length differs from the app's (S9-2), CHECKs Postgres refuses (S9-3), and defaults (S9-4).

## Changes to step 04 and 05 code

`ColDef` gains `metas: Vec<Meta>` (a clone of the field's `#[col]` list); `take`, `flag`, `string`, `text`, `number`, `respan` in `model_core.rs` and `probe` in `model_types.rs` become `pub(crate)`; `expand::FEATURES` gains the rules entry and its test is renamed to include step 09. No body changed, so step 04's and 05's behaviour is untouched, and their tests pass in CI and locally. The clone costs only compile time.

## The agent's choices

1. **Hidden `Rules` trait.** Sound, and zero-cost; but its reach from step 24 is open question 1, which, with the per-field shape step 24 needs, is S9-5.
2. **Errors in field order, every broken rule.** Sound; `FieldError`'s fields match the contract's `FieldError { field, code, message }`.
3. **What a rule reads.** Sound for the types listed; `NonZero*` and `char` are left out (S9-8). Fields the app never writes are not (S9-1).
4. **Bounds as literals, checked through `DefaultLiteral`.** Sound; the `f32` and `f64` literal is passed as rustc reads it, which matches `float4in` and `float8in` (both correctly rounded). `Decimal` and `Numeric` left to step 13 without step 13's text saying so: S9-6.
5. **NaN.** Sound, and proven on Postgres both ways (`max` alone refuses NaN there because Postgres orders it above every number; `min` alone gets `<> 'NaN'`).
6. **`len` counts characters.** Sound on `text` and `varchar` in a UTF-8 database; wrong on `char(n)` (S9-2). The byte-length shortcut is correct (a character is 1 to 4 bytes).
7. **`choices` exact, case-sensitive.** Sound on `text` and `varchar`; wrong against `citext` and `char(n)` (S9-2).
8. **`clean` through `mem::take`, so `Default` is needed and a failed `clean` leaves the default.** Consistent with R-0300 ("clean changes the row you passed ... build the row again"); the compile error names the need for `Default`.
9. **`blocking` only beside `clean`, in `clean_blocking`.** Sound as far as it goes; R-0299's `set_blocking` needs a per-field form (S9-5).
10. **`db_check`.** See S9-2 to S9-4.
11. **Refused on `expr` and `generated`.** Right, but incomplete (S9-1).
12. **CHECK names not fitted here.** Fine as a deferral only if step 06 says it fits them (S9-7).

The PR's "use this when" lines cover all seven keys (`min`/`max` on one line, `blocking` with `clean`) and state the reader's use case. Nothing in the step silences a check or stops a developer, so no loud README notice is due from this step as built; S9-2's option (b) would need one.

## Findings

### S9-1 (blocks): rules on fields the app never writes check a placeholder

- **IDs:** R-0176, R-0292, choice 11.
- **File:** `crates/morm-macros/src/rules.rs`, `read` (refuses only `col.expr` and `col.generated`).
- **What's wrong:** `ColDef::inserted()` leaves out `identity`, `db_set` and `deprecated` fields too: the app never sends them on insert, and a `deprecated` field is neither written nor read. Rules on them compile, and `check_rules` reads whatever the struct holds there, which is a placeholder (`0` for an identity key before insert, the type's default for `db_set`, `None` for a deprecated column). Once step 24 runs the rules before an insert, a model with `#[col(pk, identity, min = 1)]`, the natural way to say "ids are positive", refuses every new row.
- **Evidence:** a probe model `Ident { #[col(pk, identity, min = 1)] id: i64, #[col(db_set, sql = "integer", default = "5", min = 1)] serverside: i32 }` compiles; `check_rules(&Ident { id: 0, serverside: 0 })` returns ``validation failed: `id`: must be at least 1; `serverside`: must be at least 1``. `#[col(deprecated, min = 1)] old: Option<i32>` also compiles and is checked.
- **Fix:** refuse rules and `clean` on `identity`, `db_set` and `deprecated` fields with choice 11's message ("the app never writes it"), naming which; or, if `db_set` fields should keep a rule for updates (they're `writable()`), refuse on `identity` and `deprecated` and leave `db_set` out of the insert check, which needs S9-5's per-field form. Recommendation: refuse all three now, the simplest rule that can't refuse a valid row; `db_check` on such a column is still available through R-1297's `check`. Add the cases to `other_rules_that_cant_work_are_refused`.

### S9-2 (blocks, owner): on `char(n)` and `citext` the app and the CHECK disagree

- **IDs:** R-0302, choices 6, 7 and 10.
- **What's wrong:** a `String` may sit on `bpchar` and `citext` (R-1213; both compile today), and on both Postgres's own semantics differ from the app's:
  - On `char(n)`, `char_length` ignores trailing spaces and `bpchar` equality does too, while Postgres stores and sends the value padded (R-1302 reads `bpchar` "padding included"). With `#[col(sql = "char(4)", len = "3..=4", db_check)]` the app accepts `"ab  "` (4 characters) and the CHECK refuses it (2 characters). With `#[col(sql = "char(3)", choices = "a,b", db_check)]` the CHECK accepts `'a  '`, which is what the app reads back after writing `"a"`, and the app then refuses that row on its next write (``must be one of: a, b``). Without `db_check` the second half still holds: the app refuses rows it wrote itself.
  - On `citext`, `IN ('admin', 'user')` is case-insensitive, so the CHECK accepts `'ADMIN'` from any writer, and the app refuses it.
- **Evidence:** generated CHECKs from the probes: `CHECK (char_length("c") >= 3 AND char_length("c") <= 4)`, `CHECK ("c" IN ('a', 'b'))` and on `citext` `CHECK ("c" IN ('admin', 'user'))`. On 18.6 and 17.11: `select char_length('ab  '::char(4))` is `2`; a table with `c char(4) check (char_length(c) >= 3 and char_length(c) <= 4)` refuses `'ab  '`; `'a  '::char(3) in ('a','b')` is `t`; a `citext` column with `check ("c" in ('admin','user'))` accepts `'ADMIN'`. App side: `check_rules` on `code: "ab  "` passes and on `kind: "a  "` fails, as above.
- **Options:**
  - (a) Refuse `len` and `choices` on a `String` whose `sql` is `char(n)`/`character(n)` or `citext` (with or without `db_check`), with a message pointing to `text` or `varchar(n)`, or a `clean` and R-1297's `check`.
  - (b) Follow the column: on `bpchar` the app measures and matches with trailing spaces removed (as Postgres does), and on `citext` the app matches choices case-insensitively (Unicode lowercase, as `citext` compares with `lower()`), so both sides agree; a README notice says the rule follows the column's comparison.
  - (c) Keep the app's exact semantics and make the CHECK exact too: `"c"::text IN (...)` works on `citext`, but on `bpchar` the cast to `text` drops the padding as well, so the CHECK would need padding arithmetic against the column's length: fragile.
  - **Recommendation: (a).** It is the only option with no new semantics to get exactly right; `char(n)` and `citext` columns with these rules are rare, and the user keeps both behaviours through `clean` and `check`. Test: a trybuild case for each refused pairing, and the Postgres test gains a `varchar(n)` column to show the allowed text columns still agree.

### S9-3 (blocks): `db_check` writes CHECKs Postgres refuses

- **IDs:** R-0302, choice 10.
- **What's wrong:** `len` with `db_check` writes `char_length("c")` whatever the column's type, and `min`/`max` write `"c" >= '<number>'`. Some pairings that compile make SQL Postgres refuses, so the table, and the migration that makes it, fails:
  - `String` on `json` or `jsonb` (carried per R-1213, compiles today): `function char_length(jsonb) does not exist`. Even with a cast, `jsonb` stores a normalised text, so the length the app measured isn't the stored one.
  - `String` on a type morm doesn't know (R-1208 accepts any, with a text form), such as `ltree` or `hstore`: `function char_length(ltree) does not exist`. The same `IN` list is cast to the column's type, so a choice the type can't parse also fails.
  - `u128` on `uuid` (step 05 allows it): `CHECK ("c" >= '1')` gives `invalid input syntax for type uuid: "1"`.
- **Evidence:** probe CHECK texts, built from `__MORM_META`: `CHECK (char_length("c") <= 8)` for `jsonb` and `json`, `CHECK (char_length("c") <= 8 AND "c" IN ('10.0.0.1/32', 'b'))` for a `String` on `inet` (compiles now; R-1208 will refuse it in step 13), `CHECK ("c" >= '1')` for `u128` on `uuid`. On 18.6 and 17.11, `create table ... (c jsonb check (char_length("c") <= 8))` fails as quoted, likewise `json`, `ltree`, `hstore`; `create table u1 (c uuid check ("c" >= '1'))` fails as quoted. Nothing in the PR's tests covers a column other than `text`, `integer`, `bigint`, `real`, `double precision`, `bytea`, `text[]`.
- **Fix:** with `db_check`, accept `len` and `choices` only on a text column the app measures as Postgres does (`text`, `varchar(n)`; a hand-made domain, which the macro can't see through, is refused too, or allowed with a loud README notice: the fix round says which), and `min`/`max` only on integer, float and `numeric` columns; anything else is a compile error at `db_check` naming the field, the rule and the `sql`. Without `db_check`, the rule is the app's alone and needs no change. Tests: a trybuild case with each refused pairing, and the Postgres test creating one table per allowed column family from the generated text.

### S9-4 (blocks): a `default` that breaks the field's own rule compiles

- **IDs:** R-0302, R-0292, choice 3.
- **What's wrong:** choice 3 skips `None` and `OrDefault::Default` because "the column is NULL or the database's". But a `None` on a column with a default is the default (R-0366, R-0369, step 17), and so is `OrDefault::Default`. When the macro can read the default as a literal (S4-1's `literal`), and it breaks the field's own rule, the app accepts the row and the CHECK refuses it (with `db_check`), or the database stores a value the rule forbids (without it). The macro already knows both sides at compile time.
- **Evidence:** `#[col(default = "0", min = 1, db_check)] qty: Option<i32>` and `#[col(default = "'x'", len = "2..", choices = "ab,cd", db_check)] word: Option<String>` compile; `check_rules` on `qty: None, word: None` passes. On 18.6 and 17.11, `create table d1 (id int, c int default 0 check ("c" >= '1')); insert into d1 (id) values (1)` fails with `violates check constraint`.
- **Fix:** when a field's `default` reads as a literal, check it against the field's rules at compile time: numbers through the same `DefaultLiteral` comparison as the bound (or in the macro, since both are literals), text against `len` (characters) and `choices`; a breach is a compile error at the `default` naming the rule. A default the macro can't read (an expression such as `now()`) stays unchecked, which the "use this when" line for `db_check` or the README should say. Test: a trybuild case for each rule.

### S9-5 (blocks, owner): the shape step 24 needs isn't in step 24's text or the contract

- **IDs:** R-0291, R-0295, open question 1; step 24's R-0237, R-0253, R-0296, R-0299, R-0301, R-0482, T-0013.
- **What's wrong:** `Rules` is whole-row only: `check_rules(&self, ..)`, `clean(&mut self)`, `clean_blocking(&mut self)`. Step 24 needs more than that, and its text doesn't say who builds it:
  - R-0296: on updates, rules run "only for values passed to `.set()`"; R-0253: `.apply()` runs `clean` "only on fields that were sent". `Changes<M>` holds values per column, so this needs a per-field rule check and a per-field `clean`, reachable from a column (`M::F.field` or its marker).
  - R-0299: "A value a pre hook sets through `changes.set` runs through that field's `clean` and rules as it's set", and `changes.set` on a `blocking` field is a compile error (T-0013), with `changes.set_blocking(...).await` the form to use: a per-field `clean`, and a per-column marker saying the field's `clean` is blocking, for `set` to be refused at compile time.
  - R-0237 and R-0482: `clean` and the rules apply to every view's `insert` and `update`; a view (step 07) holds a subset of the model's fields, so it too needs the model's per-field rules.
  - Open question 1: `contracts.md` freezes `Hooks: Model` without `Rules`, so generic `insert<M: Hooks>` can't call `M::check_rules`.
  - The rules' `OrDefault` path can't be tested through a model until step 17 (R-1301), and T-0337 doesn't ask for it.
- **Options:**
  - (a) Step 09 also generates the per-field form now (for example, a hidden trait on each column's marker with `check(&T, &mut ValidationErrors)` and `clean(T) -> Result<T>`, plus a `BLOCKING` const or a marker trait the `set` bound can refuse), keeping the whole-row methods as the sum of them; `Rules` becomes a hidden supertrait of `Hooks` in `contracts.md` (the PR's recommended (a)); step 24's text says it calls these. Step 17's T-0337 gains a rule on an `OrDefault` field.
  - (b) Step 09 stays whole-row; step 24's text (and step 07's, for views) says those steps extend the rules feature with the per-field form, and `contracts.md` records the supertrait.
  - **Recommendation: (a).** The rules feature is this step's; building its per-field form here keeps one owner for the generated rule code, and step 24 only calls it. Either way, the contract change and step 24's text land in the fix round, so no later session meets an unplanned gap.

### S9-6 (blocks, owner): `Decimal` and `Numeric` bounds are neither built nor planned

- **IDs:** R-0292, choice 4.
- **What's wrong:** choice 4 says "step 13 implements it for `Decimal` and `Numeric` if they're to take bounds". Step 13's text (R-1213, R-0424 and the rest) says nothing about `RuleBound`, so `#[col(min = 0)] price: Decimal`, the most common use of a bound in an app with money, will be a compile error saying `min` takes "Rust's integers and floats", with no step planned to change that.
- **Options:** (a) step 13's text gains a line: `Decimal` and `morm::Numeric` implement `RuleBound` (and `Ruled`), with the bound checked against a `numeric(p,s)` column's scale and precision at compile time and tested at each boundary on Postgres; (b) bounds stay off those types, and the README says to use `clean` or `check` for money. **Recommendation: (a)**; it is what R-0292's "declarative" promise suggests for the type R-0424 exists for.

### S9-7 (blocks): the rules CHECK's name in step 06

- **IDs:** R-0302, choice 12; step 06's R-0328 and R-1297.
- **What's wrong:** choice 12 leaves name fitting to step 06, but R-0328 names only "the range CHECKs ... `__CHK_{table}_{column}_range__`, and the shape CHECKs ... `__CHK_{table}_{column}_shape__`" as going through `fit_name`; `__CHK_{table}_{column}_rules__` isn't named, so step 06 may build without it and a long table and column name will be silently cut by Postgres. Also, R-1297 names a column's `check` `__CHK_{table}_{name}__` with the column's name: a column called `qty_rules` with `check` and a column `qty` with `db_check` both get `__CHK_t_qty_rules__` (the same holds for step 05's `_range__` and `_shape__`), which step 06's duplicate detection would refuse for a valid model, or Postgres would refuse.
- **Fix:** R-0328's text names the `_rules__` CHECKs beside the range and shape ones. For the clash, either (a) step 06's duplicate detection names both sources in its error (the `check` on `qty_rules` and the rules of `qty`), so the user renames one, or (b) the rules, range and shape suffixes move to a form R-1297's name can't produce. Recommendation: (a), since merged step 05 already uses its names and (b) touches its tests; it's a wording change to R-0328 and R-1297 in step 06's file.

### S9-8 (nit): types left out, and the PR body's text types

- `NonZeroU32` and the other `NonZero*` types take no `min`/`max` (``NonZero<u32>` takes no `min`, `max`, `len` or `choices``), though step 05 maps them as integers and the note says `min` and `max` take "Rust's integers"; `char` takes no `choices`. Either implement `Ruled`/`RuleBound` for `NonZero*` (and `RuleText` for `char` through a one-character `str`), or say "Rust's primitive integers" in the note and choice 3.
- Choice 3 and the `on_unimplemented` notes name `Box<str>` and `Cow<str>` fields; no model can have one before step 13 gives them `SqlType` (my probe: `Box<str>: SqlType` isn't satisfied). The impls are right; the PR body should say they apply once step 13 lands.

### S9-9 (nit): PR body detail

- The end-to-end block says "on Postgres 18.6 and 17"; say 17.x as run, and that `tests/tests/rules.rs` creates the table from copied CHECK texts which `db_check_writes_each_rule_as_a_check` pins word for word (rather than reading `__MORM_META`, which needs `--cfg morm_mgr`). Both are true and fine; the body should say it.

## Cleanup

The scratch checkout of the PR head, the probe files, the build directories and both throwaway servers were in `.claude/scratch/` of this reviewer's worktree (sockets under `~/.claude/scratch/r09s`), and are removed.
