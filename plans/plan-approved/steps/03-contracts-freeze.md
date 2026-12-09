# Step 03: Freeze the contracts

- **Phase:** Foundation
- **Depends on:** 55
- **Can run beside:** nothing
- **Crates:** `morm`, `morm-core`, `morm-macros`: traits and types only
- **PR approval:** the owner approves the PR

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these: each section from the heading that starts as named to the next heading; an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is named, that part, from its heading to the next heading:

- `../proofs.md` › Step 02: proofs 1 to 12
- `../proofs.md` › 3. `Bits<N>`: pass, with two refinements
- `../proofs.md` › 4. `async |tx|` closures and `.retry(n)`: pass in the owner's shape (DA, DF2)
- `../proofs.md` › 5. Hooks: pass, with `#[model(hooks)]` (DB) and two rules (DF3)
- `../proofs.md` › 8. Upsert conflict targets: pass, with a refinement
- `../proofs.md` › 9. `morm::Param` with `query_typed`: pass with a carrier and a cast for every parameter (DH2)
- `../proofs.md` › Owner decisions on step 02
- `../proofs.md` › Step 55: proofs 13 to 18
- `../proofs.md` › 13. Enum and composite binding with no OID: pass, with an owner-approved change (EA)
- `../proofs.md` › Owner decisions on step 55
- `../INDEX.md` › Steps
- `../INDEX.md` › Order
- `10-config.md` › Reading and writing / Connecting
- `11-pool.md` › Performance and memory / Dynamic size
- `12-hold-pooler.md` › Performance and memory / `db.hold()`
- `14-statements.md` › Managed enums
- `15-reads.md` › Crates and tools / Configuration: `morm.toml`
- `15-reads.md` › Reading and writing / Get
- `15-reads.md` › Reading and writing / Lists
- `16-reads-more.md` › Reading and writing / Raw SQL, with no model
- `16-reads-more.md` › Reading and writing / Related rows
- `16-reads-more.md` › [derive(morm::Row)]
- `17-inserts.md` › Reading and writing / Insert and update
- `18-updates.md` › Reading and writing / Delete
- `19-upsert.md` › Reading and writing / Insert and update
- `20-transactions.md` › Reading and writing / Get
- `21-pool-deadlocks.md` › Reading and writing / Deadlocks
- `22-locks-timeouts.md` › Reading and writing / Deadlocks
- `25-hooks-more.md` › Performance and memory / `db.hold()`
- `26-group-enforcement.md` › Views and groups / Groups: granular field access
- `26-group-enforcement.md` › Views and groups / Masks
- `27-outbox.md` › Hooks / Outbox: events that must not be lost

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Turn `contracts.md` into compiling Rust: the shared traits, types and error enum that every later step builds on, so parallel steps can't drift apart.

## Deliverables

- Everything listed in `contracts.md`, compiled, with signatures only where a later step fills in behaviour, including the items marked "defined in this step", the public query entry points that steps 15, 16, 17, 18, 19, 20, 21, 22, 25, 26 and 27 add to `Conn`, `Db` and `Tx`, with the types they take and return, and the four stale-session settings step 14 defines, in `PoolStats` (owner decision, "Step 03's questions"); and opening a pool and holding a connection, which steps 10, 11 and 12 build, each a plain call without options and a builder ending in its verb with them (owner decision, "Step 03's questions 10 to 12"): opening a pool a plain `async fn`, and holding one, `db.hold()` and the builder's `.hold()`, a `#[track_caller]` function returning the future, so each hold records where it was created (owner decision, "Step 03's question 14")
- `contracts.md` matching that code exactly, including `Error::SchemaChanged` and `Error::UnknownEnumValue`, with the design proofs 13 to 18 confirmed
- The parallel groups in `INDEX.md` confirmed against what `contracts.md` covers

## End-to-end check

`cargo doc` and `cargo test` pass, and a small test crate implements each trait by hand to prove the signatures are usable, including a model with no primary key and one with a composite key.

## Out of scope

- Behaviour of any feature

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

None beyond the deliverables above.

## Test obligations

None beyond one tagged test per requirement.
