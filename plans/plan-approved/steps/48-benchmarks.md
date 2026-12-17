# Step 48: Benchmarks

- **Phase:** Finish
- **Depends on:** 26, 27, 47, 45
- **Can run beside:** 39, 40, 41, 43, 44, 46, 49, 51, 52, 53, 54, 58, 59, 60
- **Crates:** `benches/`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- nothing else

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Measure every performance claim the plan makes, and hold it to its targets.

## Deliverables

- Criterion suite against raw tokio-postgres, SQLx, SeaORM and Diesel, every comparison listed below, `bench.yml` comparing with the last run, with a Postgres service for the benchmarks that read rows

## End-to-end check

Every target in the requirements is met or reported to the owner with numbers. A missed target is a bug.

Other steps defer these measurements here: `.lock_ordered()` cost, statement cache split against a single cache, prepared against `query_typed` patches, `Bits<N>` word cost, `fetch_json` against `fetch_ref`, conversion-layer overhead, the `COPY` threshold, the array literal path, and the stale-statement pending check on the cached-statement path.

## Context from other steps

Owned elsewhere, and quoted so this step needs no other file. Nothing here needs a test in this step.

> | Features compiled out | None |
>
> | `tracing` compiled in, no subscriber | One relaxed atomic load |
>
> | `tracing` on, query not sampled | That load, a thread-local counter, and two clock reads for `slow_query` |
>
> | `tracing` on, query sampled | One span, with fields recorded only then |
>
> | `metrics` on | Two clock reads and one uncontended bucket increment |
>

## Out of scope

- New features

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Performance and memory / Statements

- **R-0717** The first benchmark run measures this split against a single cache, and a patch through `query_typed` against a prepared one.

### Performance and memory / Build and benchmarks

- **R-0744** Release profile for benches and examples, recommended in the docs: `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"` (so a panicking handler doesn't kill the server). A library's profile doesn't reach its users.
- **R-0745** Criterion benchmarks in CI against raw tokio-postgres, SQLx, SeaORM and Diesel.
- **R-0746** Telemetry overhead on a primary-key read, for each row of the cost table in section 11. Target: under 1% with `tracing` on and the default `span_sample`. A miss is a bug, not a note in the docs.
- **R-0747** Also: `morm::Pool` vs `deadpool-postgres`, pool sizes under mixed fast and slow queries, `fetch_ref` vs `fetch` vs `fetch_json`, morm's `Decimal` decoding vs `rust_decimal`'s, binary size and RSS with `tls` compiled in but unused, and RSS on both app and Postgres.
- **R-1105** Reading a column whose type changed: `from_row_as` with a narrower field's per-value range check, against `from_row` on the same rows with matching types, for an integer, a `Decimal` and a `String` column, measured over a statement of many rows. `from_row` stays within noise of hand-written tokio-postgres decoding, so a binary whose columns match pays nothing for this. `bench.yml` gets a Postgres service, and runs the decoding benchmark in `tests/benches/decode.rs` (`cargo bench -p morm-tests --bench decode`), which compares `from_row` with hand-written tokio-postgres decoding on rows from it, beside the rest.
- **R-1269** **The stale-session checks on the cached-statement path.** A cached statement's run with no pending entry in the pool, against the same run with no check at all, over a single-row read and a 1,000-row read: the pending check is one acquire atomic read of the pool's generation word per run, the same instruction as a plain load on x86-64, which holds the entry count beside the generations a connection compares itself with, and a checkout's check for a due pool-wide action rides on the one atomic read of the generation word that checkout already does, so the two stay within noise. A run with one unrelated entry pending, whose text doesn't match, and a run of a statement with its own entry, which runs unnamed straight to Postgres and behind PgBouncer alike, are measured too, so the cost of the text comparison, and of an unnamed run against the cached one it replaces while the entry lasts, is known. So is a `.retry(1)` transaction's second attempt after an `Error::SchemaChanged`, its statements run unnamed, against the same attempt run cached, over a one-statement and a five-statement transaction, so what a retry costs is known.

## Test obligations

None beyond one tagged test per requirement.
