# Step 06, review 2 (a check): PR #17 at `57437c1`

This is review 2 of step 06 (bases, indexes and constraint names), PR #17, branch `step-06-bases-indexes`, head `57437c1`. It's a check under "Review cap", not a second deep review. Scope: `git diff ff380ff origin/step-06-bases-indexes` without what the merge of main brought in, so the fix's own commits `171e774` to `57437c1` (`git diff d3cd142 57437c1`). I read these on the PR branch: `rules.md`, `contracts.md`, step 06's file (its Reads: `proofs.md` proofs 2 and 8) and step 30's R-0547. On `origin/main` (`5872a32`) I read `plans/reviews/step-06-review-1.md`, INDEX's entries "Step 06 built", "Step 06's question", "Step 06's review 1", "Step 06's review 1 choices" and "Step 06's fix round 1", and the PR body. I didn't read `plans/models/`.

Probes ran against throwaway Postgres 18.6 and 17.11 servers and a throwaway two-crate workspace (`pbase`, a library with bases, and `app`, which uses them) that depends on the PR's `morm`. A copy of the pre-fix crates (`d3cd142`) was used to tell regressions from older behaviour. All of it was in the worktree's scratch folder and has been deleted.

## Verdict

PR #17 isn't ready to merge. The question (b) and S6-1 to S6-9 are fixed as decided, and each one holds on both servers:

- `UK.pkey` is the arbiter for one-column and composite keys.
- A base's foreign key and flattened set resolve where the base is written. This holds from another crate, and through a base in a third module that extends that base.
- `numeric` to a `bigint` key is refused, as Postgres refuses it.
- A reversed btree index is a duplicate; a mixed sort order isn't.
- The table's name, `{table}_pkey` and the `_seq` names are refused, cut as Postgres cuts them (checked with a 60-byte multibyte table name).
- Explicit `fk_name`, `check_name` and `checks(constraint = ..)` names are kept exactly and clash-checked.

Three findings block:

- **S6-11 (owner).** Choice 17 refuses foreign keys between a domain and its base type, which Postgres accepts. Following the error's advice changes a column's real type.
- **S6-12.** A quoted type name and the same name unquoted are refused as "different types", against R-0167's "as Postgres names them".
- **S6-13.** On Postgres 18, an explicit constraint name equal to a NOT NULL column's own constraint name, `{table}_{column}_not_null`, compiles, and 18 refuses the table. R-0330 also says the table's name is refused for every explicit name, though choice 21 rightly lets a foreign key or CHECK use it.

None of them loses data. S6-12 and S6-13 would make the library behave wrongly: a valid model is refused, or a model that compiles fails on 18. S6-11's message misleads.

There are two nits. S6-15 is outside this PR, but it would make the library behave wrongly, so it goes to the owner, not quietly to the backlog.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S6-11 | blocks (owner) | R-0167, R-0224, R-0137; choice 17 | A domain matches only its own name, so a domain over `text` (or, from step 56, `bigint`) pointing at a `text` (`bigint`) key is refused, though Postgres accepts it; the message's two remedies both change a column's type |
| S6-12 | blocks | R-0167 | `sql = "\"email_d\""` and `sql = "email_d"` are one type in Postgres, but `canonical_type` keeps the quotes on a name it doesn't know, so the foreign key is refused, with "the two columns' SQL types differ" |
| S6-13 | blocks | R-0330, R-0329, R-0137 | Postgres 18 names each NOT NULL column's constraint `{table}_{column}_not_null`; `fk_name` equal to it compiles and 18 refuses the table (a CHECK of that name is refused when added later). R-0330's list also reads as refusing the table's name for `fk_name`, `check_name` and `constraint`, which the code (rightly) allows |
| S6-14 | nit | R-0329, R-0317 | The clash message for a feature's CHECK and R-0329 don't name `check_name`, now the simplest remedy; R-0317's "`a, b` and `a, b DESC` are allowed" needs a `name` under R-0329 |
| S6-15 | nit (to the owner) | R-0366, R-0367 (step 04), S6-9 | A literal `default` of the wrong kind on an `Option` field (`true` on `Option<i16>`, `5` on `Option<bool>`, `'x'` on `Option<i16>`) compiles, and Postgres refuses the table. Written out it did before this PR; through an alias it does since S6-9 made the alias behave as written |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 06 --code crates tests benches fuzz .github`, `--code ...` and plain (PR head) | 1302 requirements, 338 test obligations, 0 problems each |
| `check_step_refs.py` | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps (PR head and `origin/main`) |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` | PR head: 264 Decisions, 794 bindings, 0 gaps, as the PR body says; `origin/main`: 268, 801, 0 gaps; committed files unchanged on both |
| CI on `57437c1` | 38/38 green (push and pull_request runs) |
| Local unit tests | `morm` 70, `morm-core` 38, `morm-macros` 56, all pass |
| Local trybuild | Passes, apart from the four cases where this machine's `rust-src` prints a `panic.rs` note that CI's doesn't (`model_long_and_colliding_names`, `no_list_of_lists`, `option_fits_only_an_option_field`, `retry_needs_a_clone_closure`). Review 1 saw the same; CI passes |
| `tests/schema.rs`, `model_meta.rs`, `option_alias.rs` under `--cfg morm_mgr` | Pass on 18.6 and 17.11, including the new `a_base_from_another_crate_with_a_foreign_key_and_a_flattened_set` |
| Merge with `origin/main` (`5872a32`) | Clean (`git merge-tree`) |
| `manifest.json` | Changes exactly the ten IDs that INDEX's "Step 06's fix round 1" names (R-0137, R-0158, R-0167, R-0221, R-0317, R-0328, R-0329, R-0330, R-1297; R-0547). `coverage.md` follows |

### The question and S6-1 to S6-9

- **Question (b):** fixed. `UK.pkey` exists for every primary key, and its conflict target is the key's columns in order. In the fixture, a composite key `(a, b)` (`int8`, `text`), from `base = "bare"`, and a one-column key from a base were both accepted as `ON CONFLICT` arbiters on both servers. A unique column named `pkey` is refused, naming both.
- **S6-1:** fixed. `pbase::Tenanted` has `fk = Tenant::id` (with `fk_name` and `on_delete = "cascade"`) and `fk = Code::code`, where `Tenant` and `Code` are in `pbase::parents`. It's used from `app` three ways, none importing a target: directly; through `pbase::Level2`, a base in the same crate that extends it; and through `app::m::Level3`, a base in another crate that extends it (the inherited `BaseFk` path). All three compile, the tables build on 18.6 and 17.11, and the foreign keys and cascade hold.
- **S6-2:** fixed as recommended. `i32` on `bigint` to an `i64` key and `u128` on `uuid` to a `Uuid` key build. `character varying(20)` to a `varchar(20)` key builds. `BIGINT`, `pg_catalog.int8` and `CITEXT`/`citext` match. `numeric` to `bigint` is refused, as Postgres refuses it (42804, both servers). `int4` to `int8` and `text` to `varchar` are refused though Postgres takes them. That's choice 5's "must equal", which the owner kept ("fixed as the review recommends"), so it isn't raised again. What remains: S6-11 (domains) and S6-12 (quoted names).
- **S6-3:** fixed. `a DESC, b DESC` duplicates `a, b`, and so do `c NULLS FIRST` against `c DESC NULLS LAST`, `id DESC` against the primary key, `email DESC` against `#[col(unique)] email`, and `a ASC NULLS LAST, b` against `a, b`. `a, b DESC`, and `c DESC NULLS LAST` beside `c`, aren't duplicates; that matches Postgres's backward scan. A pair that isn't a duplicate still shares R-0327's generated name, so it needs a `name` under R-0329, as the pass case gives it (S6-14).
- **S6-4:** fixed, apart from S6-13. With table `tbl_éééééééééééééééééééé_x_x_x_x_x_x_x_x` (60 bytes), an identity `identity_column_long` and a `serial` `s`, Postgres 18.6 and 17.11 name the objects `tbl_ééééééééééééééééé_identity_column_long_seq`, `tbl_éééééééééééééééééééé_x_x_x_x_x_x__s_seq` and `tbl_éééééééééééééééééééé_x_x_x_x_x_x_x_pkey` (63 bytes each). An index given any of those names is refused, as are an index named after the table, its `_pkey` or an identity's or `serial`'s `_seq`. A foreign key named `{table}_pkey` is refused. One named after the table compiles, and Postgres takes it (constraint `nm` on table `nm`, both servers).
- **S6-5 (a):** R-0547 says what the owner chose, with the example and the remedy. It's plan text for step 30, so there's nothing to build here.
- **S6-6 (a):** fixed. `#[col(flatten)] addr: Addr`, in a base whose set is in another module, gives `addr_city` and `addr_zip varchar(10)` to models directly, through a base that extends it and through a base in another crate. The tables build on both servers.
- **S6-7 (a):** fixed. `fk_name`, `check_name` and `checks(constraint = ..)` are used as written (`tenanted_tenant_fk`, `invoices_owner_fkey`, `invoices_total_check` and `invoices_total_small` are in the catalog as written). Each is refused over 63 bytes, and refused when it clashes with another of the model's names. Naming a table CHECK with both `name` and `constraint` is refused.
- **S6-8:** fixed. R-0328, R-0329 and R-1297 say what the build does (nit S6-14).
- **S6-9:** fixed as decided. A literal default on an `Option` behind an alias compiles exactly where the written-out `Option` does, with `Default` giving `None`. Checked with `default = "5"`, `"1.5"`, `"1e300"`, `"true"` and `"'x'"` on `type OptS = Option<i16>`, `OptF = Option<f32>` and `OptB = Option<bool>`, each against the written-out form, on the PR head and on `d3cd142`. What both spellings now let through is S6-15.

### The fix's choices 16 to 21

- **16** (`fk_name`, `check_name`, `constraint`): sound, and each spelling is the owner's to keep; the "use this when" line is in the PR body.
- **17:** S6-11.
- **18** (a hidden `ColumnSql` per read column in every build): sound. The only cost is one more follow-on error on a field whose type already fails.
- **19** (a set's macro takes `model` or `base` to call back): sound, and it works across crates (above).
- **20** (`Option<T>` implements `DefaultLiteral`, `DefaultText` and `DefaultBool`, giving `None`): sound for S6-9. It lets through what the written-out `Option` already let through (S6-15).
- **21** (a CHECK or foreign key may share a relation's name): Postgres agrees on 18.6 and 17.11. A CHECK sharing a plain index's name is still refused (R-0329's "a constraint and an index"), which is stricter than Postgres and was settled. R-0330's text contradicts this choice: S6-13.

### The changed IDs

Each changed ID keeps what it said and adds the answer: R-0137 (the four spellings), R-0158 (`constraint`), R-0167 (`fk_name`, the unique-key target, the type rule), R-0221 (`UK.pkey`), R-0317 (sort order), R-0328 (every feature CHECK), R-0329 (constraint and index, feature CHECKs, remedies), R-0330 (names Postgres holds), R-1297 (`check_name`, the feature clash) and R-0547 (the cross-model refusal). Two say something the code doesn't do: R-0167 (S6-12) and R-0330 (S6-13).

### Regressions

None found in steps 04, 05 or 06's earlier work. Step 04's and 05's unit, trybuild and integration tests pass. The trybuild changes are new follow-on errors from choice 18 and the implementor lists that gained `Option<T>` (choice 20) and the new key impls. A flattened column couldn't be a foreign key's source or target before the fix either (`#[morm::columns]` refuses `unique` and `fk`), so `ColumnSql`'s skipping of flattened columns loses nothing.

### PR body

It's accurate, with two exceptions. The S6-4 bullet's "for a foreign key or CHECK, only the key's name clashes" isn't so on Postgres 18 (S6-13). Choice 17's "write the same `sql` on both sides" changes a column's type (S6-11).

## Findings

### S6-11 (blocks, owner): a domain and its base type in a foreign key

- **IDs:** R-0167, R-0224, R-0137; choice 17; files `crates/morm-macros/src/sql_type.rs` (`canonical_type`, `known_type`), `crates/morm/src/schema_support.rs` (`same_column_type`).
- **What's wrong:** a type the comparison doesn't know matches only its own name. So a foreign key from a domain column to a key of the domain's base type is refused, and so is the reverse, though Postgres accepts both. Which models users will write:
  - **Today.** A text-form field on a domain, because R-0367 lets a `String` sit on a type morm doesn't know: `#[col(sql = "email_d")] email: String` pointing at a `text` key, or a `String` pointing at an `email_d` key. This is the R-0137 case of matching an existing table that uses domains.
  - **From step 56.** Any `PgDomain` type. Contracts define one "over a built-in T", carried as T, and a domain id such as `UserId` over `bigint` pointing at another table's `bigint` key is the usual reason to have one.
  - **Message the user sees:** "foreign key `a` -> `Parent::label`: the two columns' SQL types differ, and a foreign key's column has its target's type. Give it the same `sql` as the target column, or a field type that maps to the same column type". Both remedies change one column's real type. On a matched table, step 30 would then migrate that column off or onto the domain, so the advice misleads. Choice 17's "write the same `sql` on both sides" does the same.
- **Evidence:** on 18.6 and 17.11, `email_d references p(label)`, `text references p(em)`, `money_id references p(id)` and `bigint references p(dom)` are all accepted (`create domain email_d as text`, `money_id as bigint`). In the fixture, `#[col(fk = Parent::label, sql = "email_d")] a: String` and `#[col(fk = Parent::em)] f: String` (target `sql = "email_d"`) are refused with the message above. An `i64` field can't sit on `money_id` today (step 05's integer rule refuses it first), so the `bigint` case arrives with step 56.
- **Options:**
  - **(a)** A domain is compared through its base type wherever the base type is known at compile time: step 56's `PgDomain` gives it (its `ColumnSql` is its base type's), and a bare `sql` naming a domain may add `sql_base = "text"` (spelling the owner's). A bare unknown name without `sql_base` stays as now, with a message that names the case and the option.
  - **(b)** A type the comparison doesn't know, on either side, passes the compile-time check. Step 30's scratch build (R-0545, real Postgres, before any migration is written) reports an incompatible pair with Postgres's message and the model and field. This gives up the compile-time check for those types only, so it needs a loud README notice.
  - **(c)** Keep it as built, with a README notice that a domain must be on both sides and the message saying so.
- **Recommendation:** (a) for step 56's `PgDomain` (no new option; the check stays at compile time), with (b) for a bare `sql` naming a type morm doesn't know, and its README notice. Of the three, only this one never refuses a model Postgres accepts and never sends the user to change a column's type. Step 56's text would need a line saying its `ColumnSql` is the base type's.

### S6-12 (blocks): a quoted name and the same name unquoted

- **IDs:** R-0167; file `crates/morm-macros/src/sql_type.rs` (`canonical_type`, the `quoted` branch).
- **What's wrong:** R-0167 compares the two columns' types "as Postgres names them". Postgres folds an unquoted name to lower case, so `"email_d"` and `email_d` name one type. But `canonical_type` keeps the quotes on a quoted name it doesn't know, and only drops them for a built-in catalog name. So the two spellings compare unequal and the foreign key is refused, with a message saying the types differ. This applies to any domain, enum, composite or extension type written quoted on one side. Contracts' `cast` writes such names "quoted as morm's DDL quotes it", so mixing the two spellings is likely once step 13's and step 56's types arrive.
- **Evidence:** `#[col(fk = Parent::em, sql = "\"email_d\"")] b: String`, with the target on `sql = "email_d"`: refused, "the two columns' SQL types differ". `sql = "Email_D"` (unquoted, folded) against `email_d` compiles. Postgres 18.6 and 17.11 accept `b "email_d" references p(em)`.
- **Fix:** in `canonical_type`, a quoted name that Postgres would give unquoted (lowercase letters, digits, `_` and `$`, not starting with a digit or `$`) gives the unquoted form, so both spellings agree. A unit test in `sql_type.rs` and a trybuild pass case. (`public.email_d` against `email_d` can't be decided without the `search_path`, so refusing it is fine. The message could say "spell the type the same way on both sides" for a name it doesn't know.)

### S6-13 (blocks): Postgres 18's NOT NULL constraint names, and R-0330's list

- **IDs:** R-0330, R-0329, R-0137; file `crates/morm-macros/src/schema.rs` (`taken`, `names`).
- **What's wrong:**
  - **NOT NULL names on 18.** Postgres 18 keeps each NOT NULL column's constraint in `pg_constraint`, named `{table}_{column}_not_null` (cut as `makeObjectName` cuts it), and a table's constraint names must differ. `taken` lists the table, `{table}_pkey` and the `_seq` names, but not these. So `fk_name` equal to a NOT NULL column's name compiles, and Postgres 18 refuses the `CREATE TABLE` built from the metadata. A `check_name` or `checks(constraint = ..)` of that name gets through `CREATE TABLE`: the CHECK takes the name and 18 renames the NOT NULL constraint `..._not_null1`. But it's refused when the CHECK is added to an existing table, as a migration adding a CHECK does. On 15 to 17 all of these work. CI runs 15 to 18, and R-0137's existing tables are where such names come from (`x_not_null` is a common hand-written CHECK name).
  - **R-0330's list.** R-0330 now says an explicit name is a compile error when it's "a name Postgres already gives the table's own objects: the table's name, `{table}_pkey`, and an identity or `serial` column's `{table}_{column}_seq`". R-0137 calls `fk_name`, `check_name` and `constraint` explicit names "used as written", which is R-0330's wording. Read that way, a foreign key or CHECK named after the table is a compile error. The code allows it (choice 21), and Postgres takes it.
- **Evidence:** the model `p_n3` with `#[col(pk)] id: i64` and `#[col(fk = N3::id, fk_name = "p_n3_a_not_null")] a: i64` compiles. Its metadata's table, `CREATE TABLE "p_n3" ("id" int8 NOT NULL, "a" int8 NOT NULL, PRIMARY KEY ("id"), CONSTRAINT "p_n3_a_not_null" FOREIGN KEY ("a") REFERENCES "p_n3" ("id"))`, fails on 18.6 with `constraint "p_n3_a_not_null" for relation "p_n3" already exists`, and builds on 17.11. On 18.6, `alter table t2 add constraint t2_a_not_null check (a > 0)` on `t2 (a int not null)` fails the same way. `p_n4` with `check_name = "p_n4_b_not_null"` builds on 18.6, and its NOT NULL constraint becomes `p_n4_b_not_null1`. A foreign key and a table CHECK named `p_n2` on table `p_n2` compile and only clash with each other, as Postgres has it.
- **Fix:** add `pg_object_name(table, Some(column), "not_null")` for each stored NOT NULL column (the primary key's included) to `taken`, as a constraint name, not a relation, refused for every constraint name. Generated `__FK_`/`__CHK_` names can't meet it. Do this on every server version, since a model must build on 18. Reword R-0330 to say which names are whose:
  - the table's and the sequences' names are refused for an index or a unique constraint (relations);
  - `{table}_pkey` and the NOT NULL names are refused for every constraint name;
  - and both are as Postgres cuts them.

  Then a trybuild case, and in `tests/schema.rs` a check on the server that the reserved names are what Postgres gives (`_not_null` only on 18, so read the major version).

### S6-14 (nit): remedies in R-0329's message and R-0317's example

- **IDs:** R-0329, R-0317; `GeneratedClash`'s message (`no_shared_name`), `model_long_and_colliding_names.stderr`.
- **What's wrong:**
  - **The clash message.** A column `check` that clashes with a feature's CHECK is told to "move the column's `check` into `checks(name = "..", sql = "..")` with another name, or give the `checks(..)` entry another name, or rename the column". R-0329 says the same. Since this round, `check_name` on the column is the simplest remedy, and neither names it.
  - **R-0317's example.** It says `a, b` and `a, b DESC` "are allowed", but without a `name` they meet R-0329 as `__IDX_{table}_a_b_btree__` twice (checked: both refused with "give one an explicit `name`"). The pass case gives one a name.
- **Fix:** name `check_name` in the message and in R-0329's remedy. Optionally, add "(each with its own `name`, R-0329)" after R-0317's example.

### S6-15 (nit for PR #17, to the owner): a literal default of the wrong kind on an `Option` field

- **IDs:** R-0366, R-0367 (step 04); S6-9; `crates/morm-macros/src/model_core.rs` (`literal_check`).
- **What's wrong:** R-0367 checks a literal default against a non-`Option` field. An `Option` field's literal is left to the database and isn't checked at all. So `#[col(default = "true")] a: Option<i16>`, `#[col(default = "5")] c: Option<bool>` and `#[col(default = "'x'")] e: Option<i16>` compile, and Postgres refuses the table: "column "a" is of type smallint but default expression is of type boolean", "... boolean but default expression is of type integer", and `invalid input syntax for type smallint: "x"` (18.6 and 17.11). Written out, all three compiled on `d3cd142` too, so this isn't this PR's regression and nothing in PR #17 needs to change for it. Through a type alias, they were refused before S6-9 (with S6-9's false message) and compile now, as the owner decided.
- **Why it's raised:** it would make the library behave wrongly, since a model that compiles can't be migrated. Under "Review cap" item 5 it isn't queued quietly. Recommended: a step 04 follow-up checks the literal's kind (number, `true`/`false`, quoted) against an `Option` field's inner type, or its column, through the type as S6-9 does. The owner decides whether that's now or in the hardening pass with a README notice.

## Is PR #17 ready to merge?

No. S6-12 and S6-13 need a focused fix. S6-11 needs the owner's choice first; its fix may move into step 56 if the owner picks (a). Under "Review cap", review 3 follows the fix. S6-14 goes to the backlog. S6-15 goes to the owner, as above.
