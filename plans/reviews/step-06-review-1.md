# Step 06, review 1 (deep): PR #17 at `ff380ff`

Independent review of step 06 (bases, indexes and constraint names), PR #17, branch `step-06-bases-indexes`, head `ff380ff`, the whole diff against `origin/main` (`git diff origin/main...origin/step-06-bases-indexes`). Read on the PR branch: `rules.md`, `contracts.md`, step 06's file and its Reads (`proofs.md` proofs 2 and 8); on `origin/main`: INDEX's "Step 06 built", "S5-23 choice", the step 04 and 05 entries the step builds on, S5-19 (backlog) and S9-7 (step 09's review 1 and its choices), and the PR body. `plans/models/` was not read.

Probes were run against throwaway Postgres 18.6 and 17.11 servers and a throwaway two-crate workspace depending on the PR's `morm` (all in the worktree's scratch folder, since deleted).

## Verdict

PR #17 isn't ready. The core holds: names fit 63 bytes by bytes with a SHA-256 tail and never split a character; every generated name, step 05's `_range__` and `_shape__` CHECKs included, is fitted where the metadata is written; a name two constraints share, or a constraint and an index, is a compile error naming both; every index form of R-0314 builds on 18.6 and 17.11 and Postgres keeps every name as written; each `UK` conflict target is accepted as an arbiter. S5-23 holds: an `Option` through an alias is nullable, the `pk`, `identity` and `not_null` rules see through it, and `None` through an alias inserts and reads back on both servers.

Nine findings block, three of them with an owner choice (S6-5, S6-6, S6-7). The ones that make the library behave wrongly or mislead: R-0139's own example, a base with an `fk`, doesn't compile from another crate or module (S6-1); the foreign key type check compares the Rust types, not the columns, so it refuses foreign keys Postgres accepts and passes one Postgres refuses (S6-2); the duplicate rule refuses an index Postgres needs, saying one index serves both (S6-3); an explicit index name that is the table's or its key's compiles and Postgres refuses it (S6-4); an `Option` behind an alias with a literal `default` is refused with a false message (S6-9). One nit.

On R-0328's text: yes, it needs to change. S9-7's choice ("fixed as the review recommends") is a wording change to R-0328 and R-1297, and S5-19's backlog fix a change to R-0329; the code now does more than R-0329 says, with another remedy (S6-8).

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-1 | blocks | R-0139, R-0140, R-0141, choice 10 | A base's `fk = Tenant::id` resolves where the model is written, not where the base is: a model using R-0139's `Tenanted` from another crate fails with "cannot find type `Tenant`" |
| S6-2 | blocks | R-0167, R-0224, choice 5 | The foreign key check compares the fields' Rust types' casts, not the columns: `i32` on `sql = "bigint"` to an `i64` key and `u128` on `sql = "uuid"` to a `Uuid` key are refused; `i64` on `sql = "numeric"` to an `i64` key compiles, and Postgres refuses it (incompatible types) |
| S6-3 | blocks | R-0317, R-0770, choice 7 | `index(cols = "a, b")` and `index(cols = "a, b DESC")` are refused as duplicates, "one index serves both"; Postgres can't serve `ORDER BY a, b DESC` from the first |
| S6-4 | blocks | R-0329, R-0330, R-0327 | An explicit index name equal to the table's name, `{table}_pkey` or an identity's `{table}_{column}_seq` compiles; Postgres refuses the index (42P07) |
| S6-5 | blocks (owner) | R-0320, R-0329; steps 28 to 31 | Two models' generated names can be the same relation: table `a` with `unique` on `b_c` and table `a_b` with `unique` on `c` both get `__UNQ_a_b_c__`; no step's text catches it before Postgres refuses the migration |
| S6-6 | blocks (owner) | R-0140, R-0144, choice 10 | `#[col(flatten)]` in a base is refused, though R-0140 gives a base's fields "every `#[col]` option"; not raised with the owner |
| S6-7 | blocks (owner) | R-0137, R-0167, R-1297, R-0158 | R-0137 matches an existing table "with explicit index and constraint names", but a foreign key and a column's `check` take no name, and `checks(name = ..)` is wrapped as `__CHK_{table}_{name}__`, so `orders_user_id_fkey` or `orders_price_check` can't be matched |
| S6-8 | blocks | R-0328, R-0329, R-1297; S9-7, S5-19 | Step 06's text wasn't changed as S9-7's choice says: R-0328 still names only the `_range` and `_shape` CHECKs, and R-0329's remedy ("an explicit `name`") isn't what the build tells the user for a clash with a feature's CHECK |
| S6-9 | blocks | R-0186, R-0366, S5-23, choice 14 | `#[col(default = "5")] n: OptI` (`type OptI = Option<i32>`) is refused with "`Option<i32>` can't take a numeric literal `default`"; written as `Option<i32>`, it compiles |
| S6-10 | nit | PR body, `tests/tests/option_alias.rs` | Stale checker totals; the merge with PR #16 conflicts in four files, not only the shared helpers; `option_alias.rs` says its table is the one morm's DDL writes from the metadata, but it's written by hand |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github`, `--code ...` and plain (PR head) | 1302 requirements, 338 test obligations, 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap; step 41 at 98% (177,164), step 14 at 95%, step 06 at 13%. The PR doesn't touch `contracts.md` or any plan file |
| `decisions_by_step.py` | 250 Decisions, 769 bindings, 0 gaps, committed file unchanged (the PR body says 246 and 759: S6-10) |
| CI on `ff380ff` | 38/38 green (push and pull_request runs), including the new "Tables from the schema metadata" step on 15 to 18 |
| Local, 18.6 and 17.11 | `morm`, `morm-core`, `morm-macros` unit tests pass (68, 38, 51); `tests/schema.rs` and `model_meta.rs` under `--cfg morm_mgr` pass on both; `tests/option_alias.rs` passes on both. Four trybuild cases differ locally only in the `$RUST/core/src/panic.rs` note, which this machine's `rust-src` prints and CI's doesn't (CI's run passes) |
| Merge with `origin/main` (`42a0486`) | Clean (`git merge-tree`) |
| Merge with PR #16 (`89823d0`) | Conflicts in `morm-macros/src/expand.rs`, `morm-macros/src/lib.rs`, `morm-macros/src/model_core.rs` and `morm/src/lib.rs`; each is both sides adding beside each other (a `FieldIr`/`ColDef` field, a `FEATURES` entry, a module, re-exports). Step 09's `_rules__` CHECK reaches the fitting and the clash check through `Feature::constraints`, so nothing more is needed for it once merged |
| New dependencies | None. `uuid` gains `std` and `v7` (choice 11), justified in `Cargo.toml`; `getrandom` 0.4.3 was already in `Cargo.lock` |
| `manifest.json` | Unchanged by the PR, so no ID needs an INDEX entry (the S5-23 IDs change code only, as INDEX records) |

### Requirement by requirement

- **Names (R-0320 to R-0328, R-0127, T-0004):** built as written. `fit` keeps at most 52 bytes, backs off a continuation byte, adds `_`, 8 hex of the full name's SHA-256 and `__` (63 bytes); the const SHA-256 matches FIPS 180-4's vectors and a 1,000-byte input; `expr_name("lower(email)")` is `lower_email`. Every generated name goes through `object_name`; a feature's CHECKs are fitted in `__MORM_META` (`fit_all`/`fitted`), and `tests/schema.rs`'s long table gets at least three 63-byte names that Postgres keeps on 18.6 and 17.11. R-0328's text: S6-8.
- **R-0329, R-0330, R-0224:** two generated names alike, an explicit name used twice, a `checks(..)` name equal to a column `check`'s, and a feature CHECK equal to a column `check`'s (S5-19, S9-7) are compile errors naming both; an explicit name over 63 bytes (counted in bytes) is refused. Gaps: S6-4 (names Postgres already holds for the table), S6-5 (across models).
- **Bases (R-0129 to R-0144, R-0148, T-0029):** built-ins are `#[morm::base]` structs (R-0143); bases extend bases, work from a module path and from another crate (`morm_tests::bases::Owned`), carry `indexes` and `ordering`; a field in both is refused, built-in bases included. Gaps: S6-1 (a base's `fk`), S6-6 (`flatten`), S6-7 (R-0137's explicit constraint names).
- **Indexes (R-0303 to R-0317, R-0151, R-0164, R-0770, T-0028):** every option builds; every compile error for what Postgres refuses was confirmed on 18.6 and 17.11 (`unique` off btree, `include` on hash, gin and brin, sort options off btree, several columns on hash and spgist, a deferrable unique key as arbiter: "ON CONFLICT does not support deferrable unique constraints", and as a foreign key's target: "cannot use a deferrable unique constraint for referenced table"). Gap: S6-3.
- **Constraints (R-0158, R-0159, R-0152, R-0147, R-0165, R-0167, R-1297, R-0213):** built and tested on Postgres. Gap: S6-2. A foreign key to a one-column unique index with `ops = "text_pattern_ops"` (index only, not a constraint) compiles, and Postgres takes it as the key's target and as an arbiter (checked).
- **Upsert keys (R-0221, R-0307, proof 8):** `UK` and the column `UniqueKey` impls are built; each conflict target was accepted on both servers.
- **S5-23 (`6f09d3d`):** the metadata, `not_null`, `pk`, `identity` and `set null` read `Probe::<T>::NULLABLE`, so every spelling is nullable; the alias trybuild case and `option_alias.rs` hold on both servers. Gap: S6-9 (a literal `default`).
- **Changes to steps 04 and 05:** `FieldIr::emit_ty`, `Kind::Base`, the `pub(crate)` helpers, `qualified()` and `emit_ty` in `new` and the key type are additive; step 04's and 05's unit, trybuild and integration tests all pass unchanged, apart from `model_usize_and_isize.stderr` gaining the clash check's follow-on errors (choice 13) and `entry_point_bounds.stderr`'s "other types implement `UniqueKey`" help listing the new key impls (one-column primary keys).

### The agent's choices

1 (an explicit name is the whole name), 2 (unique over plain columns is a constraint), 3 (a deferrable unique key gets no `UK`, confirmed on Postgres), 4 (a one-column key is a unique key), 6 (`set null`, `set default`), 8, 9, 11 (the UUIDv7 made in the app, works on 15 to 17; features justified), 12 (`serial` counts as `int4`), 13, 14 (`new`'s arguments decided from the written type; a proc macro can't do otherwise) and 15 are sound and contradict nothing. 5: S6-2. 7: S6-3. 10: S6-1 and S6-6. Nothing is left for a later step that its text doesn't hold, apart from S6-2's fix, which may lean on step 13's `cast_name` (see there).

### Loud notices and "use this when" lines

The PR lists a "use this when" line for every new option a user writes, each from the reader's side. Nothing silences a check, so no loud README notice is due.

### What bears on the open question (composite primary key and `UK`)

- A one-column primary key is already an upsert target through `F.id` (choice 4), but has no `UK` entry, so `UK` today isn't "every key": option (b) would make `UK.pkey` the uniform spelling for both.
- Under (b), `pkey` joins the `UK` names, so a unique key whose `{name}` is `pkey` (a column called `pkey`) would collide; `keys()`'s duplicate check must include it.
- Keyset (step 15) uses a unique column's marker; a composite key has none under any option, which is unaffected.

## Findings

### S6-1 (blocks): a base's foreign key resolves where the model is written

- **IDs:** R-0139, R-0140, R-0141, choice 10; files `crates/morm-macros/src/bases.rs`, `crates/morm-macros/src/schema.rs` (`constraint_tokens`, `expand`).
- **What's wrong:** a base hands its fields to the model as tokens, and resolves their types where the base is written (`BaseField<I>`), but `fk = Tenant::id` stays a path that `#[model]` writes into `<Tenant as Model>::TABLE`, `<Tenant>::F.id` and the `UniqueKey` check at the model's site. R-0139's own example, `Tenanted` with `#[col(fk = Tenant::id, index)]`, therefore compiles in its crate only where `Tenant` is in scope, and not in a model from another crate or another module, against R-0141 ("Bases work across crates").
- **Evidence:** a library crate with `mod parents { #[model(base = "pk_only")] pub struct Tenant { .. } }`, `use parents::Tenant;` and R-0139's `Tenanted` (with `tenant_id: i64`); a second crate with `#[morm::model(table = "p_invoices", base = pbase::Tenanted)] pub struct Invoice { pub total: i64 }`: `error[E0425]: cannot find type 'Tenant' in this scope`, and the base's crate warns that `use parents::Tenant` is unused. No test has an `fk` in a base.
- **Fix:** resolve the target where the base is written, as the field types are: for example, the base emits a hidden impl per foreign key carrying what the model needs (the target's `TABLE`, its column's name and type, and the `UniqueKey` check, done in the base's crate), and the model reads it through the base's path. Add an `fk` to `morm_tests::bases::Owned` (or a second base there) and use it from `tests/schema.rs`, which doesn't import the target.

### S6-2 (blocks): the foreign key type check compares Rust types, not columns

- **IDs:** R-0167, R-0224, choice 5; file `crates/morm-macros/src/schema.rs` (`expand`, `same_str(F.own.cast(), F.target.cast())`).
- **What's wrong:** choice 5 says "a foreign key's column type must equal its target's", and R-0224 makes "foreign keys whose types don't match" a compile error. The check compares `Column::cast()`, which is the field's Rust type's `SqlType::CAST`, not the column's type an `sql` sets. So it refuses foreign keys whose columns are the same type, and passes one whose columns Postgres finds incompatible.
- **Evidence:** (1) `#[col(fk = Parent::id, sql = "bigint")] parent: i32` to `id: i64`: "the two columns' types differ", though both columns are `bigint`. (2) `#[col(fk = UParent::id, sql = "uuid")] parent: u128` to `id: Uuid`: refused, both columns `uuid`. (3) `#[col(fk = Parent::id, sql = "numeric")] parent: i64` to `id: i64` compiles; the table it describes fails on 18.6 and 17.11: `foreign key constraint "__FK_p_child_numeric_parent__" cannot be implemented ... incompatible types: numeric and bigint`.
- **Fix:** compare the two columns' SQL types as the metadata has them (the explicit `sql`, or the type inferred from the field), normalized so spellings of one type agree (`bigint`/`int8`, `serial`/`int4`, `integer`/`int4`, as step 05's `int_column` already reads integers). Where a spelling needs step 13's `cast_name` to normalize, say so in step 13's text. Trybuild cases for the three forms above.

### S6-3 (blocks): an index with another sort order isn't a duplicate

- **IDs:** R-0317, R-0770, choice 7; files `crates/morm-macros/src/schema.rs` (`IndexDef::identity`, `duplicates`), `tests/ui/fail/model_duplicate_indexes.rs` (`Repeated`).
- **What's wrong:** the identity R-0317 compares leaves out sort options, so `index(cols = "a, b")` and `index(cols = "a, b DESC")` are refused with "one index serves both", and the trybuild case pins it. They aren't the same index: a btree index can be read backwards, so a full reversal (`a DESC, b DESC`) is redundant, but a mixed order isn't, and R-0317's "same columns in the same order" doesn't call it one. The message tells the user something false and stops an index Postgres needs.
- **Evidence:** on 18.6 and 17.11, 100,000 rows, `ORDER BY a, b DESC LIMIT 5` with only `(a, b)` plans an Incremental Sort over an Index Only Scan; with `(a, b DESC)` added, a plain Index Only Scan with no sort.
- **Fix:** two btree indexes are the same when, beside the rest of the identity, each column's direction and `NULLS` order are equal, or all reversed together (`a DESC` is `a` read backwards, since `DESC` puts `NULLS FIRST` by default; Postgres's planner uses the same rule). Move `Repeated` to a pass case and keep a full-reversal duplicate as the fail case.

### S6-4 (blocks): explicit names the table already uses

- **IDs:** R-0329, R-0330, R-0327; file `crates/morm-macros/src/schema.rs` (`names`).
- **What's wrong:** an index's and a unique constraint's name is a relation in the table's schema, beside the table itself, its primary key's index `{table}_pkey` and each identity column's sequence `{table}_{column}_seq` (R-0327 names both). The clash check compares the model's indexes and constraints only, so an explicit index name equal to one of those compiles, and the table can't be built from the metadata.
- **Evidence:** `#[model(table = "invoices", indexes(index(cols = "x", name = "invoices"), index(cols = "y", name = "invoices_pkey")))]` compiles; on 18.6 and 17.11, `CREATE INDEX invoices ON invoices (x)` and `CREATE INDEX invoices_pkey ON invoices (x)` fail with `relation "..." already exists`, and on 18.6 so does an index named `inv_id_seq` on a table `inv` with an identity `id`.
- **Fix:** add the table's name, `{table}_pkey` and each identity column's `{table}_{column}_seq` (as Postgres names them when they fit in 63 bytes) to the names the check compares, refusing an explicit name equal to one with a message saying which; a trybuild case.

### S6-5 (blocks, owner): two models' generated names can be the same relation

- **IDs:** R-0320, R-0329; no step's text covers it.
- **What's wrong:** python-morm's convention joins the table and columns with `_`, so different tables can produce one name, and unique constraints and indexes share the schema's relation namespace. R-0329 checks one model only; nothing in steps 28 to 31 (manifest, schema IR, diff, lint) says two models' names are compared. An explicit index name equal to another model's table or index name is the same case.
- **Evidence:** `#[model(table = "a")]` with `#[col(unique)] b_c` and `#[model(table = "a_b")]` with `#[col(unique)] c` both compile with `__UNQ_a_b_c__`; on 18.6 and 17.11 the second `CREATE TABLE` fails with `relation "__UNQ_a_b_c__" already exists`.
- **Options:** (a) the manifest (step 28) or the diff (step 30) refuses two objects of one schema with the same relation name, naming both models and fields, before any SQL runs, and the error says to give one an explicit `name`; (b) `lint` (step 31) reports it, and the migration fails as Postgres does; (c) generated names change (break python-morm's convention). **Recommendation:** (a), in step 30's text with a test, since migrations are where every model is seen together and a refusal there loses nothing.

### S6-6 (blocks, owner): `flatten` in a base is refused

- **IDs:** R-0140, R-0144, choice 10; file `crates/morm-macros/src/bases.rs` (`base`).
- **What's wrong:** R-0140 says a base's fields come "with every `#[col]` option", and R-0144 keeps `flatten`. Choice 10 refuses `#[col(flatten)]` on a base's field ("flatten the set on the model") without the owner deciding it; `rules.md` asks to stop and ask instead of shortening a requirement.
- **Evidence:** `#[morm::base] pub struct Shipped { #[col(flatten)] pub shipping: Address }`: "a base's field can't be `flatten`: flatten the set on the model".
- **Options:** (a) build it: `#[model]` splices the base's fields before it runs the column set's callback, and the set's macro carries the handed fields through; (b) the owner narrows R-0140 to every option but `flatten`, with the error as built and a README line. **Recommendation:** (a), since a shared address or audit set on a base is the case bases exist for; (b) if (a) needs a third macro round-trip the agent can't make work.

### S6-7 (blocks, owner): R-0137's explicit constraint names

- **IDs:** R-0137, R-0167, R-1297, R-0158, R-0330.
- **What's wrong:** R-0137 matches an existing table "with explicit index and constraint names". A unique constraint can take one (`index(cols = "code", unique, name = "legacy_code_key")`), but a foreign key has no `name`, a column's `check` has none, and `checks(name = ..)` is R-0327's `{name}` inside `__CHK_{table}_{name}__`. So a table with Postgres's own names (`orders_user_id_fkey`, `orders_price_check`) can't be described, and step 30 would see a rename. The `R-0137` test checks only `serial` and the unique key.
- **Options:** (a) `fk` and `check` take an explicit name used as written under R-0330 (for example `fk_name = ".."`, `check_name = ".."`), and `checks(..)` an `explicit` form or a `constraint = ".."` key beside `name`; (b) R-0137's text says only index and unique names can be explicit, and the README says a matched table's foreign keys and CHECKs are renamed by the first migration. **Recommendation:** (a), since matching existing tables is what R-0137 promises and a rename on the first migration is a surprise; the spelling is the owner's.

### S6-8 (blocks): step 06's text after S9-7 and S5-19

- **IDs:** R-0328, R-0329, R-1297; S9-7's choice ("S9-7 is step 06's", "fixed as the review recommends"), S5-19 in `plans/backlog.md`.
- **What's wrong:** S9-7's recommended fix, which the owner took, is "R-0328's text names the `_rules__` CHECKs beside the range and shape ones" and (a), a wording change to R-0328 and R-1297 in step 06's file; S5-19's fix is "R-0329 should name the feature constraints among the names it compares, and say what to rename". The PR builds both generically but changes no text: R-0328 still names only `_range` and `_shape`, and R-0329 still says a clash is "a compile error asking for an explicit `name`", while the build (rightly) says to move the column's `check` into `checks(..)`, rename the `checks` entry, or rename the column, since a feature's CHECK has no name to give.
- **Fix:** in step 06's file, R-0328 says every CHECK name a feature generates is fitted (naming `_range`, `_shape` and `_rules` as examples); R-0329 says the comparison includes them, and a constraint and an index, and that a clash with a generated CHECK asks to rename the column or the `checks` entry; R-1297 notes its name can meet a feature's. Update `coverage.md` and `manifest.json` for the three IDs; the coordinator records the change in INDEX.

### S6-9 (blocks): a literal default on an `Option` behind an alias

- **IDs:** R-0186, R-0366, R-0369, S5-23, choice 14; file `crates/morm-macros/src/model_core.rs` (`held_ty`, `fills`, `literal_tokens`).
- **What's wrong:** S5-23 decided that nullability comes from the type, whatever its spelling. The literal-default path still reads `col.option` from the spelling: for an alias it treats the field as non-`Option`, checks the literal against the whole `Option<i32>`, and writes it into `Default`. So the same field compiles as `Option<i32>` and fails as `OptI`, with a message that's false for the field as written.
- **Evidence:** `type OptI = Option<i32>;` and `#[col(default = "5")] pub n: OptI`: `error[E0277]: 'Option<i32>' can't take a numeric literal 'default'` (twice); `#[col(default = "6")] pub m: Option<i32>` in the same model compiles, with `Default` giving `None` (R-0366).
- **Fix:** decide `held_ty` and `fills` through the type, as `nullable_tokens` does: for example, check the literal against the type's inner value when `Probe::<T>::NULLABLE`, through a hidden trait with the identity for every non-`Option` type, and leave `Default` at `None` for it. A pass case beside `an_option_behind_a_type_alias_is_nullable`.

### S6-10 (nit): records

- **IDs:** PR body; `tests/tests/option_alias.rs`.
- **What's wrong:** (1) the PR body gives `decisions_by_step.py` as 246 Decisions and 759 bindings; on the head it's 250 and 769. (2) It says the merge with PR #16 needs only the shared helpers and the `FEATURES` entry kept; `git merge-tree` conflicts in four files (`expand.rs`, both `lib.rs` files, `model_core.rs`), each trivially. (3) `option_alias.rs`'s doc says the table "is the one morm's DDL writes from the metadata"; it's a hand-written copy (the metadata is checked separately in `model_types_tests.rs`).
- **Fix:** correct the three lines (the test could build its table from `__MORM_META` under the `mgr` feature, as `tests/schema.rs` does, but the claim only needs saying right).
