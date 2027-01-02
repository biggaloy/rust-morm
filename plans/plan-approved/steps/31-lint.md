# Step 31: `lint`

- **Phase:** Migrations
- **Depends on:** 30, 07, 13, 56
- **Can run beside:** 08, 09, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 47
- **Crates:** `morm-migrate`, `morm-admin`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- nothing else

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Report risky statements and weak schemas, gathered here from every rule in the plan.

## Deliverables

- The `morm-admin mgr` dispatcher, with one module per command
- `mgr lint` with `--url` and accepted findings (`[lint]` in `morm.toml`), statement risk from `Op` properties, every index, `numeric`, `secret`-name and `SECURITY DEFINER` rule

## End-to-end check

Each lint rule fires on a fixture that breaks it and stays quiet on one that doesn't, and `--url` reports only tables big enough to matter.

## Out of scope

- Enforcing `lint` in the proof (step 32)
- Reading the migration chain from `morm-migrations/` and wiring it into `mgr lint` (step 32)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Crates and tools / Configuration: `morm.toml`

**R-0110** `lint` warns about a `SECURITY DEFINER` function with no `SET search_path` of its own.

### Views and groups / Public input and output

- **R-0263** `lint` warns about columns named like `password`, `token`, `secret` or `api_key` that aren't `secret`: `#[col(secret)]` reaches it as the manifest column's `secret` flag. A name is matched by its whole words, split at `_`, `-` and changes of case and lowercased: a word that is `password`, `token`, `secret` or `apikey`, or one of them with an `s` after it, `api` followed by `key` or `keys` counting as `apikey` or `apikeys`, so `apiKey`, `passwords`, `refresh_tokens`, `api_keys` and `apiKeys` match and `secretary_id` and `tokenizer` don't, and only on a column whose type can hold text, `text`, `varchar`, `char`, `citext`, `bytea`, `json`, `jsonb` or a list of one, so `token_count integer` and `max_tokens integer` don't. Owner decisions: step 31's question 1 and review 1's S31-6 and review 2's S31-16.

### Indexes

- **R-0318** `morm-admin mgr lint` warns about foreign key columns without an index, and redundant indexes such as a hash and a btree on one column, or an index on `a` when one on `a, b` exists.

### Reading and writing / Decimal

- **R-0427** **Unbounded `numeric`** with `Decimal`: `lint` warns. It knows a `Decimal` field by the manifest column's `decimal` flag, from `Probe::DECIMAL`. Owner decision: step 31's question 2.

### Migrations / Commands

- **R-0619** `lint`: statement risk, in the style of `squawk`, plus index advice. Its statements are the pending migration's: the ops from the migration chain, replayed on scratch, to the models, planned as `makemigrations` plans them, with the renames a `was` answers. With `--url` it reads real table sizes, and nothing else, and reports risky operations, a lock or a rewrite and what an op declares, only on tables big enough to matter: `[lint] big_table_rows` estimated rows (default 10000) or `big_table_size` (default `"10M"`, indexes and TOAST included) or more, the rows estimated as the planner does from the table's pages now, so a table never analyzed is judged by its real size, and a partitioned table's rows are the sum of all its partitions', analyzed or not, while each partition is judged by its own size; a table the pending migration renames is sized under its old name, or its new one where the database has that already; a table the chain has and that database doesn't is reported as big, and named on stderr. Without `--url` it reports them on every table. Data loss is reported on every table, with or without `--url`, and a loud README notice says what `--url` and the bounds leave out. A relative `[migrations] dir` is resolved against the folder of the `morm.toml` that was loaded, the one `MORM_CONFIG` names or the current directory's, or the current directory when none was, never through cargo, and an empty chain is said on stderr, with the absolute folder read. It reads the chain from `morm-migrations/` as `makemigrations` reads it, and the chain is empty for a `[migrations] dir` that holds no migration. Owner decisions: step 31's questions 4 and 5, review 1's S31-5 and S31-7, and review 2's S31-17. Its sentence on reading the chain from `morm-migrations/` is step 32's build's rewording, made when that step wired the chain into `mgr lint` in place of the refusal of a `[migrations] dir` that holds a migration.
- **R-1315** **Accepted findings.** `morm.toml`'s `[lint]` table holds `accept`, a list of finding keys, `<rule>:<subject>` as `lint` prints them, which `lint` leaves out, matching them before `--url`'s size filter, naming on stderr each key that matched no finding; a statement finding's subject names its op, its table and the column, constraint or index the op names, such as `set_type public.orders.total`, and every subject names its schema; and `big_table_rows` and `big_table_size`, R-0619's bounds, with the variables `MORM_LINT_BIG_TABLE_ROWS` and `MORM_LINT_BIG_TABLE_SIZE`. A loud README notice says what accepting a finding gives up. Owner decisions: step 31's questions 3 and 5, and review 1's S31-10.
- **R-0956** `morm-admin mgr <command>` runs migration and schema work, and each `mgr` command lives in its own module.

### Managed enums

- **R-0988** An op can declare `lint` findings of its own, and `--url` filters them by table size like any other finding, so later op kinds add rules with no change here.

## Test obligations

None beyond one tagged test per requirement.
