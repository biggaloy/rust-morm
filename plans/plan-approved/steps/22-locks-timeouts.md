# Step 22: Locks, timeouts and cancellation

- **Phase:** Runtime
- **Depends on:** 21, 19
- **Can run beside:** 08, 09, 23, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 51, 52, 53, 54, 57, 58, 59, 60
- **Crates:** `morm`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these: each section from the heading that starts as named to the next heading; an INDEX Decisions entry, that entry; and another step's file, the whole of it, or where a part is named, that part, from its heading to the next heading:

- `../proofs.md` › 4. `async |tx|` closures and `.retry(n)`: pass in the owner's shape (DA, DF2)
- `12-hold-pooler.md`

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Prevent Postgres deadlocks and bound every lock wait.

## Deliverables

- `tx.lock`, `.for_key_change()`, `.lock_ordered()`, advisory locks, `.skip_locked()`, bulk sorting, single-statement retry, every timeout, cancellation

## End-to-end check

Forced deadlocks of both kinds resolve as specified, and a cancelled request's query is gone from `pg_stat_activity` with its locks released.

## Out of scope

- The lock-order detector (step 49)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Reading and writing / Deadlocks

**R-0452** **Postgres deadlocks:**

**R-0453**

```rust
db.retry(3).transaction(async |tx| {
    tx.lock::<Account>(&[from, to]).run().await?;       // same order every time
    tx.update::<Account>(from).set_expr(F.balance, "balance - $1", &amount).run().await?;
    tx.update::<Account>(to).set_expr(F.balance, "balance + $1", &amount).run().await?;
    Ok(())
}).await?;

db.update_q::<Job>().any(F.id, &ids).set(F.done, true).lock_ordered().run().await?;
tx.select::<Job>().filter().qc(F.state, "=", &"queued").limit(10).skip_locked().fetch().await?;
tx.advisory_lock(&["billing", "reports"]).await?;
```

- **R-0454** **Bulk writes are sorted.** `insert_many`, `upsert` batches, `update_each` and `delete_ids` sort input by key, skipping sorted input. Inserts lock in that order. For updates and deletes it usually holds, but the planner chooses the order, so a hash join can differ. `.lock_ordered()` is the guarantee.
- **R-0455** **`.lock_ordered()`** on `update_q`, `delete_q`, `update_each` and `delete_ids` locks rows in key order in the same statement, with a CTE and no extra round trip. It uses `FOR NO KEY UPDATE`, so child inserts aren't blocked, and `FOR UPDATE` only for deletes and updates of key columns. It adds query work, so it's opt-in, and the benchmark shows how much.
- **R-0456** **`tx.lock::<T>(&ids)`** runs `SELECT ... WHERE pk = ANY($1) ORDER BY pk FOR NO KEY UPDATE`. `NO KEY` means child inserts aren't blocked by foreign key checks. `tx.lock(&ids).for_key_change()` takes `FOR UPDATE`, for rows you will delete or whose key you will change.
- **R-0457** **One byte order everywhere.** App sorting and `ORDER BY` must agree, so text keys use `COLLATE "C"`, which matches Rust's byte order. Numbers and UUIDs already agree.
- **R-0458** **Foreign keys:** a child insert takes `FOR KEY SHARE` on the parent. A normal update of the parent doesn't conflict with that. Deleting the parent, or changing a key column it's referenced by, does. Plain `tx.lock` doesn't protect those paths: `FOR NO KEY UPDATE` lets a child insert in, and the later delete must wait for it, which can deadlock. They need `tx.lock(&ids).for_key_change()`, which blocks child inserts until commit.
- **R-0459** **`tx.advisory_lock(&keys)`** serializes work across tables when row order isn't practical, and it releases at the end of the transaction. Keys are the first 8 bytes of the SHA-256 of each string, a documented algorithm, because services must compute the same key across builds. Keys are sorted before locking.
- **R-0460** **`.skip_locked()`** on a list adds `FOR UPDATE SKIP LOCKED`, so queue workers skip claimed rows. It exists only on `tx`.

**R-0461** **Automatic retry:** a single statement outside a transaction retries once when Postgres reports `40P01` or `40001`, or when it failed before being sent. That's the complete list: a lost connection after sending has an unknown outcome, and a stream that has delivered rows never retries.

**R-0464** **Limiting the damage:**

| ID | Setting | Default | Effect |
|---|---|---|---|
| R-0465 | `lock_timeout` | 5s | One lock wait past this returns `LockTimeout` |
| R-0466 | `transaction_timeout` | 30s | A `db.transaction` past this returns `TransactionTimeout` |
| R-0467 | `idle_in_transaction_session_timeout` | 1m | Postgres ends a transaction left open and idle |
| R-0468 | `client_connection_check_interval` | 5s | Postgres stops a running query when the client has gone |
| R-0469 | `tx_warn_after` | 1s | Logs a slow transaction, usually a network call inside it |

- **R-0470** `lock_timeout`, `idle_in_transaction_session_timeout` and `client_connection_check_interval` are connection startup parameters, so they add no round trip. All exist on every supported version, which matters because an unknown startup parameter fails the connection. With `pooler = "transaction"` they aren't sent (section 11).
- **R-0471** **`transaction_timeout` covers only `db.transaction`.** Postgres's setting also applies to single statements and would break long queries, so it's sent as `SET LOCAL`, pipelined with `BEGIN`, on Postgres 17+. It ends the connection, and the pool replaces it. Postgres 15 and 16 use a client-side timer, which cancels the query and discards the connection.
- **R-0472** `.lock_timeout(Duration::from_secs(30))` and `.transaction_timeout(Duration::from_mins(5))` raise a limit for one transaction.
- **R-0473** **Cancelled requests:** when a future is dropped mid-query, as when a client disconnects, a queued rollback isn't enough, because the running query keeps its locks. morm spawns a cancel using the same TLS settings, and discards the connection. `client_connection_check_interval` is the backstop if the runtime is shutting down.
- **R-0474** **Visibility:** `pool_stats()` counts deadlocks, retries, lock timeouts and `NestedConnection` errors.

### Performance and memory / Behind a pooler

- **R-0672** **`SET LOCAL` still works,** because it ends with the transaction.
- **R-0674** `tx.advisory_lock` is unaffected, because it ends with the transaction.
- **R-0677** **Prepared statements** need PgBouncer 1.21+ with `max_prepared_statements` set. On 1.20, the oldest PgBouncer morm supports, set `statement_cache = 0` and `shape_cache = 0`, so nothing is cached: each statement morm writes runs through `query_typed`, in one round trip, and raw SQL in a transaction of its own, in four. Owner decision DK1.

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0769 | `tx.lock`, `advisory_lock` or `.skip_locked()` outside a transaction | Compile error |

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0047 | integration | cancellation |
| T-0048 | integration | forced deadlocks in both kinds |
| T-0052 | integration | single-statement and transaction retry limits |
| T-0053 | integration | every timeout |
| T-0054 | integration | cancelled queries releasing their locks |
| T-0056 | integration | `.lock_ordered()` and bulk writes under concurrent load |
| T-0057 | integration | advisory key stability |
| T-0058 | integration | `skip_locked` with rival workers |
| T-0100 | integration | `tx.lock` with and without `.for_key_change()` against child inserts |
| T-0104 | integration | every `pooler = "transaction"` rule and the skipped limit check behind a real PgBouncer, in the `pooler` job, among them that a session through PgBouncer in transaction mode, logging in as a role left at a non-UTC zone such as `Europe/Berlin`, on a server whose own zone is another, reports `TimeZone` as `UTC` in every transaction, also after another client's `SET timezone` on the same server connection, and shows the binary's `application_name` in `pg_stat_activity`, on every PgBouncer and Postgres pair the `pooler` job runs, PgBouncer 1.20.1, 1.22 and 1.26.1 against Postgres 15 to 18, as step 12 sets the job up; on 1.22 and 1.26.1, each set to `max_prepared_statements = 200`, the statement caches are on and cached statements run through PgBouncer's prepared statement support; and on 1.20.1, with `statement_cache = 0` and `shape_cache = 0`, every statement runs through `query_typed`; each instance runs at least three server connections, and each test that relies on reaching several of them asserts that its clients reached at least two server sessions, counted by `pg_backend_pid()` |
| T-0333 | integration | **A list where one key is bound, in `tx.lock`, on Postgres 15–18:** `tx.lock::<M>(&[List(&ids)])`, and a composite key whose tuple holds a `List`, return `Error::ListOutsideComp` naming `lock` before anything is sent, and the transaction still runs its next statement; with plain keys the same call takes its locks |
