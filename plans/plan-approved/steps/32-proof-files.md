# Step 32: Proof pipeline, files and decisions

- **Phase:** Migrations
- **Depends on:** 31
- **Can run beside:** 08, 09, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 47
- **Crates:** `morm-migrate`, `morm-admin`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these: each section from the heading that starts as named to the next heading; an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is named, that part, from its heading to the next heading:

- `29-schema-ir.md` › Migrations / Source of truth
- `33-execution.md` › Migrations / Commands
- `33-execution.md` › Migrations / Runtime guarantees

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Write a migration only after it's proven, with decisions as explicit data.

## Deliverables

- `makemigrations`, the five-part proof, decisions and their IDs, `up.sql`, `down.sql`, `meta.json`, deterministic output, exit codes, `min_postgres` and extension checks

## End-to-end check

`makemigrations` on a changed model writes byte-identical files on repeat runs, and refuses to write when any proof part fails.

## Context from other steps

Owned elsewhere, and quoted so this step needs no other file. Nothing here needs a test in this step.

> **How it fits together:** `morm-admin` holds the engine. When a command needs the models, it builds and runs `morm-mgr` to get the manifest. Commands that don't need models (`migrate`, `rollback`, `status`, `purge`) run from `morm-migrations/` alone, so a production host needs `morm-admin` and no Rust toolchain. The app binary carries no migration code or schema metadata, apart from the short per-model column list `check_schema` reads.
>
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

## Out of scope

- Running migrations (step 33)
- Answering a decision at `migrate` (step 33) and `rollback` (step 34)
- Deciding a migration's `phase`: `meta.json` holds `phase` as `null` until step 41 decides it. Owner decision: step 32's question 1.
- Asking about a down's lossy changes: `makemigrations` asks about the up's only, and `rollback` refuses a lossy down unless `--accept-data-loss` is given (step 34). Owner decision: step 32's question 2.
- Rename evidence about rows and sizes, which reads "not known on scratch", since scratch holds no rows: `migrate`'s preflight reads them on the live database (step 33). Owner decision: step 32's question 3.

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Models / Generated per model

**R-0225** Postgres checks `filter` and `expr` on scratch, because a macro can't parse SQL.

### Migrations / Source of truth

**R-0549** **Scratch must match production.** `makemigrations` proves nothing if scratch differs, `makemigrations` refuses when a model's `extensions` aren't available on scratch.

### Migrations / Decisions

**R-0587** Every rename, retire, purge, lossy change and missing backfill is a decision with an id, evidence (type match, name similarity, row presence, dependents, size) and options. They're answered interactively, by `--decide ID=OPT`, or by file. `--json` suits CI and agents. `was` is a pre-answered rename, ignored once the old name is gone. An op can declare decisions of its own through this same flow, so later steps add kinds such as enum value changes. A table's rename also renames, in the up, the table's key, constraint, index and sequence names that follow morm's naming from the old table name to the same names from the new one, and a column's rename, alone or with its table's, the names morm derived from the old column name to the same names from the new one: its `serial` or identity sequence, which the default's `nextval` follows, the unique, index, foreign key and check names of that one column, and Postgres 18's `NOT NULL` name. The down renames them back, and a name a user wrote by hand is left alone. Owner decisions: step 32's questions 4 and 5.

**R-0588** Exit codes: `0` ok, `1` error or drift, `2` refused by a guard, `3` open decisions. A run with both a refusal and an open decision exits `2`, because answering the decision wouldn't let it through.

**R-1095** **A decision about a database object keeps its ID across a rerun.** A decision about a database object, of any kind, gets an ID built from the migration's `id`, the decision's kind and the object's signature, plus a hash of its source, in the form `<id>/<kind>/<signature>/<hash>`. So the ID stays the same across a rerun, and changes if the object's source does. `makemigrations` and the preflight of `migrate`, `rollback` and `rehearse` build it with the same code, because an unmanaged function already accepted on scratch must match on the live database and not be asked about again. The hash is the first 16 hex digits of the SHA-256 of the source. Every read below runs with `search_path` set to `pg_catalog`, because otherwise the text depends on the session: the same function reads `sf(ty,integer)` in one and `app.sf(app.ty,integer)` in another, and a view, a default and a check read the same way. A function's signature is its `regprocedure` text, and its source is `prosrc`, or `pg_get_function_sqlbody(oid)` when `prosqlbody` isn't null, because a `BEGIN ATOMIC` or `RETURN` body leaves `prosrc` empty, and hashing that would miss an edit. A view's signature is its `regclass` text, and its source is `pg_get_viewdef`. A default's signature is its table's `regclass` text and the column's name, and its source is `pg_get_expr`. A check's signature is the `regclass` text of its table, or the `regtype` text of its domain, and the constraint's name, and its source is `pg_get_constraintdef`. Any other kind's signature is the `identity` column of `pg_identify_object`, and its source is what `pg_get_triggerdef`, `pg_get_indexdef`, `pg_get_ruledef`, `pg_get_constraintdef`, `pg_get_statisticsobjdef`, `pg_get_partkeydef` or `pg_get_expr` prints for it, where one of those fits, and otherwise its signature alone. A decision that lists several objects has the signature `list`, and its hash covers the sorted lines `<signature> <hash>`, one per object, so adding or changing any of them gives a new ID. `meta.json` keeps those lines with an accepted list, so a later preflight can leave out what's already accepted. A `BEGIN ATOMIC` body is deparsed, and so are a view, a default and a check, so a rename in an earlier step of the same migration changes the source, and with it the hash and the ID, of the object or the list holding it. `--resume` then asks again, because the recorded answer is for the old ID. That's safe: it costs one extra stop. A migration's `id` doesn't depend on any answer, so the ID a stopped run prints still holds when the same command runs again with the answer. A name can hold a space or an `=`, so morm prints each ID quoted for the shell, and `--decide` splits at the last `=`. `meta.json` records each answer with the direction of the decision it answers, `up` or `down`, and a decision open in both directions is recorded for both.

### Migrations / Proof before writing

**R-0589** Files are written only after all of these pass on scratch:

- **R-0590** `up` reaches the models exactly.
- **R-0591** `down` returns to the previous schema exactly.
- **R-0592** `up` again gives the same fingerprint.
- **R-0593** **With data:** synthetic rows per column type (NULLs, boundaries, empties) go in first, and preserved-column checksums must match after up → down. Rows are also inserted and updated after `up`, so a broken trigger fails here and not in production. Rows come from a table keyed by column type, so a later step can add a type, and an op can say which values must or must not appear. A `TextEnum` column's rows use its labels. An op can add checks of its own at this point, on this database, and a failure stops `makemigrations` with exit code `2`, or with code `3` when what it found is an open decision.
- **R-0594** `lint` passes, or each finding is explicitly accepted. This step wires the chain it reads from `morm-migrations/` into `mgr lint` too, whose statement findings are the ops from that chain to the models, in place of its refusal of a `[migrations] dir` that holds a migration, whose README notice goes with it: `morm-admin`'s `cli/mgr/lint.rs` `chain()`, which reads no migration, the sentence of `lint`'s requirement that says so, and the refusal cases of the tests `a_project_with_no_migrations_has_an_empty_chain` and `the_migration_chain_is_found_from_a_member_and_with_morm_config`, which then read the chain.

### Migrations / Files and ledger

**R-0595**

```
morm-migrations/
└── 0007_add_products/
    ├── up.sql      # steps split by: -- morm:step tx | no-tx | batch size=5000
    ├── down.sql
    └── meta.json   # format, id, parent, phase, pg_major, schema_before, schema_after,
                    # checksum, decisions, data_effect, down_data_effect
```

`makemigrations` reads `morm-migrations/`, splits each `up.sql` at its markers and replays the chain into database A through step 29's replay, each `tx` step in a transaction of its own and each `no-tx` step on its own. `schema_before` and `schema_after` are fingerprints of database A before and after `up`, built as step 33 says. `data_effect` is the worst effect on data of the up's ops, and `down_data_effect` of the down's, so `rollback` knows a down that loses data from `meta.json` alone. Owner decision: step 32's question 6. `makemigrations` uses one step 29 `Scratch` for the whole run, since `Scratch::finish()` waits only for the drops of its own `Scratch`, and calls `Scratch::sweep()` at start. It runs its work in a spawned task and awaits that task's handle, which catches a panic, then awaits `Scratch::finish()` before it exits, on every path: an error, a timeout, a panic, and Ctrl-C, for which it installs a handler. On a timeout or Ctrl-C it first aborts the task (`JoinHandle::abort()`) and awaits its handle, since a dropped handle doesn't stop the task, so the task's temporary databases are handed to the cleanup before it awaits `Scratch::finish()`.

**R-0596** `format` is a version number, so future tools can read old files. Generated files are byte-identical for the same models: tables, columns and operations are sorted explicitly, and macro registration order is never used. `id` is permanent and `parent` forms a chain, so merged branches are detected (`diverged`) and fixed with `rebase-chain`. The directory number is cosmetic. Ledger, in its own `_morm` schema:

### Migrations / Runtime guarantees

- **R-0602** **Postgres features.** `[migrations] min_postgres` (default 15) sets the oldest server the project targets. `makemigrations` refuses a model feature that server can't run, such as `uuidv7()` before 18.

### Migrations / Commands

- **R-0949** `makemigrations [--plan] [--json] [-n name] [--decide ID=OPT] [--decisions F] [--empty] [--fast]`, with `--empty` writing an empty migration for hand-written steps, and `rebase-chain` fixing a chain marked `diverged`.

### Managed enums

- **R-0989** **Op data in `meta.json`.** An op can store its own data in `meta.json`, under `op_data`, covered by the checksum, so what `makemigrations` learned on scratch reaches `migrate`. Step 53 stores the dependents it expects there. Step 30's ops store there each check `Op::preflight()` gives, as `Preflight::to_op_data()` writes it, for the up's ops and the down's, and `makemigrations` runs the same checks on scratch with R-0593's, so a refusal among them exits with code `2`. `drop_identity` and `add_identity` store there the setting each leaves or reads its value in (`Op::stored_value()`, `Op::given_value()`), and each op that drops or makes a table or column the settings it ends (`Op::ended_values()`), which `migrate` and `rollback` rebuild with `StoredValue::new()`, and the proof reads the value on scratch in the up's step and gives it back in the down's, as they do.

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0209 | suite | **A refusal and an open decision together:** a `makemigrations` run with both a hard refusal, such as a model's `extensions` entry scratch doesn't have, and an open decision exits with code `2`, with no file written, and answering the decision alone still exits `2`. With the refusal fixed and the decision open it exits `3`, and with the decision answered it exits `0`. Step 30's checks hold too: with another table's default on a `serial` key's sequence on scratch, the migration giving the key identity exits with code `2`, naming the sequence, the column and the dependent, with no file written, and a migration that passes holds each op's checks under `op_data`, for both directions. A migration that takes identity off a column holds that op's setting under its `op_data`, and its proof's down passes. |
| T-0210 | suite | **Decision IDs:** on Postgres 15–18, through a test-only op that declares a decision about an object it reads from the catalog, two `makemigrations` runs print the same ID, and the migration's `id` is the same with the decision open, accepted or answered another way. The same function gives the same ID under two `search_path` settings in the scratch URL. An edit to a plpgsql body, even to a comment, and to a `BEGIN ATOMIC` and a `RETURN` body each gives a new ID. So does a change to a view, a default, a table's check and a domain's check, and each has the same ID under both `search_path` settings. A decision that lists two objects gets a new ID when either changes and when a third joins, and the same ID whatever order the catalog returns them in. A function whose name holds a space and an `=` is answered by pasting the ID morm printed. `meta.json` records the direction of each answer, and a decision open only on `down` is recorded for `down` only. |
