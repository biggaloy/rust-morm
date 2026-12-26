# Step 15 review 1 (deep): PR #40, head `13d75cc`

Independent reviewer; I didn't write the step. Scope: the whole PR (`git diff origin/main...origin/step-15-reads`), read against `rules.md`, `contracts.md`, `steps/15-reads.md`, `proofs.md` sections 6 and 9 on the PR branch, INDEX Decisions "Step 15 built" to "Step 15's part 2" on `origin/main`, and the PR body. `plans/models/` was not read or run.

**Verdict: not ready to merge.** Seven blocking findings (S15-1 to S15-7), two of them owner questions (S15-3, S15-6), and five nits.

## How it was checked

- **Local servers:** Postgres 18.6 and 17.11, throwaway servers started by `morm_tests` (`MORM_TEST_PG_BIN`), `TMPDIR` under `~/.claude/scratch/`. `cargo test -p morm-tests --test reads --test decoding` passed on both: 11 and 1 tests.
- **A probe of my own:** a test file, never committed, run on both versions. It covered limits, NULLs, unicode and quotes, arrays, enums, `numeric` and `char(5)` casts, `get_where` with `List`, `order_by_allowed` inputs, a callback error in `stream`, futures dropped mid-read, `integer` to `bigint` under every ending, a counting allocator, and the text map past its cap. Its results are cited below as "probe".
- **PgBouncer:** I couldn't run it locally (no PgBouncer here, and I didn't build one). Instead I read the CI logs of the head's `pull_request` run (51933072081): in each `pooler (pg 15..18)` job, both `pooler_reads` tests ran and passed in both the 1.20.1 step (caches off) and the 1.26.1 step (its own instance with caches on, plus the `max_prepared_statements = 0` instance), with none skipped. The `push` run (51933067125) is green too.
- **Postgres 15 and 16:** covered by CI only.

## Findings

### Blocking

**S15-1 — blocks — R-1309 — `crates/morm/src/reads.rs` (`ColsRead`, `Cols::read_ref`), `model_types.rs` (`column_read`)**
- **What's wrong:** a `filter_cols` read doesn't follow the column's real type. This covers `fetch`, `fetch_ref`'s borrowed tuples, `fetch_val`, `fetch_one` and `stream`. `ColsRead` keeps the default `Choice`, and `ColumnRead::read` reads through `from_row`'s decoder, which isn't the family one. `Cols::read_ref` ignores the decoders. So after a column widens, `.filter()` and `fetch_ref` keep working while the same model's `filter_cols` reads fail on every run. That's exactly the cutover R-1309 is there for: "a statement cached before a cutover picks the new column type's decoder", "for every model read through the internal query entry point".
- **Impact:** the library behaves wrongly. Reads fail during a key or column widening (step 60).
- **Evidence (probe, 18.6 and 17.11):** on a model `Pi { id: i64, n: i32 }`, after `ALTER TABLE pi ALTER n TYPE bigint`, two runs each gave:
  - `.filter()` and `fetch_ref`: `Ok(1)`.
  - `filter_cols((F.n,)).fetch()` and `.fetch_val()`: `Err(FromSql(0), WrongType { postgres: Int8, rust: "morm::decode::Read<i32, 0>" })`.
- **Recommended fix:**
  - Give `ColsRead<M, S>` a choice of its own, keyed by `TypeId::of::<S>()`: `None` when each column matches, else the columns' real types.
  - Give `ColumnRead`/`ColumnOf` a `read_as`/`read_ref_as` through the family decoder that `from_row_as` uses (R-1103).
  - Read borrowed tuples through it too.
  - Extend T-0347's test (`tests/tests/decoding.rs`): `filter_cols` `fetch`, `fetch_ref` and `fetch_val` after `integer` to `bigint` and back, with one choice per prepare.
  - If the fixer reads R-1309's "model read" as not covering partial rows, that's a question for the owner, not a reason to leave it.

**S15-2 — blocks — R-0394, R-0401 — `reads.rs` (`Filter::write`, `count`, `exists`, `fetch_one`, `fetch_opt`)**
- **What's wrong:** `.count()` and `.exists()` ignore the list's `.limit(n)`. `write` skips the limit for `Ending::Count | Ending::Exists`, and `args` doesn't bind it. So a capped list reports the uncapped count, and `.limit(0).exists()` is `true` while `.limit(0).fetch_opt()` is `None`. Separately, `fetch_one` and `fetch_opt` after `.limit(n)` send `LIMIT $n` and read one row of up to `n`, instead of `LIMIT 1`.
- **Impact:** misleads a user: a wrong count, and an `exists` that disagrees with the rows.
- **Evidence (probe, 18.6 and 17.11, three rows):**
  - `.limit(1).count()` is `Ok(3)`.
  - `.limit(0).exists()` is `Ok(true)`.
  - `.limit(0).fetch_opt()` is `Ok(None)`.
- **Recommended fix:**
  - Apply the limit when there is one: `SELECT count(*) FROM (SELECT 1 FROM .. WHERE .. LIMIT ($n::int8)) t` and `SELECT EXISTS (SELECT 1 FROM .. LIMIT ($n::int8))`. The other choice is to make `count`/`exists` not compile after `.limit()`.
  - `fetch_one`/`fetch_opt` write `LIMIT 1` whatever the list's limit, or `LIMIT least($n, 1)` to keep `limit(0)`'s meaning.
  - Add tests with `limit(0)` and `limit(1)` to T-0033's test.

**S15-3 — blocks, owner question — R-0335, R-1222 — `reads.rs` (`By`, `get_by`, `GetAllBy`)**
- **What's wrong:** `None` on an `Option` field in `.by`, `get_by` or `get_all_by` is bound as `"col" = ($1::cast)` with NULL. That's never true, so the read silently finds nothing. A caller writing `db.get_by(F.deleted_at, &None)` or `.by(F.note, &None)` to mean "where it's NULL" gets `None` or an empty list with no error. Contracts let NULL bind through a nullable field (K), which is right for writes, but no decision covers equality reads. `get_where(F.col, "IS NULL", &[])` is the working form.
- **Impact:** misleads a user: wrong rows, silently.
- **Evidence (probe):**
  - `.filter().by(F.note, &None::<String>).count()` is `Ok(0)` and `get_by(F.note, &None)` is `Ok(None)`.
  - Two of the three rows have `note` NULL, and `get_where(F.note, "IS NULL", &[])` finds row 1.
- **Options:**
  - **(a)** refuse `None` in `.by`, `get_by` and `get_all_by` before anything is sent, with an error naming the call and pointing to `get_where(F.col, "IS NULL", &[])`. The check is the existing value check, beside `is_list()`, through a hidden `Fits::is_null`.
  - **(b)** write `IS NOT DISTINCT FROM` for an `Option` field. That costs index use, since it isn't indexable.
  - **(c)** a loud README notice only.
- **Recommendation:** (a).

**S15-4 — blocks — R-0338, R-0391 (choice 10) — `reads.rs` (`Texts::get`, `TEXTS_MAX`, `KEY_WORDS`)**
- **What's wrong:** the read-text map clears completely when it reaches 1024 texts. Once an app's working set of shapes is over 1024, every repeat builds its text again: a `String`, the scanner's output, an `Arc<str>`, and a boxed key on insert. That breaks "repeats allocate nothing", and it breaks all at once rather than gradually. A key over 64 words (about 11 `.by` calls, or a `.q` with about 25 values) is never kept at all, also silently.
- **Impact:** the library doesn't behave wrongly, lose data or mislead a user. It costs allocations and CPU per read past the cap.
- **Evidence (probe, both versions):** 1000 distinct shapes (by `.tag`) cycled three times built 1000, 0 and 0 texts. 1100 distinct shapes built 1100, 1100 and 1100.
- **Recommended fix:**
  - A key is made only of `&'static str` addresses and fixed kinds, so the number of distinct shapes is bounded by the program's code. A map with no clear-all is therefore bounded too, except for leaked strings.
  - Either drop the cap, or evict one entry at a time with a cap well above any realistic count, and say the bound in the doc comment. Treat the 64-word limit the same way: a key that doesn't fit could be hashed in full and compared through its words, rather than never kept.
  - Add a test that 2,000 shapes repeat with no rebuild.

**S15-5 — blocks — Q1, R-1309 — `contracts.md` (the step 15 note under `RowSink`), and `Model::__decoders` as `model_core.rs`'s `decoders_body` writes it**
- **What's wrong:** the new contract text tells steps 16, 18, 20 and 22 that "a model read runs through run with `__private::ModelRead<M>`, so it gets R-1309's choice". `ModelRead` reads by position through `from_row`/`from_row_as`. `__decoders` checks `columns[i]` against field `i` and returns `None` when `columns.len()` differs, which means "read through `from_row`". That's sound only for rows in `Model::SELECT`'s order. Step 16's `raw::<M>` reads `SELECT *` rows by name (`from_row_named`; R-0387's example), where columns can be in another order or more numerous. Through `ModelRead` they'd be read positionally, and through `__decoders` they'd get `None` for any extra column. Fields can then be misread silently when two swapped columns share a type, and a widened column isn't handled. The hidden items are minimal and sound for step 15's own reads, and enough for steps 18 (`__KEY`/`KeyArg::args`), 20 and 22, but not for step 16's by-name reads as written.
- **Impact:** misleads the next step, which could build reads that lose or misplace data.
- **Recommended fix:**
  - Word the note to say what holds: `ModelRead<M>` and `__decoders` cover rows in `M::SELECT`'s order (every read step 15 writes, and a write's `RETURNING` when it lists the same columns). A read by name (`raw`, `sql`) needs a by-name choice (a slot per field found by name), which step 16 adds.
  - Or add a hidden `__decoders_named` now.
  - Run `budget.py` again for step 41 (174,594 of 180,000 now).

**S15-6 — blocks, owner question — R-0392 (choice 4) — `steps/15-reads.md`, `reads.rs` (`order_by_allowed`, `SortColumns`)**
- **What's wrong:** R-0392 writes `.order_by_allowed(&input, &[F.name, F.age])`. The code takes a tuple, `(F.name, F.age)`, and refuses an array with a message naming the tuple form (trybuild `reads_partial_rows_are_typed`). The reason is sound: every column is its own type (proof 8), so they can't share an array. It's also what the owner decided for `SetColumns` and `UpdateOnly` ("Step 03's questions 10 to 12"). But no decision covers R-0392, and the step text and the code now disagree.
- **Second, related point:** `find` matches the request's text against `Column::name()`, the SQL column name. For a field whose column is renamed, the request has to send the column's name, not the field's, and R-0392 doesn't say which.
- **Impact:** misleads a user who follows the step text or the README table built from it (R-0856, step 50).
- **Recommendation:** owner confirms the tuple form, and R-0392 is reworded to `.order_by_allowed(&input, (F.name, F.age))` in the step file, `manifest.json` and `coverage.md`, with an INDEX entry. It should also say that the names are the columns' names. Choice 4's second half (`InvalidOrder` from the ending, before anything is sent) matches "returns `InvalidOrder`" and is fine.

**S15-7 — blocks (test) — T-0304 — `tests/tests/pooler_reads.rs` (`enum_and_composite_reads_need_no_prepared_statements`)**
- **What's wrong:** T-0304 says "`pg_prepared_statements` on every server session shows no statement the driver prepared". The test samples sessions through the pool (`sessions(&db, 8, 10)`) and asserts that each one it saw shows 0. It never asserts that it saw every server session: three behind each PgBouncer, by `default_pool_size = 3` in `.github/pgbouncer/*.ini`.
- **Impact:** the library doesn't behave wrongly; it's a weaker test than the obligation.
- **Recommended fix:** assert that the set of pids in `seen` has the server pool's size (3), or query `pg_prepared_statements` for each server pid straight on Postgres through `MORM_TEST_DIRECT_DSN`. This can't be done for another backend's statements, so sample until all three pids answer, with a bound on tries.

### Nits (to `plans/backlog.md`)

**S15-8 — nit — R-0395, R-0396 (R-0259 is step 26's):** `fetch_json` and `stream_json` include `#[col(secret)]` columns. Postgres builds the JSON from the whole select list, and the model's `SELECT` reads the secret. In the probe, `fetch_json` on a model with `#[col(secret)] token` gave `"token":"SECRET1"`. R-0259 ("never appears in ... `fetch_json`, `stream_json`") and T-0067 belong to step 26, so the plan covers it. Record in `proofs.md` and the PR body that until step 26 these two endings include secret columns, so nothing relies on them for that before then.

**S15-9 — nit — R-0394:** `.limit(n)` takes `i64`, and a negative `n` reaches Postgres and fails with `2201W` (probe: `LIMIT must not be negative`). Either is fine. Record it, or refuse it before sending if `limit` is touched for S15-2.

**S15-10 — nit — PR body:**
- "End-to-end result" says `--test reads` gave 10 passed. Part 2 added `views_read_borrowed_through_fetch_ref`, so it's 11.
- "Read texts are built once per shape ... (no allocation on a repeat)" holds only below 1024 shapes and 64 key words (S15-4).
- Choice 10 should name that bound.

**S15-11 — nit — choice 9:** a `.q()` fragment that can't be read, and `Alias::read` on a row without the prefix's columns, return `Error::Config`. That's the configuration error's kind. Both are programmer errors at a call, not configuration. Record it, or use the error kind the frozen `Error` has for a bad query, if any.

**S15-12 — nit — T-0283:** the comp value of another type is `&"1 day"` (a `str`) on a `timestamptz` field, where the obligation gives "an interval" as its example. It proves the same rule (`str: Fits<Timestamp>` isn't satisfied). Fine as is; note it in `proofs.md`.

## Requirement by requirement

Unless noted, each was checked by reading the code and tests, by the CI on 15 to 18, and locally on 17.11 and 18.6.

- **R-0335, R-0339, T-0033:** every get form, a composite key by tuple, and an `i32` binding through a `bigint` key all return the right rows. A missing key is `None`. The probe added unicode (`'Ünïcødé 🍎'`), quotes (`q"uote's`), text arrays with an empty string, an empty `.any` (0 rows), and an array value through `.by` on `text[]`. NULL is S15-3.
- **R-0337, R-0432, R-0751, T-0021:** `comp` and `.q()` text are `&'static str`. trybuild refuses `format!` and `String`. `db.sql("..")` and `db.sql(String)` are refused (`AsSql`).
- **R-0338, R-0391, "no allocation on repeats":**
  - **How measured:** a counting global allocator, as `tests/no_alloc.rs` uses, on the test thread. That's the current-thread runtime, so it counts the connection task too. Each call warmed up 5 times, then measured over 200 runs, against the same queries through a raw `tokio_postgres` prepared statement on the scene's database.
  - **Allocations per call (18.6; 17.11 within 0.03):**

    | Call | Allocations per call |
    |---|---|
    | raw `query_opt` by key (baseline) | 10.02 |
    | `get` | 10.02 |
    | `get_by` | 10.02 |
    | `get_where` with two values | 10.04 |
    | `get_q().by().any().count()` | 10.02 |
    | `filter_cols((F.n,)).by(..).fetch_val()` | 10.02 |
    | raw `query` with 3 parameters returning 5 rows (baseline) | 16.09 |
    | `select().filter().qc().q().qc().order_by_allowed().limit().fetch()` with 5 rows | 16.08 |
    | `.custom_plan()` (unnamed, `query_typed`) | 17.06 |

  - **Result:** a repeated read allocates nothing beyond what tokio-postgres allocates for the same query: finding its text and statement adds 0. That holds below the text map's cap; past it, S15-4.
  - **Test coverage:** the PR's tests count text builds (`counters().3`, T-0083), not allocations. Step 03's `no_alloc.rs` says each builder's step "shows what a repeated statement allocates once it runs". This step didn't add that measurement; adding one in the S15-4 fix would close it.
- **R-0387 to R-0390, R-0394 to R-0401, T-0035:**
  - `.filter()` selects `M::SELECT`, which has no `deprecated` column. `.filter_cols` gives typed tuples. A view can't name what it hides (trybuild).
  - The endings give the same rows (`every_read_gives_the_same_rows`, views in `views_read_through_every_read`).
  - The typestate refuses `fetch`, `fetch_ref`, `fetch_json` and `get_all_by(..).fetch()` without a limit (trybuild).
  - `limit(0)` is empty and `limit(i64::MAX)` gives every row (probe).
  - `stream_json` on no rows is `[]` (probe).
  - S15-1 and S15-2 are the exceptions.
- **R-0392, R-0760, T-0063:** nothing off the list is sent: `""`, `"-"`, `"--n"`, a case change, a column off the list, and SQL each end in `InvalidOrder` (probe and test), and `__runs()` is empty. The sort is written only from the matched `&'static str`. Choice 4 is S15-6.
- **R-0393, T-0064:** `.custom_plan()` runs as `Cache::None`, unnamed through `query_typed`, so it's never prepared (`pg_prepared_statements`), in one round trip.
- **R-0116:** `db.pool("replica")` reads on its own connections.
- **R-0206:** `citext` through `get_by` and `.by` compares case-insensitively, by the column's cast.
- **R-0217:** two models read from one joined row by prefix. A row without the prefix's columns is an error.
- **R-1222, T-0283, T-0330:**
  - Every value is `($n::cast)` with the column's carrier.
  - `List` is refused before sending in `get`, `get_by`, `get_all_by`, `.by` and `.qc`, `Some(List)` included, with `__runs()` empty. `List` inside a comp gets the list cast: probe on `int8` and on an enum.
  - A `.q()` value is free (`price < $1 + $2`).
  - Enum, enum array, `numeric(10,2)` (`morm::Numeric`) and `char(5)` values bind and compare right (probe: `char(5)` `'ab'` finds `'ab   '`).
  - An `f64` on `numeric(10,2)` is refused at compile time, naming the field.
- **R-1309, T-0347:**
  - The choice is made once per prepare, from `prepare_typed`'s columns, and kept in `Cached::choice`. An unnamed run chooses before its first row, from that row's description.
  - A cached hit with another model's choice chooses again and stores it, only per run, never per row.
  - A re-prepare after `0A000` goes through `prepared_run`'s miss path, so it chooses again.
  - A generation bump changes the text's marker, so it's a new entry and a new choice.
  - With the caches off behind a pooler every run is unnamed, so it chooses per run, as R-1309 allows for `query_typed`.
  - `decoding.rs` shows one choice per prepare and per `query_typed` call over 10,000 rows, `from_row_as` after `bigint` (a view's `Ref` too), and `from_row` again after the change back.
  - The gap is S15-1.
- **R-1314, T-0304, T-0348:**
  - The select list is one text in every mode, with EA's casts.
  - The 1.20.1 run asserts by the server's log that each logged statement holds `P15Swap::SELECT` whole, with `::` only as often as the list has it.
  - The 1.26.1 caches-on run asserts the same.
  - After the swap, old and new pools read right.
  - Six and eight clients reached at least two server sessions.
  - The README notice for an extension type with `READ_AS = ""` is there, with all four parts. S15-7 is the remaining gap.
- **T-0079, T-0083, T-0105:** two schemas with one table name each read their own table. Five limits share one prepared statement (`LIMIT ($1::int8)`) with at most one text build. A tag reaches the log, and `*/` is filtered to `_`.
- **Streams, errors and drops (probe, `max = 1`):**
  - A callback error in `stream` stops after 3 rows and returns that error. The next read on the pool's one connection works.
  - A `fetch` dropped mid-query (a `pg_sleep` past a 100 ms timeout) and a dropped `stream` both leave the connection usable: `count()` gave 20 after each.
- **Nothing a user supplies reaches SQL unbound except `q_unchecked`:** every value is a parameter, and every text part is a `&'static str`. The only run-time text is `q_unchecked(String)` and `order_by_allowed`'s input, which is only compared, never written. `quote_ident` doubles quotes (unit test). The `q_unchecked` README notice has all four parts.

## Q1 to Q4 and choice 16

- **Q1:**
  - `contracts.md` now records `HasPk::__GET`/`__KEY`, `Model::__decoders`, `RowSink::choose`/`chosen`, `KeyArg::Args`/`args` and the `__private` traits.
  - They're minimal: each is used by `get` or the select builder, and nothing else was added.
  - `KeyArg`'s tuple impls bound each element by `Fits<K>` with `K: SqlType`, the same set as before, since `KeyArg<K>` for a scalar `K` has only the blanket impl.
  - They're enough for 18 (`__KEY` and `args` for writes by key), 20 (nothing new) and 22 (`get_for_update`/`tx.lock` can key their texts by `__GET`'s address). Step 16's by-name reads are S15-5.
  - Step 41's budget is 174,594 of 180,000 (97%), by `budget.py` on the branch and on `origin/main` with the PR merged in.
- **Q2:**
  - Built as decided: one `.q(text, &[..])`, no `.q_with`.
  - R-0387 and T-0295 are changed in the step files, `manifest.json` and `coverage.md`, and the INDEX entry covers both.
  - R-1232 (step 45) still writes `.q("email = $1")`. That's the PR's open question, already queued for the fix round, so it isn't a new finding here.
- **Q3:**
  - R-1314 and T-0348 are reworded as decided (manifest too).
  - The README notice is there with what it does, when it's right, what you give up and how to proceed.
  - The test checks the logged text in both modes.
- **Q4:** `#[view]` writes `<View>Ref<'r>` and `Borrowed`:
  - A view reads a `String` borrowed as `&'r str` and a `bytea` `Vec<u8>` as `&'r [u8]`.
  - Patch and flattened fields stay owned, and a write-only field is left out.
  - `Debug` and `Serialize` redact a secret.
  - A view named `<X>Ref` is refused.
  - Tests are in `reads.rs` and `decoding.rs`, plus three trybuild cases.
- **Choice 16:**
  - **The fix:** `ProductRef`'s `Debug` and `Serialize` now redact `#[col(secret)]` (probe: `PaRef { .., token: *** }`).
  - **Does anything else in steps 05 and 07's code leak the same way? No.** I checked every place a value is printed or serialized:
    - The model's own `Debug`/`Serialize` (`views::debug_and_serialize`) redact secrets.
    - A patch view prints a secret as `RedactedPatch`.
    - `WriteOnly` has no `Debug`.
    - A `#[morm::columns]` set can't hold a secret: refused, `model_core.rs`.
    - `Column`, `Refs`, `Filter`, `GetBy`, `Alias` and `Choice` print no values.
  - The one remaining path is step 15's own `fetch_json`/`stream_json` (S15-8), which R-0259 leaves to step 26.

## Choices 1 to 18

| Choice | What it is | Verdict |
|---|---|---|
| 1, 2 | Hidden items and traits | Sound; see Q1 and S15-5 |
| 3, 11 | | Replaced by Q2 and Q4 |
| 4 | `order_by_allowed` takes a tuple | S15-6 |
| 5 | `stream(f)` and `stream_json(f)` take a callback | Fine. R-0400 doesn't fix a signature, `Conn::run` hands rows to a sink, and memory stays flat (no `Vec`) |
| 6 | First-match `LIMIT 1` | Fine, with its README notice |
| 7 | `json_agg` over the ordered subquery, and `row_to_json` per row for `stream_json` | Fine; the probe's and tests' outputs are equal. `json_agg` keeps a subquery's order in practice, which Postgres documents as usually working, not guaranteed; a `json_agg(t ORDER BY ..)` would be exact. No finding beyond noting it |
| 8 | `fetch_val` and `count` as `u64` | Fine |
| 9 | `Error::Config` for a bad fragment or alias | S15-11 |
| 10 | Text map of 1024 that starts over | S15-4 |
| 12 | Two README notices | Fine |
| 13 | No new dependencies | Confirmed |
| 14 to 18 | | Fine as described |

## Checks

- `check_coverage.py --step 15 --code crates tests benches fuzz .github`: 1315 requirements, 348 test obligations, 0 problems.
- `check_coverage.py`, plain: 1315 requirements, 348 test obligations, 0 problems.
- `check_step_refs.py`: 0 gaps.
- `budget.py`: 0 over the cap (step 41 at 174,594).
- `decisions_by_step.py`: 0 gaps on the branch, and 478 Decisions with 0 gaps on `origin/main` with the PR merged in.
- `manifest.json`'s changed IDs are R-0387, R-1314, T-0295 and T-0348, each covered by INDEX "Step 15's questions" (Q2, Q3).
- **CI on `13d75cc`:** push run 51933067125 and pull_request run 51933072081, both green. All 26 jobs passed, `pooler (pg 15..18)` included, and `pooler_reads` ran in both PgBouncer steps of each.
- **PR body:** accurate but for S15-10.
- **With PR #41 (step 32, head `4d61ef9`) beside it:** `git merge-tree` merges cleanly. The shared files are `ci.yml`, `README.md`, `manifest.json` and `tests/repo_policy.rs`. On the merged tree:
  - `cargo check --workspace --all-targets --locked --offline` passes.
  - `repo_policy` passes (38 tests).
  - `check_coverage.py` passes for steps 15 and 32 and plain.
  - `budget.py` and `check_step_refs.py` pass.

  Nothing in PR #41 implements `HasPk`, `KeyArg` or `RowSink` by hand, so the new required items break nothing there. PR #40 also merges cleanly with current `origin/main`. Either order works.

## Not run

- PgBouncer locally: CI's runs were read instead.
- Postgres 15 and 16 locally: CI only.
