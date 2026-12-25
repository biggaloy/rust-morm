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

- **R-0263** `lint` warns about columns named like `password`, `token`, `secret` or `api_key` that aren't `secret`: `#[col(secret)]` reaches it as the manifest column's `secret` flag. Owner decision: step 31's question 1.

### Indexes

- **R-0318** `morm-admin mgr lint` warns about foreign key columns without an index, and redundant indexes such as a hash and a btree on one column, or an index on `a` when one on `a, b` exists.

### Reading and writing / Decimal

- **R-0427** **Unbounded `numeric`** with `Decimal`: `lint` warns. It knows a `Decimal` field by the manifest column's `decimal` flag, from `Probe::DECIMAL`. Owner decision: step 31's question 2.

### Migrations / Commands

- **R-0619** `lint`: statement risk, in the style of `squawk`, plus index advice. Its statements are the pending migration's: the ops from the migration chain, replayed on scratch, to the models. With `--url` it reads real table sizes, and nothing else, and reports risky operations only on tables big enough to matter: `[lint] big_table_rows` estimated rows (default 10000) or `big_table_size` (default `"10M"`, indexes and TOAST included) or more; without it, it reports them on every table. Reading the chain from `morm-migrations/` is `makemigrations`' work, so until that is wired in, the chain is empty for a `[migrations] dir` that holds no migration, and `mgr lint` refuses one that holds a migration, with a loud README notice. Owner decisions: step 31's questions 4 and 5.
- **R-1315** **Accepted findings.** `morm.toml`'s `[lint]` table holds `accept`, a list of finding keys, `<rule>:<subject>` as `lint` prints them, which `lint` leaves out, naming on stderr each key that matched no finding; and `big_table_rows` and `big_table_size`, R-0619's bounds, with the variables `MORM_LINT_BIG_TABLE_ROWS` and `MORM_LINT_BIG_TABLE_SIZE`. A loud README notice says what accepting a finding gives up. Owner decisions: step 31's questions 3 and 5.
- **R-0956** `morm-admin mgr <command>` runs migration and schema work, and each `mgr` command lives in its own module.

### Managed enums

- **R-0988** An op can declare `lint` findings of its own, and `--url` filters them by table size like any other finding, so later op kinds add rules with no change here.

## Test obligations

None beyond one tagged test per requirement.
