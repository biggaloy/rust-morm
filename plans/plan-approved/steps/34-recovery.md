# Step 34: Rollback and crash recovery

- **Phase:** Migrations
- **Depends on:** 33
- **Can run beside:** 08, 09, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 47
- **Crates:** `morm-migrate`, `morm-admin`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these: each section from the heading that starts as named to the next heading; an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is named, that part, from its heading to the next heading:

- `29-schema-ir.md`
- `33-execution.md`
- `41-rolling.md`

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

A defined way forward from any failure.

## Deliverables

- `rollback` with `--failed` and `--orphans` and its preflight, `--decide` on `rollback`, `rollback --fast` running the down's one-transaction forms, written into `down.sql` beside the default forms and proved, `--resume`, batch cursors, `repair`, `verify`, `refingerprint`, Postgres version handling

## End-to-end check

Killing the process at every step boundary, `--resume` and `rollback` both reach the right state, and a tampered migration is refused. A decision `rollback` opens stops it with exit code `3`, with the migration's files gone too, and an answer from `migrate` doesn't cover it.

## Context from other steps

Owned elsewhere, and quoted so this step needs no other file. Nothing here needs a test in this step.

> ```
> makemigrations [--plan] [--json] [-n name] [--decide ID=OPT] [--decisions F] [--empty] [--fast]
> migrate [--plan] [--json] [--yes] [--to ID] [--resume] [--phase expand|contract] [--decide ID=OPT]
> rollback [--last N | --to ID | --orphans | --failed] [--plan] [--yes] [--accept-data-loss] [--production --reason R] [--phase contract] [--fast] [--decide ID=OPT]
> revert ID [--plan] [--decide ID=OPT]    mode [development --confirm NAME | production]    squash --to ID
> status [--json]    verify [--json]    check    lint    check-sql
> rehearse --url URL [--decide ID=OPT]    purge --older-than D | --now ID    baseline    rebase-chain
> repair --reason R     refingerprint           sql ID
> ```
>
> Step 33 owns `_morm.decisions` and the rules for `--decide`. An answer stands only for the same migration id, checksum, direction and decision ID. It's committed with a history row as soon as its decision opens, an answer that refuses exits with code `2`, an unused ID is reported and recorded nowhere, an option the decision doesn't offer exits with code `1`, and `--plan` records nothing. Preflight runs before each migration, and an op can add its own checks to it. The ledger keeps `meta.json` verbatim.
>

## Out of scope

- Production guards (step 40)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Migrations / Production is forward only

- **R-0584** **A failed migration can always be cleaned up.** `migrate --resume` is the first choice. `rollback --failed` undoes the completed steps of a migration that never finished, because no release depends on it yet.

### Migrations / Runtime guarantees

- **R-0601** **Fingerprint gate:** rollback checks the fingerprints in reverse: the read before the down, restricted as the read after the up is, to the migration's `objects` and its parent's, must match `schema_after`, and the one after it, restricted to the parent's, `schema_before`.
- **R-0605** **Postgres versions.** Catalog text can differ between majors, so `pg_major` is recorded. On a mismatch, the expected state is rebuilt by replaying the chain on the target's version in a temporary database. Without `CREATEDB` it refuses unless `--skip-fingerprint` is given. `refingerprint` handles upgrades.
- **R-0609** **Crash recovery:** preconditions make steps safe to re-run. `status` reports the exact step, `migrate --resume` continues, `rollback` undoes only completed steps, failed concurrent indexes are rebuilt, and batches resume from their cursor.
- **R-0610** **Tamper refusal:** edited or missing applied migrations are refused. `repair --reason "..."` re-signs and logs it.
- **R-0611** **LIFO rollback,** plus `rollback --orphans` for another branch's migrations, on development databases.

### Migrations / Commands

- **R-0617** `verify`: live schema vs models and ledger; read-only and safe in production. Unmanaged objects are listed as information, not as drift.
- **R-0951** `rollback [--last N | --to ID | --orphans | --failed] [--plan] [--yes] [--accept-data-loss] [--production --reason R] [--phase contract] [--fast] [--decide ID=OPT]`, where `--decide` answers a decision preflight opens, `--phase contract` changes nothing `rollback` runs and only lets through the silent narrowings step 41 holds, and `--fast` lets them through too and runs the down's one-transaction forms, as R-1191 says. `rollback` refuses a down that loses data, one whose `meta.json` holds `down_data_effect` `lossy` or `irreversible`, read from the ledger, such as one that drops a table or a column the up made, with exit code `2` before it changes anything, unless `--accept-data-loss` is given; `makemigrations` asks only about the up's lossy changes. Owner decision: a down's lossy changes are refused at `rollback`, not asked at `makemigrations`. `verify [--json]`. `repair --reason R`. `refingerprint`.
- **R-1098** **Answering a decision at `rollback`.** `rollback` runs step 33's preflight, with each op's own checks, step 30's `Op::preflight()` for the down's ops among them, read from `meta.json`'s `op_data` (`Preflight::from_op_data()`), before each migration it undoes, in direction `down`, in every form: `--last`, `--to`, `--orphans` and `--failed`. It reads `meta.json` from the ledger, so the search and the checks work when the files are gone. A decision it opens stops it with exit code `3`, and `rollback --decide ID=OPT` answers it, under step 33's rules for `--decide`, recorded in `_morm.decisions` with direction `down` and a history row. So an `up` answer from `migrate` doesn't cover `rollback`, and a `down` answer doesn't cover `migrate`, even with the same decision ID. An answer given to `migrate` survives `migrate --resume`, and one given to `rollback` survives a rerun of a `rollback` that was killed. Each down step gives, in its transaction, each value its ops read (`Op::given_value()`) the latest value the ledger holds for that setting, from any migration and either command (`StoredValue::give()`), so a chain of identity changes on one column under `rollback --to` never gives a key twice, and records its own (`Op::stored_value()`) and the empty value for each setting its ops end (`Op::ended_values()`), as step 33 says, before the step commits.
- **R-0960** **`full-chain` job.** This step sets what `nightly.yml`'s `full-chain` job runs and changes the job to run it: all up, all down, all up, across the migrations this step can run, on Postgres 15–18. Until now the job ran the same command as CI's migration suite, so the result must go beyond that suite: a job that runs only what that suite runs doesn't satisfy this. Step 49 widens it to the whole chain later. Gate the test with a Cargo feature on `morm-tests` and `required-features`, as `pooler` is. If the migration suite's command uses `--all-features` on `morm-tests`, change it so this feature stays off. Tag the test the job runs and the job itself, update the line in `tests/tests/repo_policy.rs` that pins the old command, and link the job's log from a `workflow_dispatch` run in the PR.

**R-1177** **`verify` on children and partitions.** `verify` reads the live schema through the reader's IR, so what a child or a partition holds from its parent isn't drift on that table and is checked once, on the parent. A child's or a partition's model that declares an object its table holds from its parent is reported as drift, naming the parent's object and saying the child's model declares only its own. A partition's `pk` that matches the key it holds, its comment too, under step 29's rule for a partition's key, isn't drift, and neither is a partition's model with no `pk`, while a declared `pk` that differs from that key is drift on that table, named with the key the partition holds and the parent's key. A key the partition holds on its parent's key columns under another name, such as `p3_other` or `p5_pkey1`, is drift the same way when its model declares `pk`, and the report names the partition, the key under the name it has, the parent's key and `<partition>_pkey`, and says to rename it with `ALTER TABLE <partition> RENAME CONSTRAINT <name> TO <partition>_pkey`, which renames its index too, after renaming the relation that already has that name, which it names, as for `p5_pkey1`, the same report the fingerprint gate gives. Identity a partition's column holds from its parent, under step 29's rule for a partition's identity, isn't drift on the partition, and a partition's model that declares identity is drift on that table, naming the parent's column whose identity it holds and saying to use `base = "bare"` with `pk`. A CHECK Postgres kept on an inheritance child when the parent's was dropped is listed as unmanaged, like any object no model declares.

**R-1191** **`rollback --fast` runs the down's one-transaction forms.** `--fast` means one thing on both sides: apps are stopped, so a step may run in its one-transaction form, under one lock, in place of a form built for live tables, as `makemigrations --fast` writes an up. A down step whose op writes a form for live tables, such as a foreign key added `NOT VALID` and then validated, or a column swapped online, and that has a one-transaction form, holds both in `down.sql`: `makemigrations` writes the one-transaction form beside the step's default form, marked as its `--fast` form, so `_morm.migrations` keeps it verbatim with the rest of the down, the checksum covers it, and `rollback` works with the files gone. Plain `rollback` and `rollback --phase contract` run each step's default form. `rollback --fast` runs each step's `--fast` form where the down holds one, and every other step as written, so a migration written with `makemigrations --fast`, whose down already has one form per step, runs as written. Preflight runs the checks of the forms the run will use, so a refusal that names `rollback --fast` as the way through doesn't stop that run, and one that only the `--fast` form meets, such as a table above `max_rewrite_mb`, does. `--plan` shows the forms the run would use. `makemigrations`' proof runs the down a second time from the same state with every `--fast` form, and both passes must end on the schema before the migration, with the same with-data rows, or it refuses to write the files. Each op that writes a form for live tables gives the engine its one-transaction form through the op hooks, and this step builds the mechanism with step 33's test-only op.

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0117 | suite | **Fault injection:** kill the process at every step boundary, then prove `--resume` and `rollback` both reach the right state. |
| T-0136 | suite | **Fault injection runs in CI:** the `Migration suite` step of `ci.yml`'s `integration` job runs the T-0117 tests, and the PR links that step's log showing them pass. A run of zero tests doesn't count. At step 01 it ran `cargo test --locked -p morm-migrate --all-features`, which doesn't reach `tests/` (package `morm-tests`). If its command doesn't reach these tests, change it and update the line in `tests/tests/repo_policy.rs` that pins it. |
| T-0212 | suite | **`--decide` on `rollback`:** through step 33's test-only op, after `migrate --decide` with an accepting answer, `rollback` exits with code `3`, printing the same decision ID, with nothing undone, and `rollback --decide` lets it through, with a row in `_morm.decisions` for direction `down` and a history row. That row doesn't cover `migrate` of a second migration with a new ID, and the earlier `up` row still covers the same migration on the way back up. All of this holds with the migration's files deleted, reading `meta.json` from the ledger, and for `rollback --failed` and `--to`. Fault injection: killed at each step boundary after an answer, `migrate --resume` and a rerun of `rollback` each go on with no `--decide`, and with the function changed in between, each stops with code `3` on a new ID. Step 30's checks run on the way down too: with a view on an identity's sequence made after `migrate` gave a `serial` key identity, `rollback` exits with code `2`, naming the sequence, the column and the view, with nothing undone. After `migrate` took identity off a column, with keys given and deleted since, `rollback`, files deleted too, gives the next insert the value `migrate` recorded; `migrate` after a `rollback` that dropped identity gives no deleted key. After migrations that take identity off a column, add it and take it off again, with keys given and deleted under each, `rollback --to` before the first gives the next insert a key past every one given. Each value recorded survives its migration's `rollback` and `migrate` again. |
| T-0266 | integration | **`verify` on a partition's key and identity, on Postgres 15–18:** on a partitioned table with a key on an identity column, and partitions declared by models on `base = "bare"` with `pk` on the parent's key columns, one made by `PARTITION OF`, one whose own key `ATTACH PARTITION` took over as `p3_other`, and one holding it as `p5_pkey1` beside a table named `p5_pkey`, `verify` reports no drift on the first and drift on the others, naming the partition, the key under its name, the parent's key and `<partition>_pkey`, and giving the rename, with the table `p5_pkey` to rename first. After those renames, `verify` reports none. A partition's model with `pk` on other columns, and one on `base = "common"`, are each drift on that table, naming the parent's key or its identity column. |
| T-0269 | suite | **`rollback --fast` runs the down's one-transaction forms:** through step 33's test-only op, given a live-tables form of two steps and a one-transaction form of one, `makemigrations` writes both into `down.sql`, the second marked as the step's `--fast` form, and repeat runs write the same bytes. Plain `rollback` and `rollback --phase contract` run the two-step form, and `rollback --fast` runs the one-transaction form, each ending on the schema before the migration, and `--plan` shows which. All of this holds with the migration's files deleted, reading the down from the ledger, and an edited `--fast` form is refused as tampering. A migration written with `makemigrations --fast` holds one form per step, and `rollback --fast` runs it as written. A `--fast` form whose result differs from the default form's on scratch stops `makemigrations` with exit code `2`, naming the step, with no files written. A preflight refusal that names `rollback --fast` stops plain `rollback` with exit code `2` and lets `rollback --fast` run. |
