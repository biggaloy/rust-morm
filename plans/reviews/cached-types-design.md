# Cached reads that decode by an old type (S15-36): design proposal

For the owner's approval. Design only: no plan file and no PR is edited.

- **Compared against** PR #40's head, `b834826c` (step 15's fix 4). I first reproduced the bug on `2f623d95`.
- **Prototype:** branch `wip/cached-types-design`. The recommended version is `wip-notes/proto6-onto-b834826c.patch`. The probes and their raw output are in `wip-notes/`.

## 1. In short

**The bug is wider than reported.** Behind PgBouncer with the caches on, any cached statement whose result changes shape is read by the old shape. Values come back wrong with no error, in model reads, `RETURNING`, streams, raw SQL, functions and `CALL`. One case also exists **straight to Postgres**: a cached raw `FETCH` or SQL `EXECUTE`.

**Recommended: every cached run behind a pooler describes its own result, in the same round trip.**

- Nothing is parsed or planned again. The prepared statement is still used.
- It works for raw SQL as well as models.
- After a type change, the next read is right, or is the same type error a direct connection gives. No write runs twice.
- It costs 7 bytes more sent, about 20 bytes more received per column, and 3 to 10 microseconds on a one-row read.

**Fix 4 already holds half of it.** Its `wire.rs` rewrites statement names on the way out, which is most of what this needs.

**In tests,** the code at `b834826c` gave 780 to 2,213 wrong reads in each 8 to 10 second stress run. The prototype gave none in about 400,000 reads, over Postgres 15 to 18 and four PgBouncer versions.

Five choices for you are in section 8.

## 2. The bug, reproduced

**Why it happens.** PgBouncer shares one server statement per text. When it opens a new server session, it prepares that text there, after the change, so Postgres sees nothing stale and returns no `0A000`. The driver still decodes by the columns it learned at its first prepare.

**How I ran it.** Postgres 15.20, 16.16, 17.11 and 18.6, each behind PgBouncer 1.26.1, with a `RECONNECT` after the change so that new sessions are used. All four versions gave the same 97 result lines.

| Path, caches on behind PgBouncer | Change | What came back |
|---|---|---|
| `get`, list, `.filter_cols`, `fetch_ref`, stream | `integer` to `bigint` | An error on every read, for good |
| The same | `double precision` to `bigint` | **`3.5e-323` for 7** |
| The same | `bigint` to `timestamptz` | **`-946684793000000` for 7** |
| The same | `text` to `bytea` | **The bytes, read as text** |
| Cached raw `SELECT` | `double precision` to `bigint` | **`3.5e-323` for 7** |
| Cached raw `INSERT .. RETURNING` | The same | **`2.08e-322` for 42**, and the row was written |
| Cached function, set-returning function, `CALL` | Result type changed | **Wrong in the same way** |
| Cached raw `SELECT *` | A column added or dropped | An error on every read, for good |
| Cached raw `SELECT *` | One column dropped, another of the same type added | **Right values under the wrong column names** |
| Cached `CALL` | The procedure gains an `INOUT` | An error on every call, for good |
| `.custom_plan()`, raw SQL that isn't cached (fix 4) | Any of these | Right, or a clear type error |
| `fetch_json` | Any of these | Right: Postgres builds the text |

- **The names matter too.** In the dropped-and-added case every type is the same, so checking types alone would miss it.
- **Behind PgBouncer 1.20.1 with the caches off:** not affected. Nothing is cached, and every read was right or a clear error.
- **Statements in transactions:** morm's transactions are step 20 and aren't built, and `db.hold()` is refused behind a pooler, so I couldn't run one. They use the same cached run, so by reading they have the same bug, and the fix covers them.

**Direct connections.** Postgres returns `0A000` for a cached `SELECT` or a write, and morm handles that. It doesn't for two utility statements that return another statement's rows:

| Cached raw SQL, straight to Postgres | What came back |
|---|---|
| `FETCH`, after the cursor was declared again with another type | **`3.5e-323` for 7** |
| `EXECUTE`, after the SQL-level `PREPARE` was made again with another type | **`3.5e-323` for 7** |

### Parameters

**Values bound as parameters don't have this problem.** morm declares each parameter's type itself, as a built-in carrier, and casts it in the SQL text. A new server session therefore parses the same types, whatever the column has become.

I changed a `double precision` column to `bigint`, `numeric`, `text` and `timestamptz` under a cached `INSERT` and a cached `WHERE v = $1`. Pooled and direct gave the same results in all four: the right rows, or a Postgres type error such as `operator does not exist: text = double precision`.

## 3. The recommended design

### An ordinary run

Today morm runs a cached statement through the driver's `query_raw`, which sends `Bind`, `Execute`, `Sync` and never asks what the result is. The driver's `query_typed` does ask, and builds its columns from that run's own answer. But it sends its text to be parsed each time.

So morm calls `query_typed`, and the wire hook changes three messages before they leave:

| The driver writes | What is sent |
|---|---|
| `Parse` (unnamed) | Nothing |
| `Bind` to the unnamed statement | `Bind` to the cached statement's name |
| `Describe` the unnamed statement | `Describe` the portal (one byte differs) |
| `Execute`, `Sync` | The same |

The driver doesn't miss the `Parse`'s answer: its loop skips that message and never requires it (tokio-postgres 0.7.19, `query.rs`).

Before the first row, morm compares the run's columns, names and types, with the prepared ones:

- **Same:** the decoders chosen at prepare are used, as now.
- **Different:** the decoders are chosen again from this run's columns, all its rows are read by them, and the cached statement is dropped so that the next use prepares it again. Results of any size stream straight through.

If the result has no rows there is nothing to decode, and the next run is checked in the same way.

### A type the connection has never met

The driver looks an unknown type up in the middle of the result, which hangs past about 200 rows (S15-19). Fix 4 catches that lookup, returns an error and closes the connection. For a cached statement this case is ordinary rather than rare: **every enum swap makes a new type**, so each connection would fail loudly after each swap.

So for this case only, the hook keeps the rows aside:

1. The run's description names a type that is neither built in nor one of the statement's own. The hook keeps the answer and tells the driver the result is empty.
2. morm has the driver look the new types up, in one extra round trip or a few.
3. The kept answer is handed to the driver, and its rows are read by their real types.

The statement itself runs once. Choice B sets how much may be kept.

### What it shares with fix 4

| Piece | In `b834826c` | To add |
|---|---|---|
| Following both directions, inside TLS too | `Wire`, `Layer`, `Writer` | Nothing |
| Replacing a statement's name on the way out | `Unnamed::message`, which takes a name out | The reverse: put one in, and leave the `Parse` out |
| Learning the driver's name for a statement | `Wire::record` | Keep the name in the cache entry |
| Reading the result's description | `Got`, for the lookup watch | Compare it with the types known |
| Decoding an unnamed run by its own answer (R-1309) | `drain` | The same for cached runs |
| Changing what the driver receives | Nothing: it only watches | Keep and hand back, for never-met types only |

**Size.** The prototype adds about 575 lines because it has its own message tracker beside fix 4's. Built into `wire.rs`, I estimate 250 to 300 lines plus tests. That is an estimate, not a count.

**Cached statements stay as useful as now.** Same names, same marker, same plans, nothing parsed or planned again. Fix 4's S15-29 worry, a statement pushed out of PgBouncer's cache and prepared again after a change, becomes harmless too: 36 of 36 such reads were wrong on `2f623d95`, and none in the prototype.

## 4. The options compared

| | Model reads | Raw SQL | After a change | Cost per read | Code |
|---|---|---|---|---|---|
| **1. Describe each run (recommended)** | Closed | Closed | Right, or a clear type error | Same round trips, 3 to 10 µs | About 250 to 300 lines |
| 2. Cast select lists to built types | Wrong type closed, **wrong value opened** | **Open** | Silently rounded or cut in some cases | Server time, lost index order | Select lists, every builder |
| 3. Check each value's length | **Partly** | **Partly** | Error only when sizes differ | Almost none | Small |
| 4. Type check written into the SQL | Closed | **Open** | One error, then another text | About none | Medium |
| 5. Never use cached statements behind a pooler | Closed | Closed | Right, or a clear type error | Parse and plan on every run | Small |
| 6. Describe in a separate message first | **Open between the two** | **Open between the two** | | One more round trip | Small |

**2. Casts.** Run on 15 to 18, same results on all:

- A cast to the column's own type keeps an index-only scan. A cast to another type keeps it too, but `ORDER BY "n"` then sorts by the cast's output, so the index order is lost and Postgres sorts.
- **Explicit casts change values with no error:** `2.5::numeric::int4` is 3, `2.5::float8::int4` is 2, a `bigint` above 2^53 loses digits as `float8`, `timestamptz` to `date` drops the time, and `'abc'::varchar(2)` is `ab`. That swaps one silent wrong value for another.
- They would replace R-1309's exact decoding, and each `expr` column, domain and custom type needs a rule of its own.
- On 200,000 rows of 10 columns, server time went from 20 ms to 40 ms with same-type casts.

**3. Length checks** can't tell `double precision`, `bigint`, `timestamptz`, `time` and `money` apart (8 bytes each), nor `integer`, `real`, `date` and `oid` (4 each). They can't check `text`, `bytea` or `json` at all, nor columns under the wrong names. The reported bug, `double precision` to `bigint`, passes the check.

**4. A type check in the SQL.** `(ARRAY["n"] = NULL::int4[]) IS NOT TRUE` in the `WHERE` disappears at planning and fails with `42883` before anything runs when the type differs. It adds almost nothing at run time (20 ms to 24 ms on the scan above). It was the best of the cheaper ideas, but it can't cover raw SQL, arrays need another form, and a column that really changed needs a second text for every query.

**5. Never caching** costs 7 to 19 µs more than option 1 for the simplest one-row query, and more for any query that takes time to plan.

**6. A separate describe,** or reading the statement generation before each run, leaves a gap in which the change can land, and a change made by hand doesn't move the generation.

**An upstream change** would be cleaner: a driver call that runs a prepared statement and reads it by the run's own description. I found no such issue or PR in rust-postgres with three searches. It's worth proposing, but morm can't wait for it, and option 1 could move to it later with no change for users.

## 5. What it costs

Release build, Postgres 18.6 behind PgBouncer 1.26.1, 10 columns. The time is the fastest of 24 blocks, in three separate runs. The machine was busy with other work, so read the differences, not the totals.

| | Described (new) | Today | Plain tokio-postgres, prepared | Plain, parsed each run |
|---|---|---|---|---|
| 1 row, µs | 115 / 104 / 78 | 105 / 97 / 75 | 99 / 92 / 73 | 134 / 111 / 85 |
| 50 rows, µs | 167 / 137 / 121 | 165 / 134 / 120 | 151 / 128 / 111 | 172 / 153 / 128 |
| 200,000 rows, ms | 118 / 108 / 99 | 120 / 111 / 99 | 126 / 108 / 104 | 127 / 112 / 100 |
| Round trips | 1 | 1 | 1 | 1 |
| Bytes sent | 53 | 46 | | |
| Bytes received, 1 row | 354 | 137 | | |
| Allocations, 1 row | 27 | 11 | | |
| Allocations, 50 rows | 84 | 67 | | |

- **The extra allocations** are the driver building its column list: 16 per run for 10 columns, about 600 bytes, and none per row.
- **They can be avoided.** An earlier version (`proto4`) has the hook remove the description when nothing changed, so the driver builds nothing: 11 allocations, as today. It took about the same time, needs more code on the read side, and either holds every changed result in memory or pauses the connection. I don't think 16 small allocations are worth that.
- **Straight to Postgres nothing changes,** apart from `FETCH` and `EXECUTE` under choice C.

## 6. What the user sees after a type change

| | Today | With the fix |
|---|---|---|
| `i32` field, column now `bigint` | An error on every read | Reads the value, through R-1309's decoder |
| `f64` field, column now `bigint` | **A wrong number** | A clear type error until the app is rebuilt, as straight to Postgres |
| Raw SQL | **A wrong value** | The new type, or a clear type error if the code asks for the old one |
| `SELECT *`, a column swapped | **Values under wrong names** | The new columns |
| `INSERT .. RETURNING` | **A wrong value**, row written | The right value, row written once |
| Text column now an enum | The old type, still readable | The enum |

**What's left for raw SQL: nothing where a changed type or column is read by the old one.** Two things remain that aren't this bug, and both are the same straight to Postgres:

- A change Postgres itself can't see: the same type with a new meaning, such as cents becoming dollars.
- A composite whose fields change keeps its type number, and the driver remembers the old fields. morm's own composites are read as text, so only a `FromSql` written by hand can meet it. This is by reading; I didn't run it.

**The README needs** this notice, in place of anything that warns about S15-36:

> **After a column's type changes, raw SQL returns the new type at once.** morm reads every result by the columns that run really returned, cached or not, so you never get a value read by an old type. If your code asks for the old Rust type, as with `row.get::<_, f64>` on a column that is now `bigint`, you get an error, not a number.
>
> - **What to do:** deploy the build that reads the new type together with the migration, or cast in the SQL (`v::float8`) so the result's type doesn't move.
> - **Very large results:** if a column changes to a type the connection has never seen, such as a new enum, behind a pooler, and the result is over 16 MB, that one call returns `Error::SchemaChanged`. The next call works. **A write may already have taken effect, so check before you repeat it.**

## 7. Tests

Run on the recommended prototype, on `b834826c`, except where it says otherwise:

| Check | Result |
|---|---|
| The 97 probe lines, Postgres 15, 16, 17, 18 behind 1.26.1 | Pooled is the same as direct in every case |
| The same behind PgBouncer 1.21.0 and 1.22.1 (Postgres 18) | The same |
| Raw SQL probes inside TLS | The same |
| Stress: 18 tasks, 6 connections, schema changes all the time, 15 to 18 | 0 wrong; every insert ran exactly once |
| The same for 60 s, 252 changes | 122,837 right, 0 wrong, 0 errors |
| The same on `b834826c` without the fix | 780 to 2,213 wrong per run |
| Messages cut into pieces of 1, 3, 7, 100 and 1,500 bytes | 0 wrong |
| Calls dropped at random moments, about 73,000 | 0 wrong, pool and server clean after |
| A change landing between the prepare and the run | Right |
| 40,000 rows, about 40 MB, changed type | Right |
| A Postgres error among a changed result's rows | The error, and nothing written by the write |
| Over the limit, a write returning a never-met type (limit lowered to 1,000 bytes) | `SchemaChanged` once, then right; the write had taken effect |
| `smoke`, `pooler`, `pooler_stale`, `pooler_reads` behind 1.26.1 | All pass |
| `smoke`, `unnamed`, `reads`, `statements`, `stale`, `decoding`, `pool` straight to Postgres 18 | All pass |
| `morm`'s 189 unit tests | All pass |

**Errors seen in the stress runs,** all loud:

- **Fix 4's own race:** about one `SchemaMismatch` in every two or three runs, with or without this fix. Choice D removes it.
- **PgBouncer refusing logins:** my `RECONNECT` sometimes caught it logging in to Postgres, and it then refused clients for its `server_login_retry`. Its log shows this for each case I checked.

**One change after most of these ran:** I extended the rename to cached statements with no columns, which fixes the `INOUT` case. After it I ran the probes again on 18 behind 1.21.0, 1.22.1 and 1.26.1, and a short stress run on 18. I didn't repeat the suites or Postgres 15 to 17.

**Not run:**

- Statements inside morm's transactions (not built).
- The full CI matrix. The suites ran on Postgres 18 and PgBouncer 1.26.1 only.
- PgBouncer's statement mode, and other poolers.
- The drop test together with cut messages showed nothing: every call was cut off before it finished.

## 8. Your choices

**A. How to fix it**

- **(a) Each cached run describes its own result.** Closes model reads and raw SQL. 3 to 10 µs and 16 small allocations per run. **Recommended.**
- (b) The same with no extra allocations, by removing the description on the way in. More code, and every changed result has to be held in memory, or its reading paused, which took still more code when I tried it (`proto5`).
- (c) The type check in the SQL, for models only, with raw SQL never cached behind a pooler. Raw SQL then costs 2 round trips instead of 1.
- (d) Never use cached statements behind a pooler. The least code, and every read is parsed and planned again.

**B. A changed result with a type the connection has never met, such as after an enum swap**

- **(a) Keep up to 16 MB aside, look the type up, then read it.** Over that, `Error::SchemaChanged` once, and the message says a write may have taken effect. **Recommended.** It's only ever used on a connection's first meeting with a new type.
- (b) The same with no limit. Never an error, but one huge result could use up the app's memory.
- (c) An error each time, closing the connection, as fix 4 does. By my estimate about 120 fewer lines, but every connection fails loudly after every enum swap.

**C. Cached `FETCH` and SQL `EXECUTE`, wrong straight to Postgres too**

- **(a) Never cache those two.** They take 2 round trips instead of 1, and the README's round-trip table says so. **Recommended.** Tested: both read right.
- (b) Describe each run there as well. Keeps 1 round trip, but puts the wire hook on every direct connection for two rare statements.

**D. Fix 4's remaining error** (`SchemaMismatch`, when a type changes between an uncached statement's describe and its run)

- **(a) Use the same keep-aside there,** so the run succeeds instead. A few lines once B is built. **Recommended.** I haven't prototyped this one.
- (b) Leave the loud error as it is.

**E. When**

- **(a) Its own PR, right after PR #40 merges and before step 16 starts.** **Recommended.** It builds on fix 4's `wire.rs`, and #40 is already large and has been through four checks. The bug is in step 14's code, already on `main`, so merging #40 doesn't make it worse, and nothing is released yet. Step 16 adds the public raw SQL calls, so the fix should be there first.
- (b) Inside PR #40. One PR fewer, but it reopens that review.

## 9. What changes in the plan, in outline

No new IDs are given here.

| Where | Change |
|---|---|
| R-1309 (step 15) | Behind a pooler, a cached run's decoders are checked against its own result's columns, and chosen again when they differ |
| R-0703, R-0716, R-0718 (step 14) | A cached run behind a pooler describes itself. A changed result drops the cached statement. `FETCH` and `EXECUTE` are never cached |
| R-1246 (step 14) | No rule changes. The text says that the marker guards against stale plans and functions, and that decoding doesn't rely on it |
| R-1313 (step 17) | `RETURNING` follows the same rule |
| R-0719 (step 20) | In a transaction, a changed result is read, not an error |
| `contracts.md` | `SchemaChanged`: also a changed result over the limit, when a write may have taken effect. The query entry point's row |
| Step 50 and the README | The notice in section 6, and `FETCH` and `EXECUTE` in the round-trip table |

**Tests the build needs:**

- Every row of section 2's tables, on 15 to 18, behind each PgBouncer in CI, and with TLS.
- The stress run, with its count of writes.
- A unit test of the hook with the bytes cut at every size, in both directions. My first version had a bug that only this kind of test found.
- Calls dropped while rows are kept aside.
- Counters showing one decoder choice per prepare in the ordinary case (T-0347).
- The wire's extra bytes per run, so a cost can't creep in unseen.
