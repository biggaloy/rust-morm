# Step 30, review 1 (deep): PR #34 at `ca66051`

This is the independent review of step 30 (diff and typed ops): PR #34, branch `step-30-schema-diff`, head `ca66051`. It covers the whole PR (`git diff origin/main...origin/step-30-schema-diff`).

**Read on the PR branch:**
- `rules.md`
- `contracts.md`
- `steps/30-schema-diff.md`
- its "Reads" list: `29-schema-ir.md`, and the parts of `39-safe-forms.md` that step 30's text names (R-1157, R-1158, R-1160, R-1168, R-1184, the safe forms table)

**Read on `origin/main` (`439e09e`):**
- INDEX's "Step 30 built (2026-12-25)" and "Step 30's questions (2026-12-25)"
- the PR body

To answer the brief on choice 7 (the PR body's choice 11), I also read the parts of `32-proof-files.md`, `33-execution.md` and `34-recovery.md` that name preflight and op checks. `plans/models/` wasn't read or run. The owner's answers to the PR's Q1 to Q3 are taken as settled.

**Numbering.** The brief's choices 2, 4 and 7 are the PR body's choices 3 (what counts as widening), 6 (a changed generated expression drops and re-adds the column) and 11 (preflights built here, called later). This file uses the PR body's numbers.

**Postgres probes** ran on a throwaway Postgres 18.6 in this worktree's `.claude/scratch/`, over a socket under `~/.claude/scratch/`. No 15, 16 or 17 server could be run locally. Claims about 15 and 16 come from PR #34's CI logs (pull-request run 51652801098, job 159662738674, `integration (pg 15, tcp)`).

## Summary

**Blocks: 10 (S30-1 to S30-10).** S30-6, S30-7 and S30-10 are design questions for the owner.

- **S30-1 loses data and misleads (R-0556, R-0553, choice 6):** a column that stops being generated is dropped and added back empty. Its `drop_column` declares `none`, so the values are lost with nothing saying so. `ALTER COLUMN ... DROP EXPRESSION`, on every supported version, keeps them. The drop and add also lose the column's privileges silently.
- **S30-2 behaves wrongly (R-0558):** the planner orders columns of one rank by name. So valid diffs fail on Postgres:
  - a new generated column added before the new column it reads;
  - a dropped column dropped before the generated column that reads it;
  - a type change on a column a generated column reads.
- **S30-3 behaves wrongly (R-0558):** `drop_extension` (rank 7) runs before `set_type` (13) and `set_default` (14). A column that moves off an extension's type, or a default that stops calling its function, makes `DROP EXTENSION` fail.
- **S30-4 behaves wrongly and misleads (R-0554, R-0558):** a type change on a column in a foreign key takes `ACCESS EXCLUSIVE` on the other table too. `set_type` declares only its own table, so the step doesn't lock the other table first, and `lint` and `--plan` would show the wrong locks.
- **S30-5 behaves wrongly (R-1200):** "any other op that drops identity" gets no preflight. `drop_column` of an identity column and `drop_table` of a table with one fail partway with a Postgres error, instead of being refused with exit code `2` before the first step.
- **S30-6 misleads; design question (R-0553, R-0556):** `drop_identity` declares `none`, but its inverse starts the identity after the column's highest value. A down then gives out again keys the dropped sequence already gave.
- **S30-7 behaves wrongly; design question (R-1132, extends Q3):** on Postgres 15 and 16, `add_identity` on a partitioned table leaves the partitions with no identity, as Q3 found for R-1199's op. Q3's answer covers only R-1199's op.
- **S30-8 test gap (T-0119, R-0556):** the "with rows" half of the end-to-end test compares row counts only, never values. An op that loses values but declares `none`, as in S30-1, would pass.
- **S30-9 missing README notices:** none was added for the refusals this step adds: R-0547's name clash, R-1200's shared sequence, and the 15 and 16 refusal Q3 adds.
- **S30-10 plan gap; design question (R-1200, T-0274, choice 11):** steps 32 to 34 say only, in general, that an op can add checks. No step's text or test obligation says that `makemigrations`, `migrate` and `rollback` run these preflights, or how `migrate` gets them from the files. Nothing proves the command-level part of T-0274.

**Nits: 6 (S30-11 to S30-16),** for `plans/backlog.md`.

**Is PR #34 ready, apart from the owner's answers to Q1 to Q3?** No.
- S30-1 to S30-5, S30-8 and S30-9 need the fix round.
- S30-6, S30-7 and S30-10 need the owner's answers first.
- CI is green on both runs of the head.
- Every checker is clean.
- The branch merges cleanly with `origin/main` (`439e09e`) and with step 14's branch `step-14-statements`.

## What was checked and holds

### Built as written and tested on real servers

- **R-0547:** `check_names` runs first in `model_ddl`, before any SQL. It refuses two tables, indexes, unique or exclusion constraints, or `<table>_pkey`s that share a name in one schema. The message names both models, their fields and `name`. `Error::exit_code()` gives `2`.
- **R-0548:** columns are compared by name. `column_position_is_not_compared` shows it on Postgres.
- **R-0551 to R-0557:** every `OpKind` has forward SQL, an inverse, locks with `rewrite` and `scan`, a mode, a data effect and a precondition. Every field the IR records on a table, column, key, constraint and index is compared by the diff. Every kind is exercised forward or as an inverse on 15 to 18. Apart from S30-4, the declared lock modes match `pg_locks` on every version CI runs, for the cases tested. I checked against Postgres's lock rules:
  - `VALIDATE` takes `SHARE UPDATE EXCLUSIVE` and `ROW SHARE`;
  - a foreign key takes `SHARE ROW EXCLUSIVE` on both tables;
  - dropping one takes `ACCESS EXCLUSIVE` on both (probed on 18.6);
  - `CREATE INDEX` takes `SHARE`;
  - `COMMENT ON TABLE` and `COMMENT ON COLUMN` take `SHARE UPDATE EXCLUSIVE`.

  Each precondition I read is false before its op and true after. A multi-statement op is atomic inside its `tx` step.
- **R-0558:** foreign keys are dropped first and added last, so a cycle needs no order. Drops come before creates, and a schema is dropped last. Each `tx` step begins with `LOCK TABLE` in name order. S30-2, S30-3, S30-4 and S30-11 are the exceptions.
- **R-0987:** `ending_step()` starts a new step after the op.
- **R-1132:** `setval(ident, max, true)` on the sequence `pg_depend` `'i'` names, in the same `DO` block as `ADD GENERATED`. On an empty table it stays at its start. S30-7 is the exception.
- **R-1175:** a parent's objects give one op, on the parent. A partition's matching held key gives no op. `p3_other` gives one `change_primary_key`, a rename.
- **R-1199:** the op and its inverse follow the requirement step by step:
  - the table's `ACCESS EXCLUSIVE` lock is taken first;
  - each sequence the default calls is locked with a same-value `ALTER SEQUENCE`, and its next value is read from `last_value`, `is_called` and the increment;
  - the default and the owned sequence are dropped;
  - identity is added with `SEQUENCE NAME`, and its sequence is found through `'i'`;
  - `setval(..., false)` sets the greater value;
  - privileges and comment are copied;
  - the inverse rebuilds the sequence from the definition with its owner, and moves a sequence it doesn't own forward only.

  The tests cover every case T-0274 lists, with the 15 and 16 behaviour recorded as Q3 asks.
- **R-1200:** the op's check allows only the column's default on its table and its partitions. The inverse's check, and `drop_identity`'s, allow nothing. Each message names the sequence, the column and each dependent, and says what to do. S30-5 and S30-10 are the exceptions.
- **T-0074 and T-0183:** `model_checks.rs` builds real `#[model]`s on scratch, migrates through the diff, and gets `23514` for writes outside the range or the labels. A variant added and then removed each gives `drop_constraint` plus `add_constraint`.
- **Choice 3 (widening):** every change it calls widening keeps every value: a wider integer, a longer or unbounded `varchar`, and `text` or `varchar` from any `varchar` or `text`. A collation change on the same text type keeps values too. Everything else is `lossy`, which is safe, though too broad in places (S30-14).
- **Choices 1, 2, 4, 5, 7 to 10 and 12** are sound and contradict nothing in the plan, `contracts.md` or a decision. Choice 6 is S30-1 and S30-2. Choice 11 is S30-10.

### CI

Both runs of `ca66051` are green: push run 51652795146 and pull-request run 51652801098. The PR body links jobs of the pull-request run.

In the pg 15 TCP job:
- `Migration suite` ran `identity` 6 and `ops` 8, with both feature sets.
- The new step ran `model_checks` 2.

The workflow parts:
- **`Migration suite`:** `shell: bash` gives `pipefail`, so `cargo test ... | tee` fails the step when a test fails. The `grep` fails it when the end-to-end test didn't run. That's right for T-0135.
- **`model_checks`:** runs under `RUSTFLAGS=--cfg morm_mgr` with its own target directory, and its `grep` needs both tests.
- **`repo_policy.rs`:** pins both new commands exactly as `ci.yml` writes them.

### Checks

- `check_coverage.py --step 30 --code crates tests benches fuzz .github`: 1308 requirements, 346 test obligations, 0 problems. Plain: the same.
- `check_step_refs.py`: 0 gaps.
- `budget.py`: passes, with 0 steps over the cap; step 41 is at 177,856.
- `decisions_by_step.py`: 0 gaps.
- The PR touches no file under `plans/`, so `manifest.json` is unchanged and no ID needs an INDEX entry.
- `git merge-tree` of the branch with `origin/main` (`439e09e`), and with `origin/step-14-statements`, has no conflicts.

## Findings

### S30-1 (blocks): a column that stops being generated loses its values, declared `none`

- **ID:** R-0556, R-0553, R-0526; choice 6
- **File:** `crates/morm-migrate/src/diff.rs` line 211, `crates/morm-migrate/src/ops.rs` line 1621
- **What's wrong:** `if was.generated != col.generated` drops the column and adds it back, whatever the change. `drop_column` of a generated column declares `DataEffect::None`. For `Some(_) -> None`, where a model keeps the column but drops `generated`, the column comes back empty: every value is gone, and the op says nothing was lost. The drop and add also take the column's privileges (`attacl`) with them. They're part of R-0528's grants, so a later grant diff of chain against models sees no difference, and nothing puts them back. This also holds for a changed expression.
- **Evidence:** on 18.6, a `STORED` column holding 2 and 4:
  - `DROP COLUMN g; ADD COLUMN g int` read `g` as NULL on both rows;
  - `ALTER COLUMN g DROP EXPRESSION` kept 2 and 4.

  `DROP EXPRESSION` exists from Postgres 13, and `SET EXPRESSION` from 17. Choice 6's reason, "15 and 16 have no `SET EXPRESSION`", only covers a changed expression.
- **Would it lose data or mislead?** It loses data, and it misleads, since the op says `none`.
- **Fix:**
  - `Some -> None`: one op, `ALTER COLUMN ... DROP EXPRESSION`, with `none`. Its inverse, which drops the column and adds it back generated, replaces whatever was written since, so it declares `lossy`.
  - A changed expression: `SET EXPRESSION` on 17 and 18, which keeps the column, its privileges and what depends on it. On 15 and 16, the drop and add, with the column's privileges read from `attacl` and given back in the same transaction, as R-1199's op does for a sequence.
  - A test for each, with values (S30-8).

### S30-2 (blocks): valid diffs that involve a generated column fail in the plan's order

- **ID:** R-0558; choice 6
- **File:** `crates/morm-migrate/src/plan.rs` lines 81, 87, 88 and 163; `crates/morm-migrate/src/diff.rs` `column_ops`
- **What's wrong:** ops of one rank on one table are ordered by column name. A generated column depends on the columns it reads, so:
  - (a) adding `area GENERATED ALWAYS AS (width * 2)` with a new `width` runs `area` first;
  - (b) dropping both `b` and its generated `g` drops `b` first;
  - (c) `set_type` on a column a generated column reads is refused by Postgres, and the diff gives no rebuild of the generated column.
- **Evidence:** on 18.6:
  - (a) failed with `column "width" does not exist`;
  - (b) failed with `cannot drop column b of table r3 because other objects depend on it`;
  - (c) failed with `cannot alter type of a column used by a generated column`.

  `CREATE TABLE` with the same two columns in that order worked, so only `add_column` is affected.
- **Would it make the library behave wrongly?** Yes. The migration fails on a diff the models make valid.
- **Fix:**
  - Within `add_column`'s rank, put a generated column after the plain ones, and within `drop_column`'s, before them. Or order by what each expression `mentions`.
  - For (c), add every generated column whose expression mentions a retyped column to `rebuilt`, as `touches` does today. Its drop then comes before the type change and its add after it, with S30-1's privileges carried.
  - Add a case for each to `ops.rs`.

### S30-3 (blocks): an extension is dropped before the columns and defaults that use it change

- **ID:** R-0558
- **File:** `crates/morm-migrate/src/plan.rs` `rank`: `DropExtension` 7, `SetType` 13, `SetDefault { to: Some }` 14
- **What's wrong:** a diff that changes a `citext` column to `text` and drops `citext` runs `DROP EXTENSION` while the column still has the type. So does one that changes a `DEFAULT uuid_generate_v4()` to `gen_random_uuid()` and drops `uuid-ossp`. Neither uses `CASCADE`, so the step fails. The same holds for an index's operator class or a CHECK, whose re-add comes later, at rank 17.
- **Evidence:** on 18.6, `DROP EXTENSION citext` with a `citext` column, and `DROP EXTENSION "uuid-ossp"` with a default calling `uuid_generate_v4()`, both failed with `cannot drop extension ... because other objects depend on it`.
- **Would it make the library behave wrongly?** Yes. A valid diff fails.
- **Fix:** drop extensions after every column, default, constraint and index change, just before the schema drops. Nothing created in the same plan can need an extension the after-schema doesn't have. Add a case to `ops.rs`.

### S30-4 (blocks): a type change on a foreign key's column locks the other table, undeclared

- **ID:** R-0554, R-0558
- **File:** `crates/morm-migrate/src/ops.rs` `locks()`, `OpKind::SetType`
- **What's wrong:** `ALTER COLUMN ... TYPE` on a referenced key, or on a referencing column, rebuilds the foreign key and takes `ACCESS EXCLUSIVE` on the other table. `set_type` declares only its own table. So the step's first `LOCK TABLE`s leave out a table the step then locks partway, out of name order. R-0558's rule is broken, and a deadlock with a session locking the tables the other way becomes possible. `lint` and `--plan` would also show a lock the op doesn't take alone.
- **Evidence:** on 18.6, with `c.p_id REFERENCES p(id)`, inside the transaction:
  - `ALTER TABLE p ALTER COLUMN id TYPE bigint` held `AccessExclusiveLock` on `c`;
  - `ALTER TABLE c ALTER COLUMN p_id TYPE bigint` held `AccessExclusiveLock` on `p`.

  No case in `ops.rs` changes a type on a foreign key's column, so the lock test doesn't reach it.
- **Would it make the library behave wrongly or mislead?** Both. It risks a deadlock, and it shows the wrong locks.
- **Fix:** give `SetType` the foreign keys that hold the column, from the before schema: this table's own, and those on other tables that reference it. Declare `ACCESS EXCLUSIVE` and a scan on each other table. Add a case to `ops.rs`, whose lock check then covers it on 15 to 18. Step 39 and step 60 decide how such a change runs live, but the op's declared locks must be right in every form.

### S30-5 (blocks): other ops that drop identity have no preflight

- **ID:** R-1200
- **File:** `crates/morm-migrate/src/ops.rs` `preflight()`, line 1817
- **What's wrong:** R-1200 says the check refuses "R-1199's inverse, and any other op that drops identity". Only `replace_identity_with_default` and `drop_identity` have it. Some ops drop the identity's sequence and have no preflight:
  - `drop_column` of an identity column;
  - `drop_table` of a table with one.

  The same holds for a `serial` column's owned sequence, which `DROP COLUMN` drops with it.
- **Evidence:** on 18.6, with a view on `t4_id_seq`:
  - `ALTER TABLE t4 DROP COLUMN id` failed with `cannot drop column id of table t4 because other objects depend on it`;
  - `DROP TABLE t4` failed with `cannot drop table t4 because other objects depend on it`.

  Both fail partway, with exit code `1`, after any earlier step has committed. R-1200 wants exit code `2` before the first step, with nothing changed.
- **Would it make the library behave wrongly?** Yes.
- **Fix:**
  - Give `drop_column` `identity_sequence_check` when the column has identity.
  - Give `drop_table` one for each identity column.
  - Do the same for an owned sequence the column or table takes with it (the `'a'` check, allowing nothing but that column's own default).
  - Test each.

### S30-6 (blocks; design question): `drop_identity`'s inverse gives out keys again

- **ID:** R-0553, R-0556
- **File:** `crates/morm-migrate/src/ops.rs`: `DropIdentity` has `DataEffect::None`, and its inverse is `AddIdentity`
- **What's wrong:** `DROP IDENTITY` drops the identity's sequence and its position. The inverse adds identity back and sets it after the column's highest value. A key given out and then deleted is given out again after a down. R-1199 is built so that "no key the old sequence gave is given again, even one whose row was deleted". The plain op gives that up, while declaring `none`.
- **Evidence:** on 18.6, an identity table held 1 to 5 and 4 and 5 were deleted. After `DROP IDENTITY`, `ADD GENERATED` and `setval(max)`, the next insert got 4.
- **Would it mislead a user?** Yes. Its data effect says nothing was lost, and a down gives out keys again.
- **Options:**
  - (a) `drop_identity` declares `lossy`, and its doc says the inverse restarts after the highest value.
  - (b) Its forward op stores the sequence's next value in `meta.json`'s `op_data` (R-0989, step 32), and the inverse sets the greater of that and the value after the highest.
  - (c) Its forward op keeps the sequence: it reads the sequence's state, drops the identity and re-creates the sequence it had under its name, unowned. The inverse then takes it back, as R-1199's op does.

  **Recommendation: (a) now**, since the op can't carry a run-time value until step 32 exists. Ask whether step 32 should then add (b).

### S30-7 (blocks; design question): on Postgres 15 and 16, `add_identity` on a partitioned table leaves the partitions without it

- **ID:** R-1132; it extends Q3
- **File:** `crates/morm-migrate/src/ops.rs` `add_identity_sql`, `crates/morm-migrate/tests/ops.rs` line 659
- **What's wrong:** R-1199's op runs `ADD GENERATED ... AS IDENTITY` on the parent. On 15 and 16 that left every partition with `attidentity` empty and no default, so a direct insert into a partition failed with `23502`. That's Q3, which the owner answered (a), for R-1199's op only. `add_identity` runs the same statement on the parent, so it meets the same result. `what_a_child_or_a_partition_holds_yields_one_op_on_the_parent` adds identity to `pt` on 15 and 16 and passes, because the reader reads identity on the parent alone. It never inserts into a partition.
- **Evidence:** pg 15 CI job 159662738674 passes `identity.rs` line 373: `["pa", "pb", "ptd"]`, partitions with no identity after the statement both ops run.
- **Would it make the library behave wrongly?** Yes, on 15 and 16. Writes straight into a partition fail after the migration.
- **Options:**
  - (a) Extend Q3 (a) to every op that adds identity to a partitioned table's column on 15 and 16 (`add_identity` here), refused with exit code `2` and named in R-1132's and T-0274's wording.
  - (b) Treat `add_identity` differently from R-1199's op.

  **Recommendation: (a)**, written by the same fix round as Q3, with a test that inserts into a partition on each version.

### S30-8 (blocks): the end-to-end test with rows never compares values

- **ID:** T-0119, R-0556
- **File:** `crates/morm-migrate/tests/ops.rs` line 426 onward
- **What's wrong:** "With rows: every row is kept by every op that isn't lossy" checks `count(*)` per table after up and after down. An op that empties a column but declares `none` keeps every row, so S30-1 would pass if it were a case. T-0119's "with and without data" is meant to show the ops keep data. A count shows the rows are still there, not that their values are.
- **Would it mislead?** Yes. The test reads as proof that no undeclared loss happens.
- **Fix:**
  - Compare each table's rows, as `SELECT t::text FROM t ORDER BY 1` over the columns that both sides share and no `lossy` op touches, before up, after up and after down.
  - Add cases for S30-1's `DROP EXPRESSION`, S30-2 and S30-3.

### S30-9 (blocks): no README notice for the refusals this step adds

- **ID:** the common rule on loud notices; R-0547, R-1200
- **File:** `README.md`, unchanged by the PR
- **What's wrong:** these stop a developer:
  - R-0547's name clash refuses `makemigrations`' model build;
  - R-1200's check refuses `migrate` and `rollback` while something shares the sequence;
  - Q3 (a) adds a refusal of R-1199's op on a partitioned table on 15 and 16.

  The rule wants a loud README notice for each: what it does, when it's right, what you give up and how to proceed. None was added, and no later step's text owns them.
- **Would it mislead a user?** It leaves the user untold.
- **Fix:** add a notice for each to `README.md`'s Notices, in the README's form, in the fix round. Q3's notice can go in with Q3's wording.

### S30-10 (blocks; design question): nothing wires these preflights into the commands, or tests that they are

- **ID:** R-1200, T-0274; choice 11
- **File:** `steps/32-proof-files.md`, `33-execution.md` and `34-recovery.md`
- **What's wrong:** the brief asks whether steps 32 to 34's text says they call these preflights. Each says so only in general:
  - step 32's R-0593: "An op can add checks of its own at this point, on this database";
  - step 33's R-0608: "An op can add preflight checks of its own, which run with these and can refuse the run with exit code `2`";
  - step 34's R-1098: `rollback` runs "each op's own checks".

  None says that the `Op::preflight()` checks built here are what run. None says how `migrate`, which runs from `morm-migrations/` alone with no models and no `Op` values, gets each check's SQL, presumably as `op_data` in `meta.json` (R-0989). No test obligation in those steps repeats T-0274's command-level part: `makemigrations` where scratch shows a dependent, and `migrate` on the live database, exit with code `2`, with `rollback` refusing the inverse. Step 30 can't test that part, because those commands don't exist yet. As planned, it is never proved.
- **Would it make the library behave wrongly?** It could. A step 32 to 34 that doesn't run them lets R-1199's op run past an inheritance child's default, which then fails its inserts with `23502`, as R-1200 measured.
- **Options:**
  - (a) Through the plan-change path, add to steps 32, 33 and 34 a sentence and a test obligation each:
    - every op's `preflight()` runs: on scratch at `makemigrations`, and from `meta.json` at `migrate` and `rollback`;
    - each check's SQL is stored under `op_data`;
    - R-1200's cases exit with code `2`.
  - (b) Rely on R-0608's general test in step 33.

  **Recommendation: (a).** Step 30's T-0274 then has its command-level part proved where the commands are built.

### S30-11 (nit): two lock modes in one step can merge to one that doesn't cover both

- **ID:** R-0558
- **File:** `crates/morm-migrate/src/plan.rs` `locks()`
- **What's wrong:** the step's lock for a table is the highest `LockLevel` in enum order. `SHARE` from `create_index` and `SHARE UPDATE EXCLUSIVE` from `set_table_options`, or from a comment, on one table give `SHARE`. `SHARE` doesn't conflict with another session's `SHARE`, so the later `SHARE UPDATE EXCLUSIVE` can still wait partway. Two such sessions can deadlock. Step 33's one-migrator lock makes this rare.
- **Fix:** when the modes combine to no single one of them that conflicts with everything each conflicts with, take `SHARE ROW EXCLUSIVE`.

### S30-12 (nit): "use this when" lines are missing for several public calls

- **File:** PR body
- **What's wrong:** the PR adds these with no line:
  - `Op::new`, `Op::sql`, `Op::inverse`, `Op::locks`, `Op::mode`, `Op::data_effect`, `Op::kind`, `Op::name` and `Op::table`;
  - `Plan::ops`;
  - `Precondition::sql` and `Preflight::sql`;
  - `TxMode::as_str` and `DataEffect::as_str`;
  - `LockLevel::sql` and `LockLevel::pg_locks_mode`;
  - `ops::KINDS`.
- **Fix:** add a line for each, or make the ones meant only for tests `#[doc(hidden)]` or crate-private.

### S30-13 (nit): the PR body's records

- **File:** PR body
- **What's wrong:**
  - Choice 3's "a dropped generated column is `none`" and choice 6's reason leave out `DROP EXPRESSION` (S30-1).
  - "Each `tx` step starts with `LOCK TABLE` on every existing table it touches" isn't true for S30-4.
- **Fix:** correct both after the fix round.

### S30-14 (nit): some type changes that keep every value are declared `lossy`

- **ID:** R-0556; choice 3
- **File:** `crates/morm-migrate/src/ops.rs` `widens`
- **What's wrong:** these keep every value but read as `lossy`, which may ask a needless decision in a later step:
  - `numeric(p,s)` to `numeric(p',s)` with `p' >= p`, or to unbounded `numeric`;
  - `real` to `double precision`;
  - `timestamp(n)` to `timestamp(m)`, or to unbounded, with `m >= n`.
- **Fix:** add them, or leave it as a safe over-declaration and say so in choice 3.

### S30-15 (nit): a comment on a partition's declared `pk` is never compared

- **ID:** R-1183, R-1175
- **File:** `crates/morm-migrate/src/schema.rs` `key_matches`, `crates/morm-migrate/src/diff.rs` key match
- **What's wrong:** a held key that matches gives no op, and `HeldKey` has no comment. So a comment the partition's model puts on its `pk` gives no `set_comment`, and `matches` reads the table as equal.
- **Fix:** record the held key's comment and compare it, or say a partition's `pk` comment isn't managed.

### S30-16 (nit): an identity column's type change makes `set_identity` read as done before it runs

- **ID:** R-0557
- **File:** `crates/morm-migrate/src/ops.rs` `done()`, `SetIdentity`
- **What's wrong:** `integer` identity to `bigint` identity gives `set_type` and `set_identity`. On 18.6, `ALTER COLUMN ... TYPE bigint` alone changed the identity's sequence to `bigint` with `bigint`'s maximum, so `set_identity`'s precondition is already true when it comes. Skipping it is harmless, but `check_ops` in `ops.rs` asserts that every precondition is false before its op, so a case with this change would fail there.
- **Fix:** compare `seqtypid` in the precondition and set `AS` in the SQL, or leave out the `set_identity` the type change makes.

## Cleanup

- The throwaway Postgres 18.6 and its socket directory were removed: this worktree's `.claude/scratch/` and `~/.claude/scratch/s30r1`.
- No cargo build was run.
