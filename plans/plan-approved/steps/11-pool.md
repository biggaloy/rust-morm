# Step 11: `morm::Pool`

- **Phase:** Runtime
- **Depends on:** 10
- **Can run beside:** 04, 05, 06, 07, 08, 09, 13, 28, 29, 30, 31, 32, 33, 34, 35, 56
- **Crates:** `morm`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 12. `deadpool` with our own manager: pass

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

The pool, with sizing, budget and failure rules.

## Deliverables

- `morm::Pool` on `deadpool`, dynamic size, idle shrinking, recycling, `recycle_when`, the shared `max_connections` budget through the `morm-core` function, version refusal, failover, `pool_stats()`, an internal query entry point that later steps build on
- The pool replaces step 10's interim `Db`, which holds the opened pool's settings and one connection opened at the call, as `contracts.md` records under `impl Db`: `Db::__opened()`, hidden, stays, reading the pool's settings, and `Db::__client()`, hidden, hands step 10's tests in `tests/tests/config.rs` a connection checked out of the pool instead, until `Conn::run` replaces it. Those tests keep passing

## End-to-end check

`SELECT 1` through every pool type under load grows and shrinks the pool, a Postgres restart is survived, and a pool over budget is lowered with a warning.

## Context from other steps

Owned elsewhere, and quoted so this step needs no other file. Nothing here needs a test in this step.

> ```toml
> # An example. Every setting, at its default and with what it does, is in morm-core's shipped morm.toml
> [database]
> # Either a URL, or the separate fields below. Separate fields override URL parts.
> url = "${DATABASE_URL}"
> host = "/var/run/postgresql"     # Unix socket directory or hostname
> port = 5432
> name = "app"
> user = "app"                     # no password needed with peer auth on a Unix socket
> password = "${MORM_DB_PASSWORD}" # keep secrets in the environment
> sslmode = "require"              # the default; TCP only, a Unix socket never uses TLS; disable, prefer, require, verify-ca, verify-full
> target_session_attrs = "any"     # "read-write" finds the primary among several hosts
> connect_timeout = "5s"
> application_name = "auto"        # the binary's name; shows in pg_stat_activity
> search_path = "public"           # pinned, so another role can't shadow objects
> pooler = "none"                  # "transaction" when connecting through PgBouncer in that mode
>
> [database.migration]             # owner role, so the app can run with fewer privileges
> url = "${MORM_MIGRATION_URL}"
>
> [server]                         # optional: the database server, which SQL can't report
> ram = "8G"
> cores = 4
>
> [pool]
> min = "auto"                     # 2 x [server] cores, or of this machine if unset
> max = "auto"                     # 10 x min
> processes = 1                    # app processes sharing this database
> idle_timeout = "5m"              # shrink to 1 after this
> last_idle_timeout = "1h"         # then close the last one
> max_queries = 50000              # 0 = no limit
> max_lifetime = "off"
> hold_warn_after = "1h"
> wait_timeout = "5s"              # longest wait for a connection; can't be off
> max_holds = "auto"               # max / 4, at least 1
> lock_timeout = "5s"              # longest wait for one lock
> statement_timeout = "off"        # longest single statement
> statement_cache = 256            # prepared compile-time statements per connection
> shape_cache = 128                # prepared runtime-built statements per connection
> shutdown_timeout = "30s"         # db.close() waits this long
> plan_cache_mode = "auto"         # or force_custom_plan, force_generic_plan
> transaction_timeout = "30s"      # longest db.transaction
> idle_in_transaction_session_timeout = "1m"
> client_connection_check_interval = "5s"
> tx_warn_after = "1s"
> check_schema = "on"              # "off" starts against a schema that may not match: read the README first
> stale_cooldown = "60s"           # one window for pool-wide stale repairs, the epoch, the pooler cool-down; 1s to 10m
> stale_cooldown_max = 64          # cool-down entries per pool, behind a pooler only; 1 to 4096
> stale_pending_expiry = "60s"     # how long a pending entry keeps a stale statement fresh; "off", or "0s" to 10m
> stale_pending_max = 64           # pending entries per pool; 0 (off) to 4096
> servers = "auto"                 # or "several" when one host reaches several servers, or "one"; read the README first
>
> [pools.replica]                  # a read replica
> host = "db-replica.internal"
> read_only = true
>
> [pools.replica.server]           # a pool on a different server describes that server
> ram = "16G"
> cores = 8
>
> [pools.jobs]                     # optional named profile
> user = "app_jobs"                # any [database] field can be set here
> password = "${MORM_JOBS_PASSWORD}"
> min = 1
> max = 4
>
> [outbox]
> batch = 100                      # events claimed at once
> poll_interval = "1s"
> lease = "60s"                    # a crashed worker's events return after this
> max_attempts = 10
> retention = "7d"                 # how long delivered events are kept
>
> [telemetry]                      # used by the tracing and metrics features
> span_sample = 0.01               # share of queries that get a span: 0 = none, 1 = all
> slow_query = "250ms"             # always report slower queries, pool wait included; "off"
> metrics_interval = "10s"         # how often metrics are published
>
> [migrations]
> dir = "morm-migrations"
> min_postgres = 15
> scratch_url = "${MORM_SCRATCH_URL}"
> ```
>
> | `MORM_POOL` | Named pool this process opens, instead of `[pool]` |
>
> **Named pools** are full connection profiles. Any `[database]` field can be set in `[pools.<name>]`, so a job can log in as another role or reach another host. Unset connection fields come from `[database]`, and unset pool settings from `[pool]`, except `min`, which defaults to 1. A separate process can open only its own profile, so job settings live in the same file:
>
> ```rust
> let db = morm::Db::connect().await?;                                 // reads morm.toml: [database], [pool]
> let db = morm::Db::connect_as("jobs").await?;                        // reads morm.toml: [pools.jobs]
> let db = morm::Db::options().min(10).max(90).connect_to(url).await?; // or set values in code
> ```
>
> - Suggestions cover `[server]`, `[pool]` `min`, `max` and `processes`, plus `max_connections`, `shared_buffers`, `effective_cache_size`, `work_mem` and `maintenance_work_mem`.
>

## Out of scope

- Statement caches (step 14)
- `db.hold()` and pooler rules (step 12)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Migrations / Runtime guarantees

- **R-0603** `morm` refuses to connect to a server below 15.

### Performance and memory / `morm::Pool`

**R-0624** `morm::Pool` is the generic `deadpool` crate with our own connection manager, not `deadpool-postgres`, whose statement cache has no size limit. `deadpool` provides the tested parts: waiting with timeouts, closing and resizing. morm provides the rest:

- **R-0626** **Health check:** `client.is_closed()` at checkout, with no extra query, so checkout adds no round trip.
- **R-0627** **Errors:** a pool wait timeout becomes a typed `PoolBusy`.
- **R-0628** **Sizing:** warm start, idle shrinking and limit checks, below.

**R-0629** Each query takes a connection, runs, and releases it. Connections are not shared between tasks, so one slow query only holds its own connection, a dropped connection fails only its own request, and timeouts work normally. A request dropped mid-statement sends a cancel request for its statement, and its connection keeps counting against the pool's `max` and the connection budget until it has closed, even if the pool closes first, and then for at most `wait_timeout` more, R-0650.

**R-0631** Everything goes through `db`, so the pool can be replaced later without changing application code.

### Performance and memory / Dynamic size

| ID | Setting | Default | Meaning |
|---|---|---|---|
| R-0632 | `min` | 2 × cores | Connections opened at startup |
| R-0633 | `max` | 10 × `min` | The ceiling |
| R-0634 | `idle_timeout` | 5m | Idle connections close, down to 1 |
| R-0635 | `last_idle_timeout` | 1h | The last connection closes too, so an idle app can reach 0 |
| R-0636 | `max_queries` | 50000 | Replace a connection after this many queries; 0 disables it |
| R-0637 | `max_lifetime` | off | Replace a connection after this age |

- **R-0638** **`min` is not a floor.** It only sets the warm start. Connections reopen on demand, and the first query after a full idle period pays the connection cost.
- **R-0639** **Limits never interrupt work.** `max_queries` and `max_lifetime` are checked only when a connection returns to the pool.
- **R-0640** **Custom rules:** `Db::options().recycle_when(|c| c.queries > 50_000 || c.age > hours(6)).connect()`.
- **R-0641** **Cores:** Postgres doesn't report its core count over SQL. The default uses `[server] cores`, or the machine running the app when that's unset. If the database is elsewhere, set `[server]`.
- **R-0642** **Failover:** on a pool that isn't `read_only`, a connection that returns `25006` (read-only transaction, after a primary switch) or an admin shutdown error is discarded, not reused. With several hosts and `target_session_attrs = "read-write"`, replacements find the new primary.
- **R-0643** **Queues:** a request that can't get a connection waits up to `wait_timeout`, then returns `PoolBusy`. Waits are never infinite. One `wait_timeout` covers all of it: the wait for a slot, for an old connection's server process to end, R-0650, and for "too many clients" to clear, R-0653. A request that waits for an old process takes a connection that comes back to the pool meanwhile, at once and before later requests, instead of opening one; one that retries "too many clients" takes one at its next try.
- **R-0644** **Separate processes:** a service job, cron or background worker running as its own process must not start a pool with `min` above 1. It should use `Db::connect_as("jobs")`, `MORM_POOL=jobs`, or `MORM_POOL_MIN=1`, because the default of 2 × cores would open connections it doesn't need. The pool still grows on demand.

### Performance and memory / Sizing guidance

- **R-0645** Connections needed ≈ queries per second × seconds each query holds a connection. For example, 2,000 queries/s × 5ms needs about 10.
- **R-0646** Only as many queries run at once as Postgres has free CPU cores. Extra connections help when queries wait on disk, locks or a slow network. When everything is CPU-bound, they only move the queue into Postgres and add contention and memory.
- **R-0647** `db.pool_stats()` reports wait time, busy, idle and waiting connections, and holds. These are plain atomic counters and always on, because a request waiting for a connection is invisible to Postgres: the server sees fast queries while users see slow responses. If tasks wait while Postgres CPU isn't maxed out, raise `max`. If Postgres CPU is maxed out, a bigger pool won't help, so fix the queries or add cores.

### Performance and memory / `max_connections`

**R-0648** At startup, morm reads `max_connections` and the reserved slots, then computes:

**R-0649**

```
budget = (max_connections - reserved - safety margin) / processes
```

**R-0650** Pools open in one process share the budget, so `db.pool("jobs")` beside the default pool can't double it. If `min` or `max` exceed the budget, including explicit values, morm lowers them and emits a warning, through `tracing` when enabled and stderr otherwise. Pools share a budget when they reach one server, however they reach it: the server is known by `pg_control_system().system_identifier` and `pg_is_in_recovery()`, read at login. A pool opened when the process's other pools on that server have used the whole budget keeps 1 connection over it, with a loud warning; at most one pool per server may go over, and a further one is refused with `Error::Config` saying why. A pool that is closed or dropped closes its idle connections at once and keeps its share until all its server processes have ended, for at most `wait_timeout`, those `db.close()` found busy or cancelled when its `shutdown_timeout` ran out included; neither `db.close()` nor a runtime that shuts down waits for them. A pool opened meanwhile, whose `max` that share would lower, waits for it, so a pool closed and opened again gets its `max`. A starting pool's first connection takes 1 from before it opens, on every server the process's pools reach until its login says which. While one of these has no room, and a closed pool's share or a momentary extra to come back, the pool waits with nothing open. Both its waits are one `wait_timeout` together. Pools that start at once are each sized beside the others' 1. One still logging in may be on another server, so a pool whose `max` its 1 would lower waits for that login, which waits for no pool, so two can't deadlock. So only the 1 allowed above passes the budget, and the login of a pool then refused. A process still there when a closed pool's `wait_timeout` ends, its statement longer, which `db.close()` doesn't cancel, or its exit slower, is counted no longer: a pool opened then can pass the budget by it until it ends, as the README says. A hold that outlives a dropped pool keeps the share while it has its connection, then the same way. A connection that has left its pool, however it did, or whose open failed or was dropped, in its login too, counts against the pool's `max`, and so the budget, until its server process has ended, when the server closes the socket, or for at most `wait_timeout` after it closed or its open ended. An open that tries several of its hosts counts once, so the bound is on each server's processes when no two hosts are the same server. While a pool has `max` server processes, a checkout that needs a new connection first waits for one that has left the pool to end, or for a connection to come back, R-0643. So the pool's server processes never pass `max`, and one more while a stale session's replacement opens beside it, as long as each exits within `wait_timeout`; one that takes longer is counted no longer, so the pool can pass `max` by it, as the README says. Behind a pooler, which closes its side at once, the bound is on the pool's client connections to it: its own pool size bounds the server processes. A role that can't run a function the login statement runs, `pg_control_system()`, `pg_is_in_recovery()` or `current_setting`, opens no pool: `Error::Config` names the function the server refused and the `GRANT EXECUTE` that fixes it, with the server's own message; when that message names none of them, the error quotes the server and names no grant.

**R-0652**

```
morm: pool max 160 lowered to 92 (max_connections=100, reserved=3, margin=5)
```

**R-0653** The default `max` is deliberately generous. On a larger server, raise `max_connections` in Postgres to match, and `morm-admin size` suggests the value. morm can't see other apps on the same server, which is what the margin is for, and `processes` is set by hand. When several separate processes share a server, Postgres is the real limit: on "too many clients", morm retries with a short backoff before returning the error.

### Managed enums

- **R-0975** **Stale generation.** The pool holds a generation counter for connections, in one atomic word, and each connection remembers the value it started with. A checkout compares them with one atomic read and no lock, and replaces a connection that's behind, opening the new one within R-0650's bound. Step 14 raises the counter only through its gate's *replace* action, at most once per `stale_cooldown` plus once per migration the pool learns between two such actions, by a move of its last-read `<n>`, so after an enum swap the other connections don't each have to fail first. Behind a pooler, with `pooler = "transaction"`, it's never raised, because replacing a client connection can't reach the server session that holds the stale code. Owner decisions SD and MB. `pool_stats()` counts these replacements.

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0043 | integration | pool growth and idle shrinking |
| T-0044 | integration | `max_connections` adjustment |
| T-0065 | integration | connections discarded on `25006` |
| T-0086 | integration | two pools sharing the connection budget |
| T-0147 | integration | **Stale generation:** raising the counter replaces every older connection at its next checkout, once each, and a checkout with no change does no extra round trip. |
