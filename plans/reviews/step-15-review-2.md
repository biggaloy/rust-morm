# Step 15 review 2 (fix round 1 check): PR #40, head `c9d7256`

Independent reviewer; I didn't write the step or the fix. Scope: `git diff 13d75cc origin/step-15-reads` without what the merges of `main` brought in (the eleven fix commits `bd8f225` to `732b68a`). Read against `plans/reviews/step-15-review-1.md`, INDEX Decisions "Step 15's review 1" to "Step 15's fix round 1 question" on `origin/main`, `plans/briefs/step-15-fix-1.md` and the PR body's fix round 1 section (choices 19 to 27). `plans/models/` was not read or run.

**Verdict: not ready to merge.** Every finding of review 1 is fixed as decided, and each fix's test fails on the old code. Two blocking findings remain: S15-13, which the S15-2 fix introduced (a capped `count` can lose its index plan), and S15-14, which was there before this round and review 1 missed (an unnamed run can hang for good). Both need an owner choice. Four nits.

## How it was checked

- **Local servers:** throwaway Postgres 18.6 and 17.11 started by `morm_tests` (`MORM_TEST_PG_BIN`), sockets under `~/.claude/scratch/`, `CARGO_TARGET_DIR` in the worktree's scratch. `cargo test -p morm-tests --test reads --test decoding` passed on both: 16 and 1 tests.
- **The old code:** I put `crates/` back to `13d75cc` and ran the new tests against it, adapted only where they name the new error variant or the by-name reader. All five fail there: `decoding_follows_the_columns_real_type` (S15-1: `WrongType { postgres: Int8, rust: "Read<i32, 0>" }`), `a_limit_caps_every_ending` (S15-2: count 3 under `limit(1)`), `a_none_key_is_refused_before_anything_is_sent` (S15-3: `get_by` gave `Ok`), `more_shapes_than_the_cap_keep_the_hot_set` (S15-4: a hot text rebuilt in batch 7) and `order_by_allowed_takes_field_names` (S15-6: `InvalidOrder` for `"label"`). S15-7 is a test change, so there's nothing to fail on the old code.
- **A probe of my own:** a test file, never committed, run on both versions. It used a 200,000-row table with indexes on `vendor` and `n`, an enum, a renamed column and a flattened set, plus a counting global allocator. Its results are cited below as "probe".
- **PgBouncer:** not run locally. I read the CI logs of both runs on `c9d7256` (see Checks).
- **Postgres 15 and 16:** covered by CI only.

## Review 1's findings

- **S15-1, fixed.** `ColsRead` makes its own choice, keyed by `TypeId::of::<ColsRead<M, S>>()`, once per prepare or unnamed run. `fetch`, `fetch_ref`, `fetch_val`, `fetch_one` and `stream` read through `read_as`/`read_ref_as` after a change.
  - T-0347's test covers `integer` to `bigint` and back, with at most one choice per run and none per row.
  - Probe: after `n` became `int8` and `vendor` became `int4`, `filter_cols((F.n, F.vendor)).by(..).fetch_one()` read the right values.
- **S15-2, fixed as decided.** `count` is `SELECT count(*) FROM (SELECT 1 .. LIMIT ($n::int8)) t`, and `exists` limits its subquery. `fetch_one`/`fetch_opt` send `LIMIT 1` and, under `limit(0)`, return without sending anything (choice 20).
  - **Probe, both versions:** `count`, `exists`, `fetch_opt` and `fetch_one` agree with `fetch` in four shapes: `.by` with `.order()`; `.qc` with `.by` and `order_by_allowed`; `filter_cols` with `.q` and a sort on a flattened field; and an empty match. Each was run with `.custom_plan()` and without, for limits 0, 1, 2, 3, 150, 199, 200, 201, 1000 and `i64::MAX`. `get_all_by(..).limit(n)` agrees too.
  - **`fetch_val` under `limit(0)`** is `NotFound`, which matches `fetch_one`.
  - **The plans** are S15-13.
- **S15-3, fixed as decided.**
  - `Fits::is_null` is hidden and defaulted to `false`. `Option` and `&V` forward it, and no other `Fits` impl can hold a NULL.
  - `.by` (on `select` and `get_q`), `get_by` and `get_all_by` return `InvalidQuery` naming the call and the column, with nothing sent (`__runs()` is empty).
  - The README says to use `.q("col IS NULL", &[])` or `get_where(F.col, "IS NULL", &[])`.
  - `.qc` and `get_where` still take `None`, which is outside the decision and right: a comp's operator is the user's.
- **S15-4, fixed.** The map keeps 4,096 texts, drops the least recently used eighth when full, and hashes a long key in full and compares it word by word.
  - **Allocations per call** were counted on the test thread, as review 1 counted them: 5 warm-up calls, then 300 measured calls on PG 18.6 (17.11 within 0.01). The baseline is the same text through a raw `tokio_postgres` prepared statement.

    | Call | Raw | morm |
    |---|---|---|
    | `get` (raw one decodes the row's three `String` fields too) | 13.04 | 13.04 |
    | `.by(..).limit(10).count()` | 10.01 | 10.03 |
    | 14 `.by` calls and a limit (a key past 64 words, 15 parameters) | 10.01 | 10.03 |

  - **Past the cap:** I added 40,000 distinct shapes, one at a time, with the three hot calls between every 500 of them. That built 40,000 texts and none for the hot calls. Afterwards the hot calls still allocated 13.05, 10.01 and 10.03, and built 0 texts.
  - **Eviction is bounded:** live heap after each 5,000 shapes stayed between 1.13 and 1.23 MB, through 40,000. A new shape cost about 3.6 µs each, eviction included (debug build).
- **S15-5, fixed.** `Model::__decoders_named` is hidden and defaulted, and `#[model]` and `#[view]` write it. `__private::ModelReadNamed<M>` reads by name (choice 23). Probe, both versions, through `choose`/`chosen`/`read` as step 16 will call them:
  - **Reordered columns with extras** (`ship_city, full_name, 1 AS z, state::text AS state, ..`): read right, no choice made, through `from_row_named`.
  - **A missing column:** `Error::Postgres(Column("ship_city"))`, the same error `from_row_named` gives.
  - **A widened column** (`n` to `int8`), **a narrowed one** (`vendor` to `int4`) and **`text` to `varchar(50)`:** each read right through the choice, where `from_row_named` fails. A view's `__decoders_named` does the same.
  - **Columns aliased to each other's names** (`vendor AS id, id AS vendor`): read by name, as asked.
  - **An uncast enum column under `SELECT *`:** fails with `WrongType`, as `from_row_named` does. That's R-1242's rule: step 16 casts or returns `SchemaMismatch`, so it isn't a gap here.
  - **`contracts.md`** says what step 16 may rely on: `__decoders` and `ModelRead` serve rows in `M::SELECT`'s order, and `__decoders_named` and `ModelReadNamed` serve rows read by name, `None` when each column has the built type or one is missing. It claims no more.
  - **`budget.py`:** step 41 at 174,854 of 180,000.
- **S15-6, fixed as decided.** R-0392 now reads `(F.name, F.age)` and says "field names", in the step file and `manifest.json` (`text` and `block`). No other file under `plans/plan-approved` holds the old form. `find` matches `ColumnRead::FIELD` and writes the column. Probe:
  - `"label"`, `"-label"`, `"ship.city"`, `"-ship.city"` and `"id"` sort right, the flattened one in `get_all_by` too.
  - `"full_name"` (the column's own name), `"ship_city"`, `"city"`, `"ship"`, `"Label"`, `"-"` and `""` are each `InvalidOrder`.
- **S15-7, fixed.** The test samples until three distinct server pids have answered, at most 20 rounds, and asserts that before checking `pg_prepared_statements`. Three is `default_pool_size` in every `.github/pgbouncer/*.ini` the job uses. It passed in both PgBouncer steps on 15 to 18 (see Checks).
- **R-1232 (step 45), fixed.** It's reworded to `.q("email = $1", &[&email])` in the step file and `manifest.json`.
- **S15-9, fixed.** A negative limit is `InvalidQuery { call: "limit" }` before anything is sent, in every ending (tested).
- **S15-11 (b), fixed as decided.**
  - `Error::InvalidQuery { call, message }` is in `contracts.md`'s frozen `Error` and in the code. It displays as `` `call`: message``.
  - It's returned for an unreadable fragment (`q`, `q_unchecked`, `get_where`), `alias.read`, a `None` key and a negative limit. `Config` keeps "naming the setting".
  - **Consistent with every step that matches on `Error`:**
    - The enum is `#[non_exhaustive]` in the contract and the code, so no match elsewhere breaks.
    - No step file names `Config` (or any other variant) for these calls. Every `Error::Config` in the step texts is about settings, TLS or URLs.
    - In `crates/`, only `error.rs` (its `Display`, which has the new arm) and `errmap.rs` (which maps SQLSTATEs to variants and never makes this one) deal with `Error` variant by variant. Step 20's `.retry(n)` isn't built yet; its text retries only named variants, so a call written wrong isn't retried.
- **S15-10, fixed** apart from S15-15. **S15-8** is left to step 26, as decided. **S15-12** is left as is, as the PR body says.
- **Nothing earlier regressed.**
  - The whole of `reads.rs` and `decoding.rs` passes.
  - `every_read_gives_the_same_rows` and the view tests are unchanged and pass.
  - The three trybuild outputs only changed order (choice 25), and CI's `ui` job passes.
  - CI's full suite passes on 15 to 18, both runs.

## Findings

### Blocking

**S15-13 — blocks, owner question — R-0394, R-0401 — `crates/morm/src/reads.rs` (`Filter::write`, `Ending::Count` under a limit)**

- **What's wrong:** the S15-2 fix writes a capped count as `SELECT count(*) FROM (SELECT 1 FROM .. WHERE .. LIMIT ($n::int8)) t`. Postgres plans a generic plan without knowing `$n`, and it guesses that a `LIMIT` keeps a tenth of the input. So once the plan cache settles on the generic plan, after five custom plans, a range or other loosely estimated filter gets a sequential scan that "stops early". The scan doesn't stop early when the matching rows are rare or fewer than `n`, so it reads the whole table. Before the fix, `.limit(n).count()` sent the plain count, which used the index.
- **Impact:** the library doesn't behave wrongly, lose data or mislead a user. Every answer is right. But a capped `count()` can read the whole table where it used an index before, which on a large table is a big slowdown.
- **Evidence (probe, 18.6 and 17.11, 200,000 rows, an index on `n`, 200 rows with `n < 100`):** each statement ran 12 times through morm, then I ran `EXPLAIN (ANALYZE, BUFFERS) EXECUTE` on it in the same session.

  | Read | Plan cache after 12 runs | Plan | Buffers |
  |---|---|---|---|
  | `.qc(F.n, "<", &100).limit(1000).count()`, now | generic 6, custom 5 | Seq Scan, 199,800 rows removed by the filter | 1,646 |
  | the same with no limit: what `.limit(n).count()` sent before | generic 0, custom 11 | Bitmap Index Scan on `pr_n` | 203 |
  | `SELECT least(count(*), ($2::int8)) FROM pr WHERE n < ($1::int4)`, 10 runs by `PREPARE` | generic 0, custom 12 | Bitmap Index Scan on `pr_n`, the same answer (200) | 203 |

  - An equality filter (`.by(F.vendor, &5)`) kept its bitmap index plan in both forms (203 buffers).
  - `exists()` isn't affected. Its generic plan with the `LIMIT` in the subquery is the same as plain `EXISTS`, since `EXISTS` already plans for the first row. Both read 6 buffers for a common match, and both read 1,646 for no match.
  - `.limit(n).fetch()` with the same filter has the same generic plan (1,646 buffers). That's the shared limit parameter (T-0083), which isn't new and isn't this finding.
- **Options:**
  - **(a)** Write a capped count as `SELECT least(count(*), ($n::int8)) FROM .. WHERE ..`. The plan is exactly the uncapped count's, and the answer is the same capped count. It gives up stopping at `n` rows, which the count never did before this round either.
  - **(b)** Keep the subquery and add a line to the README's limit paragraph saying a capped count can scan the table.
  - **(c)** Run a capped count unnamed (`Cache::None`), so each run is planned for its values. That costs a plan per run, and with it S15-14's exposure.
- **Recommendation:** (a). Add a test that a capped count's text is the uncapped count's inside `least(..)`, and keep `a_limit_caps_every_ending`'s agreement checks.

**S15-14 — blocks, owner question — R-0393, R-1314 (its README notice), and step 14's `exec.rs` `unnamed_run` — found now, not introduced by this round**

- **What's wrong:** an unnamed run goes through tokio-postgres's `query_typed_raw`. If its result has a column whose type the driver hasn't looked up yet on that connection, and the result is larger than about 200 rows, the run never returns.
  - **Why it hangs:** `query_typed` looks the type up when the row description arrives, through its own statements on the same connection. Meanwhile the response channel (`mpsc::channel(1)`, `client.rs:97` in 0.7.19) fills with the first query's rows, so the connection stops reading the socket. The lookup's answer is never read, and the server sits idle in `ClientRead`.
  - **Where morm runs unnamed:** `.custom_plan()` (R-0393), every read behind a caches-off pooler, a shape-cache overflow, and step 16's raw SQL.
  - **What step 15 reads can hit it:** step 15's own select lists cast every type morm knows, so only R-1314's exception does: a column of a hand-written `SqlType` with `READ_AS = ""`, such as PostGIS's `geometry`. Step 16's raw SQL with an uncast enum column hits it too, where R-1242 promises `Error::SchemaMismatch`.
- **Impact:** the library behaves wrongly. The read hangs for good instead of returning or failing, and it holds its pooled connection the whole time. `statement_timeout` doesn't end it, since the server has finished the query.
  - **The README notice for R-1314 also misleads.** It says "straight to Postgres, the lookup's statement stays on its session and the read works". Straight to Postgres, a `.custom_plan()` read of such a column hangs on a fresh connection once its result is large enough. Behind a caches-off pooler it can hang as well as fail with `26000`.
- **Evidence (probe, 18.6 and 17.11, the same on both):** `SELECT * FROM pr ORDER BY id LIMIT n`, with `pr` holding a column of an enum `pr_state` that has no cast, on a fresh client each time, with a 10 s timeout:

  | Rows (`n`) | tokio-postgres `query_typed` | tokio-postgres `query` (prepared) | morm `Conn::run` with `Cache::None` (the path `.custom_plan()` takes) |
  |---|---|---|---|
  | 1 to 200 | returns | returns | returns (1 and 200 tried) |
  | 1,000 | **times out** | returns | not tried |
  | 20,000 | **times out** | returns | **times out** |

  - Without the timeout, an earlier run on 17.11 hung until I killed it. `pg_stat_activity` showed the session idle in `ClientRead` after the driver's `pg_type` lookup.
  - The prepared path doesn't hang, because `prepare` looks types up before the rows come.
- **Options:**
  - **(a)** When a connection opens, look up every `READ_AS = ""` type that the registered models read, through tokio-postgres on that connection, so a run never looks one up mid-result. Where that can't hold, behind a caches-off pooler, refuse such a model at pool start with a config error naming the type, in place of today's random `26000`. Step 16 casts or checks raw SQL's types before an unnamed run, as R-1242 already requires.
  - **(b)** Patch tokio-postgres (a fork or an upstream fix) so `query_typed` reads the rest of the result before its lookup, or buffers it.
  - **(c)** Refuse `.custom_plan()` at compile time, and the caches-off pooler mode at start, for a model with a `READ_AS = ""` field, with a loud README notice.
- **Recommendation:** (a). Whatever's chosen:
  - **Fix the README notice now:** drop "straight to Postgres ... the read works", and say what an unnamed run does with such a column.
  - **Add a test:** a `READ_AS = ""` column (or an uncast enum through `Conn::run` with `Cache::None`) over 1,000 rows, on a fresh connection, returns within a bound.
- **Where it belongs:** the run path is step 14's (merged), and the notice and `.custom_plan()` are step 15's. So the coordinator may route the code fix to step 14's text and keep the notice in this PR.

### Nits (to `plans/backlog.md`)

**S15-15 — nit — PR body:**
- The fix round's checks line still says head `c9d72562`'s runs "were queued when this was written". They have finished, both green: push 52043218002 and pull_request 52043223726, 26 of 26 jobs each.
- The S15-5 bullet gives step 41 at 174,769, but it's 174,854 since S15-11's `contracts.md` line.
- The PR body must be updated.

**S15-16 — nit — `tests/tests/pooler_reads.rs`:** `SERVER_POOL` and `server_pids` were inserted between `sessions`' doc comment and `sessions`. Now the first doc paragraph ("Each answering server session's pid ...") documents `SERVER_POOL`, and `sessions` has none. Move it back down.

**S15-17 — nit — README (the `order_by_allowed` paragraph), R-0392:** neither says that a flattened field is named by its path, `"shipping.city"` (choice 24). A caller can't guess between that and `shipping_city`, and the wrong one is `InvalidOrder`. Add the example.

**S15-18 — nit — `reads.rs` `not_null`, README:** the refusal suggests `.q("{column} IS NULL", &[])` with the column's bare name. For a column whose name needs quoting (upper case, a reserved word), that text is wrong. Write the name quoted in the suggestion, or point to `get_where`'s form, which needs no name.

## Checks

- **Coverage checker:**
  - `check_coverage.py --step 15 --code crates tests benches fuzz .github`: 1315 requirements, 348 test obligations, 0 problems.
  - `check_coverage.py`, plain: the same.
- **`check_step_refs.py`:** 0 gaps.
- **`budget.py`:** 0 over the cap, with step 41 at 174,854 of 180,000.
- **`decisions_by_step.py`:** 487 Decisions, 0 gaps.
- **`manifest.json`:** the changed IDs are R-0392 (step 15) and R-1232 (step 45), both covered by INDEX "Step 15's review 1 choices". There are no new IDs.
- **CI on `c9d7256`:**
  - **Both runs are green:** push 52043218002 and pull_request 52043223726, 26 of 26 jobs each.
  - **`pooler (pg 15..18)`:** in both runs and in every job, both `pooler_reads` tests ran and passed twice: in the 1.20.1 step (caches off) and in the 1.26.1 step. They are `enum_and_composite_reads_need_no_prepared_statements` and `reads_of_types_that_arent_built_in_survive_a_swap_behind_pgbouncer`, and none was skipped.
- **PR body:** accurate apart from S15-15.
- **With PR #41 (step 32, head `16f6ecd`):** `git merge-tree` merges PR #40's head with it cleanly. On the merged tree:
  - `cargo check --workspace --all-targets --locked --offline` passes.
  - `repo_policy` passes (38 tests).
  - `check_coverage.py` passes for steps 15 and 32 and plain, with 0 problems.
  - `budget.py`, `check_step_refs.py` and `decisions_by_step.py` pass.

  PR #41 doesn't implement `ColumnRead`, `Fits` or `Model` by hand, so the new items break nothing there. PR #40 also merges cleanly with current `origin/main` (`fdf54f4`). Either order works.

## Not run

- **PgBouncer locally:** I read CI's logs instead.
- **Postgres 15 and 16 locally:** covered by CI only.
- **S15-14 with a hand-written `READ_AS = ""` type:** not built. The probe used an uncast enum through the same unnamed path (`Conn::run` with `Cache::None`, `exec.rs`'s `unnamed_run`), and the driver's lookup that hangs is the same.
