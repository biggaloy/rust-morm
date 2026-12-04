# Step 37: Managed objects: dependencies

- **Phase:** Migrations
- **Depends on:** 36, 57
- **Can run beside:** 08, 09, 19, 20, 21, 22, 23, 24, 25, 26, 27, 47
- **Crates:** `morm-migrate`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these: each section from the heading that starts as named to the next heading; an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is named, that part, from its heading to the next heading:

- `33-execution.md`
- `53-enum-deps.md`
- `57-managed-types.md`

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Change columns under objects that depend on them, with exact inverses.

## Deliverables

- Fixed kind order, resolution through `pg_depend`, `CREATE OR REPLACE` or drop and recreate, materialized view rebuilds, carrying a composite type's dependents

## End-to-end check

A column type change under a view, a function and a trigger plans, runs and reverses exactly on Postgres 15–18.

## Context from other steps

Owned elsewhere, and quoted so this step needs no other file. Nothing here needs a test in this step.

> Step 57 changes composite types no column uses. Adding an attribute at the end, dropping the last attribute and changing an attribute's type use `ALTER TYPE`, and any other shape drops and recreates the type in one transaction, keeping its owner, comment and grants. A change that needs a dependent dropped is refused with exit code `2`, and `migrate` preflight repeats that check on the live database. This step replaces the refusal for managed dependents.
>
> `op_data` in `meta.json` and op preflight checks come from steps 32 and 33. `makemigrations` stores the carried list there, and `migrate` preflight compares the live walk with it, as step 53 does for enums.
>
> Update the earlier tests this changes.
>

## Out of scope

- Unmanaged objects, which are never changed

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Migrations / Triggers, functions and other objects

- **R-0536** **Order is automatic.** Kinds apply in a fixed order (types, tables, functions, views, triggers, policies, grants). Within a kind, statements retry until all resolve, then `pg_depend` gives the true order.
- **R-0968** Sequences count as types in this fixed order, so they apply before tables and a column default can call `nextval`. This is why `OWNED BY` isn't available: its table doesn't exist yet, so a declaration using it fails on scratch with an error naming the sequence.

**R-0542** **Dependencies are handled by the planner.** A column type change under a view normally fails. Because morm owns the view, the planner reads `pg_depend`, drops the dependent objects, alters the column, and recreates them in order, with an exact inverse. It uses `CREATE OR REPLACE` when safe, and drop and recreate when a signature or result shape changes. Materialized views rebuild as a planned step with their indexes and a refresh.

**R-1060** **Composite types with dependents.** Step 57 refuses a composite type change that needs a dependent dropped, and the planner replaces that refusal for managed dependents. It walks `pg_depend` from the type, its array type and its attributes, and on through whatever depends on those, and carries functions, procedures, domains, other composite types, and the views, materialized views, triggers and policies above them. In one transaction they're dropped from the outside in, the type is recreated or altered, and they're recreated in the fixed kind order keeping their owner, comment and grants, with an exact inverse. Any other dependent, including one no model declares, stays refused with exit code `2` and changes nothing.

### Managed enums

- **R-0994** **Refreshing functions.** A session keeps its compiled copy of a plpgsql function, and when a type is replaced under it, that copy fails on every call. Nothing in the catalog shows this. `DISCARD PLANS`, and the reset every migration `tx` step ends with (step 33), which acts as `DISCARD PLANS` in every session at once, clear some shapes, a `%ROWTYPE` variable and a trigger function that never names the type, but not a variable declared with the type, as in `DECLARE v st` or `SELECT ... INTO v`, whose type is fixed when the function compiles: on Postgres 15 to 18 those kept failing after both. The planner can re-run a managed function's `CREATE OR REPLACE` with its definition unchanged, in the same transaction, which makes every session recompile it, so every managed function that needs it is refreshed. Step 59 decides which functions need it. Owner decisions SA and EE7.

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0120 | suite | every dependency recreate path |
| T-0146 | integration | a column default calling `nextval` on a managed sequence applies, and a sequence declared with `OWNED BY` fails on scratch with an error naming the sequence |
| T-0156 | integration | **Refresh:** a function compiled in an open session before a hand-run type swap fails, and works in that same session after a refresh op, with its definition unchanged. |
| T-0186 | integration | **Composite dependents:** on a composite no column uses, a middle attribute, a new order and a rename each carry a function with the type in its signature, one with its array, a `BEGIN ATOMIC` function, a procedure, a domain, another composite, and a view, a materialized view, a trigger and a policy over those, in one transaction, up, down and up, ending on the exact catalog with no drift and every carried object's owner, comment and grants intact. Dropping or retyping an attribute that a `BEGIN ATOMIC` function and a view name carries them the same way. A column default calling a carried function, and a dependent no model declares, each exit with code `2`, change nothing and name the object. |
