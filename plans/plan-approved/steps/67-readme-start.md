# Step 67: README: the guide, its tables and the settings notices

- **Phase:** Finish
- **Depends on:** 48, 49, 44, 46, 43
- **Can run beside:** nothing
- **Crates:** all
- **PR approval:** the owner approves the PR

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- nothing else

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

Split from step 50 for the context budget; steps 67, 68 and 50 write one README in that order, and a mention of step 50 in another step's text means all three.

## Goal

The first part of the README: what morm is, the quick start, every table, and the notices beside the settings and `pooler`.

## Deliverables

- The README from its opening to the notices beside the pool settings, with every table
- CI check comparing the Extra calls table with the public API

## End-to-end check

The README part this step writes reads on its own, and the Extra calls check passes.

## Out of scope

- The notices from `read_only` and host lists on (steps 68 and 50)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### README.md

**R-0798** One compact, complete file at the repo root. It must be enough to use morm efficiently without other docs, and it must be explicit about doing the right thing. It's included as crate docs (`#![doc = include_str!("../README.md")]`), so CI compiles every example and it can't go stale.

- **R-0799** What it is and why: a few lines, plus benchmark numbers.
- **R-0800** Quick start: install, `morm-admin init`, first model, first query.
- **R-0801** **Pick the right call**, near the top:

| ID | You want to | Use | Not |
|---|---|---|---|
| R-0802 | Send the data on unchanged | `fetch_json`, `stream_json` | `fetch`, then serialize |
| R-0803 | Read a few columns | `fetch_raw` | `fetch` |
| R-0804 | Read and compute, no changes | `fetch_ref` | `fetch` |
| R-0805 | Keep or pass data around | `fetch` | |
| R-0806 | Change known fields | `update` | Fetching the row first |
| R-0807 | Set one value on many rows | `update_q` | A loop of `update` |
| R-0808 | Set different values on many rows | `update_each` | A loop of `update` |
| R-0809 | Do math on a value | `set_expr` | Read, compute, write |
| R-0810 | Fetch related rows | `= ANY` or a JOIN | A query per row |
| R-0811 | Add many rows | `insert_many` | A loop of `insert` |
| R-0812 | Handle huge results | `stream` | `.all()` |

- **R-0813** **Performance rules:** never query in a loop, always limit lists, select through the narrowest view, keep transactions short with no network calls inside them, index what you filter on, release every `db.hold()`, use `tx` and never `db` inside a transaction, no network calls or app `Mutex` waits inside one, build rows inside a retried closure, lock several rows with `tx.lock`, use `.lock_ordered()` on contended bulk updates, put side effects in `after_commit`.
- **R-0814** **Extra calls, one line each.** Every opt-in call, escape hatch and override gets one line saying when to use it. A public option with no line here is a documentation bug, and CI compares this table with the public API.

| ID | Call | Use this when |
|---|---|---|
| R-0815 | `.allow_missing()` | You will not handle a 0-row error |
| R-0816 | `#[col(json_string)]` | JavaScript clients read this integer, and it can pass 2^53 |
| R-0817 | `schema = "..."` | A model's table lives outside the default schema |
| R-0818 | `mgr mode development` | This is a local or staging database, and you want `rollback` |
| R-0819 | `mgr revert ID` | You must undo a migration in production |
| R-0820 | `rollback --production` | `revert` can't work and you accept the risk; a reason is required |
| R-0821 | `mgr squash --to ID` | The chain has grown long, and every database has passed `ID` |
| R-0822 | `tx.emit` | An event must not be lost if the app crashes; use `after_commit` when losing one is acceptable |
| R-0823 | `tx.emit_keyed` | Events about the same thing must arrive in order |
| R-0824 | `fields = "..."` | A view is public, and new columns must stay out until you add them |
| R-0825 | `input = "..."` | A view takes a request body that creates a row |
| R-0826 | `patch = "..."` | A view takes a partial update, such as a PATCH body |
| R-0827 | `.allow_empty()` | An empty update is fine, and you will not handle `EmptyPatch` |
| R-0828 | `span_sample` | You want more or fewer query spans in your tracing platform |
| R-0829 | `morm::sample_scope` | A traced request must keep all of its query spans |
| R-0830 | `slow_query` | You want slow queries reported from the app, including time waiting for a connection |
| R-0831 | `metrics_interval` | Your graphs need finer detail, or your platform bill needs to come down |
| R-0832 | `.explicit_ids()` | You insert, stream or upsert rows with ids you already have, such as an import |
| R-0833 | `morm::OrDefault` | A nullable column has a default, and you sometimes need a real NULL there |
| R-0834 | `.for_key_change()` | You will delete locked rows or change their keys, and other requests add child rows |
| R-0835 | `blocking` | A `clean` function is slow, such as password hashing |
| R-0836 | `morm::allow_repeats` | Your code is meant to repeat one query, and the loop detector fails it |
| R-0837 | `pooler = "transaction"` | You connect through PgBouncer in transaction mode |
| R-0838 | `.tag()` | You need to trace a query in the server logs back to the code that ran it |
| R-0839 | `morm-admin size` | You change pool or Postgres memory settings and want to check they fit the server |
| R-0840 | `size --here` | You need a starting config for the machine you're on |
| R-0841 | `size --measure` | You want estimates based on your app's real statements |
| R-0842 | `[server]` | The database runs on another machine, so morm can't read its size |
| R-0843 | `shape_cache` | Logs show churn in runtime-built queries, or your app has many builder query shapes |
| R-0844 | `#[col(secret)]` | A column must never reach JSON or logs, such as a password hash |
| R-0845 | `#[model(deserialize)]` | You load a full model from trusted data, such as a cache; never from a request |
| R-0846 | `keep_case` | You're matching an existing mixed-case table or column |
| R-0847 | `tx.get_for_update` | Your logic must see the current row before changing it, and `set_expr` can't express it |
| R-0848 | `#[col(version)]` | Users edit a row over time, and a stale save must fail, not overwrite |
| R-0849 | `.in_batches(n)` | You change so many rows that one transaction would hold locks too long, and it needn't be atomic |
| R-0850 | `.version(v)` | You update a `version` column and hold the value the client read |
| R-0851 | `.ignore_version()` | A server-side update may overwrite whatever version is there |
| R-0852 | `tx.set_local(name, &value)` | A setting must last one transaction, such as the tenant for RLS |
| R-0853 | `db.insert_stream` | Your rows are too many to hold in memory, such as an import from a file |
| R-0854 | `db.load_related` | You need the child rows of a whole list |
| R-0855 | `.keyset(...)` | You page through a list that can go deep |
| R-0856 | `.order_by_allowed(...)` | A client chooses the sort column |
| R-0857 | `morm::quote_ident` | You use a dynamic table or column name in `q_unchecked` or `sql_unchecked` |
| R-0858 | `.custom_plan()` | A query is slow only for some values, because your data is skewed |
| R-0859 | `nulls_not_distinct` | A unique column may hold only one NULL |
| R-0860 | `#[derive(PgEnum)]` | You're matching a Postgres enum that morm must never change; use `TextEnum` otherwise |
| R-0969 | `#[derive(PgDomain)]` | A column uses a Postgres domain that already exists |
| R-0970 | `#[derive(PgComposite)]` | A column uses a Postgres composite type that already exists |
| R-0971 | `#[pg_domain(...)]` | You want migrations to create and track a domain, so one rule on a value lives in the database |
| R-0972 | `#[pg_composite(...)]` | You want migrations to create and track a composite type, for fields stored together in one column |
| R-0973 | `#[pg_enum(...)]` | You need a real Postgres enum and want migrations to manage it, including adding, renaming, removing and reordering values; use `TextEnum` otherwise, because removing or reordering replaces the type |
| R-1002 | `#[pg_type(name = "...")]` | A bare derive must bind to a type whose name isn't the snake_case of your Rust name |
| R-1003 | `#[pg_enum(value = "...")]` | A variant's Postgres label isn't the snake_case of its name |
| R-1004 | `#[pg_enum(was = "...")]` | You renamed a value, and the migration must rename it and not remove and add it |
| R-1005 | `#[pg_enum(unknown)]` | Old binaries must keep reading rows during a rollout that adds a value |
| R-1058 | `#[derive(TextEnum)]` | A column holds one of a fixed set of values; prefer this to a Postgres enum |
| R-1057 | `#[text_enum(unknown)]` | Old binaries must keep reading a `TextEnum` column during a rollout that adds a value |
| R-1006 | `#[pg_enum(deprecated)]` | You're removing a value in a rolling deploy, and `contract` must wait until this release has shipped |
| R-1007 | `max_rewrite_mb` | You want a different size limit on rewriting a table under a full lock |
| R-0974 | `morm::pg_sequence!` | You need numbers from a sequence that no identity column owns, such as invoice numbers |
| R-1068 | `proof = "..."` | A managed function or procedure takes arguments, or a migration can only prove it through a call you choose; repeat it for each path that matters, and a body using `EXECUTE` or a trigger function with no trigger must have one |
| R-1086 | `PERFORM 'PRAGMA:TABLE: ...'`, `PERFORM 'PRAGMA:TYPE: ...'` | `plpgsql_check` reports a false error because it can't see a table or a record's fields, such as a temp table the function creates; every other line is still checked, and the notice below says what this can hide |
| R-1087 | `PERFORM 'PRAGMA:DISABLE:CHECK'` | A false error can't be described with `TABLE` or `TYPE`, such as a constant `1/0`; it hides real breaks until its block ends, so read the notice below first |
| R-1088 | Accepting a `plpgsql_check` finding | A finding is false on this one migration and you won't change the function; the next migration that reaches the function checks it again, and the notice below says what this can hide |
| R-1089 | Accepting a narrowing | A variable is narrower than what it reads, and you know the values will always fit |
| R-1094 | Accepting a changed column | A column's type, length or precision changes, and you've read what morm lists and its limits still fit; being listed doesn't mean something is broken |
| R-1146 | `makemigrations --decide ID=<zone>` | A column changes between `timestamp` and `timestamptz`; give the zone its stored values were written in, after reading the notice |
| R-1090 | Accepting a missing `plpgsql_check` | Your scratch server can't have the extension, and the function's `proof` lines cover the paths you care about; every other path is unproven |
| R-1091 | `morm_plpgsql_check` template | Your scratch user isn't a superuser, so a superuser makes this template once, and morm clones it |
| R-0861 | `storage = "fillfactor=90"` | A table gets many updates to columns with no index |
| R-0862 | `.returning()` | You need the changed rows back |
| R-0863 | `.all()` | You want every row, and you know the result is small |
| R-0864 | `set_expr` | The new value depends on the current one, such as `stock - 1` |
| R-0865 | `.retry(n)` | You want the transaction to run again after a deadlock, and you build its rows inside the closure. A `move` closure is copied before each attempt but the last, so rows it owns are cloned even when nothing retries, and state kept in a `Cell`, an atomic or a mutex carries over from one attempt to the next |
| R-0866 | `.isolation(...)` | You read rows and write based on them, and nothing may change them in between |
| R-0867 | `.lock_timeout(...)` | A transaction will wait on locks for longer than 5s, such as a large batch |
| R-0868 | `.transaction_timeout(...)` | A transaction will run for longer than 30s, such as a large batch |
| R-1217 | `.statement_timeout(...)` | A statement in this transaction must be stopped if it runs too long, such as one serving a user's request; the pool's own `statement_timeout` is off by default |
| R-1219 | `tx.transaction(..)` | Part of a transaction may fail and the rest must go on, such as an optional insert that can hit a unique key |
| R-0869 | `tx.lock(&ids)` | You will change several rows that other requests also change, such as a money transfer |
| R-0870 | `.lock_ordered()` | You run bulk updates or deletes that can touch the same rows at the same time |
| R-0871 | `.skip_locked()` | Your workers take jobs from a queue and shouldn't wait for each other |
| R-0872 | `tx.advisory_lock(&keys)` | Only one process may do this work at a time, such as a billing run |
| R-0873 | `db.extra_conn()` | You need a write to survive a rollback, such as an audit row, or a query beside an open stream |
| R-0874 | `.update_only(...)` | An upsert must change only certain columns on conflict |
| R-0875 | `db_set` | Postgres always fills a column on insert, and your field's value should be ignored |
| R-0876 | `deferrable` | Rows in one transaction may break a constraint until commit, such as swapping two unique values |
| R-0877 | `#[morm::hooks]` | You write `impl Hooks` for a model |
| R-0878 | `db.tx()` | A hook needs `tx.emit` or another `tx`-only call |
| R-0879 | `.pause_ms(n)` | Batches must leave room for other work, such as replicas catching up |
| R-0880 | `.limit_each(n)` | You load related rows and each parent needs only a few |
| R-0881 | `db.check_schema()` | You want the startup check's answer again later, such as in a readiness probe |
| R-1120 | `check_schema = "off"` | A pool's database isn't meant to hold this binary's models, such as a pool used only for raw SQL on another database; read the notice first |
| R-0882 | `#[col(deprecated)]` | You're removing a column, and old binaries still run |
| R-1109 | `migrate --phase expand`, then `--phase contract` | You deploy without stopping apps, and a migration removes a column or a value, or narrows a column where Postgres would round or cut a write silently |
| R-1112 | `rollback --phase contract`, `rollback --fast` | You roll back a migration that widened a scale, a timestamp precision or a length, so the rollback narrows it where Postgres would round or cut silently: `--phase contract` once every app runs the release built for the narrower shape, `--fast` with apps stopped |
| R-1193 | `rollback --fast` | You roll back with apps stopped and want each step in its one-transaction form, or a rollback is refused because a step's form for live tables can't run, such as adding back a foreign key from a partitioned table on Postgres 15 to 17 |
| R-0884 | `Product::UK.<name>` | An upsert targets an expression unique index, or two partial indexes share columns |
| R-0885 | `db.hold()` | You need `LISTEN`, temp tables, session advisory locks or `SET` |
| R-0886 | `db.pool("replica")` | You run heavy reads, such as reports, that can be slightly out of date |
| R-0887 | `db.pool("jobs")` | You run heavy jobs in the web app's process, and they must not take its connections |
| R-0888 | `db.groups(mask)`, `db.sudo()` | Your callers may see or change different fields |
| R-0889 | `Numeric` | Your values can exceed 28 digits, or be `NaN` or `Infinity` |
| R-1218 | `impl morm::SqlType` | A field or a free parameter has a Rust type morm doesn't map, and you declare the SQL type it's sent as and the column types it carries without loss |
| R-1239 | `-> Sql<'a, impl morm::Params>` | A function builds a query that its caller runs, such as a filter shared by several handlers |
| R-0890 | `q_unchecked`, `sql_unchecked` | You must build SQL at runtime, and you will handle injection safety yourself |
| R-0891 | `recycle_when` | You need your own rule for replacing connections |
| R-0892 | `no_default` | You want a compile error when a required field is missed |
| R-0893 | `--fast` | The table is small, or you're in a maintenance window; for a narrowing Postgres would round or cut silently, only with apps stopped |
| R-0894 | `--accept-data-loss` | You've read the plan, and you accept losing that data |
| R-0895 | `--skip-fingerprint` | Your role can't create a temporary database, and you accept a weaker check |
| R-1073 | `--terminate-blockers` | A cutover keeps giving way, and you'd rather end the transactions in its way than wait; those transactions die and their apps lose the connection |
| R-1074 | `cutover_lock_timeout`, `cutover_attempts`, `cutover_pause` | A cutover gives up on a busy table, or its retries stall your traffic too much |
| R-1257 | `[migrations] pgbouncer_admin_urls` | Your apps reach Postgres through PgBouncer and you want a function a migration couldn't refresh to heal at once, not within `server_lifetime`; list every PgBouncer process, and read the notice first |
| R-1263 | `stale_cooldown` | You want stale-session handling, and the clearing of every connection's statement caches, to react sooner or later than once a minute; it sets the one window for pool-wide repairs, the epoch straight to Postgres and the cool-down behind PgBouncer; `1s` to `10m`, so read the notice first |
| R-1264 | `stale_cooldown_max` | Behind PgBouncer, more than 64 statements can be hitting stale server sessions at once; `1` to `4096` |
| R-1265 | `stale_pending_expiry` | Your transactions without `.retry(n)`, or your own retry loop, run a failed call again later than a minute after it, or a client's bad label should stop making a statement run unnamed sooner; `"off"` turns pending checks off, so read the notice first; at most `10m` |
| R-1266 | `stale_pending_max` | More than 64 statements in one pool can be waiting for a confirmation at once; `0` turns pending checks off, so read the notice first; at most `4096` |
| R-1291 | `servers = "several"`, `servers = "one"` | `"several"`: your pool's one host reaches several Postgres servers morm can't see, such as a PgBouncer database entry listing several hosts, a load balancer or a DNS name with several addresses. `"one"`: a `read_only` pool, or a host list, reaches one server only, such as a single standby, and should follow a restored database's statement generation at once; set it in that pool's own profile. Read the notice first |
| R-1274 | morm's shipped `morm.toml` | You're starting or reviewing your app's `morm.toml` and want every setting in one working file, each set to its default with what it does, its allowed values, its environment variable and when to change it; copy it next to your app unchanged, change only what you need, and read each `WARNING` line before changing that setting |
| R-1279 | `sslmode = "disable"` | Your app reaches a Postgres or PgBouncer that has no TLS over TCP, on this machine or on a network you trust end to end; a Unix socket needs nothing, so read the notice first |
| R-1284 | `host` and `port` written in `morm.toml` | Every deployment of your app reaches Postgres through this one socket or host, and none sets `DATABASE_URL` to another server, such as an app that only ever runs on the database's own machine; otherwise keep the `${MORM_DB_HOST}` and `${MORM_DB_PORT}` placeholders and set the variables, so read the notice first |
| R-1100 | `--decide ID=OPT` on `migrate`, `rollback` and `rehearse` | A run stopped with exit code `3` on something only the live database shows, such as an unmanaged function, and you've read what it names; the answer covers only that migration, its current version and that direction |

**R-1267** The Extra calls table has no `stale_first_failure_max` line: the setting is gone, because one epoch per pool decides which connections a stale-session failure may replace. Owner decision MA.

- **R-0896** Models: bases, every `#[model]` and `#[col]` option in tables.
- **R-0897** `get`, `insert`, `update`, `delete`, lists, `filter_cols`, related rows, pagination, batches, lost updates, raw SQL with `db.sql()`, transactions, and which of `Decimal`, `Numeric` or `bigint` to use.
- **R-0898** Views, including public input and output with `fields`, `input` and `secret`, groups, validation.
- **R-0899** Hooks, with a table of what each receives and this line: "update and delete hooks never see a row unless you fetch it." Then `after_commit` versus the outbox.
- **R-0900** JSON output and schemas.
- **R-0901** Pool and `morm.toml`: every setting, sizing, and the rule for long-running work: "use `db` for everything, including jobs and crons, and use `db.hold()` only when you need session state." It states plainly that service jobs, crons and background workers running as their own process must not spawn a pool with `min` above 1, and shows `connect_as`, `MORM_POOL` and `MORM_POOL_MIN`. It includes the full environment variable table. It also shows the jobs table, the `db.hold()` lifecycle, and when a websocket needs a listener: "release when you're done, and rely on Drop as the safety net, never as the plan."
- **R-0902** Migrations: workflow, every command in one table, safety rules, production being forward only with `revert`, running as a deploy step, triggers and functions.
- **R-0903** Security: TLS settings, encrypting disks and backups (outside morm's job, but expected in production), and password hashing with `clean`.

**R-1210** The README shows this notice loudly, beside the `morm.toml` settings:

> **morm's sessions always run in UTC.** Every connection starts with `TimeZone = 'UTC'`, whatever the server's or the role's zone, through PgBouncer in transaction mode too, and no setting changes it. Postgres converts between `timestamp` and `timestamptz`, formats a time and truncates one to a day in the session's zone, so if the zone varied by host or by role, the same query would give different rows on different machines, and raw SQL would disagree with what morm writes for a field. In UTC there is one answer everywhere. Store instants in `timestamptz`. When code needs a user's local day or wall time, pass the zone in the SQL, as in `date_trunc('day', {Order::F.at}, ${zone: String})` or `{Order::F.at} AT TIME ZONE ${zone: String}`. PgBouncer 1.20 and later keeps each client's `TimeZone`, so the role's zone doesn't matter there. A pooler that drops the parameter, such as PgBouncer with `TimeZone` in `ignore_startup_parameters`, leaves the session in the role's zone: let it pass `TimeZone`, or set the role, `ALTER ROLE app SET timezone = 'UTC'`. If the session's zone is anything but `UTC` or one of its fixed aliases, such as `Etc/UTC`, `GMT` or `UTC0`, the pool refuses to start, with an error naming the zone the session reported, and a `timezone` key in `morm.toml` is refused too, because nothing can change the zone.
>
> **What you give up.** There's no session-local zone. In morm's sessions `current_date`, `now()::date`, `localtimestamp` and `date_trunc('day', now())` give the UTC day and time, and a `timestamptz` turned into text, as `fetch_raw` or a `::text` cast returns it, reads with `+00`. A column default or view that leans on the session's zone, such as `DEFAULT current_date`, works in UTC for rows morm writes and in the role's zone for other clients, such as `psql`, so write the zone into it, as in `DEFAULT (now() AT TIME ZONE 'Europe/Berlin')::date`.

**R-1276** The README shows this notice loudly, beside the `morm.toml` settings:

> **A key morm doesn't know stops your app at startup.** morm refuses any key it doesn't read, in any table of `morm.toml`, and any table it doesn't read: `Db::connect`, `morm-admin` and `morm-migrate` stop with `Error::Config`, naming the key and its table, and the setting it was probably meant to be when one is close. That's so a misspelt key, such as `stale_cooldwn`, or a key in the wrong table, such as `wait_timeout` under `[database]`, can't seem to work while morm uses the default.
>
> **What you give up.** `morm.toml` holds only morm's settings: keep notes in comments, and other tools' settings in their own files. A key copied from another tool or an earlier draft, such as `timezone` or `stale_first_failure_max`, is refused too, with a message saying why. Environment variables aren't checked, because the `${VAR}` names your file interpolates can start with `MORM_`.
>
> **How to fix it.** Find the key in the `morm.toml` morm ships, linked here, which lists every setting under its table, set to its default, with its allowed values and environment variable, and correct its spelling or move it to its table; remove it if morm has no such setting.

**R-1283** The README shows this notice loudly, beside the `morm.toml` settings and `[database]`'s fields:

> **A `[database]` value written in `morm.toml` overrides `DATABASE_URL`.** The fields of `[database]`, `host`, `port`, `name`, `user`, `password`, `sslmode` and every other part a URL can carry, override the matching parts of its URL, so a value written in the file wins over that part of the `DATABASE_URL` a deployment sets. The common case is `host` and `port`: the `host = "/run/postgresql"` that `morm-admin init` writes when it finds Postgres's socket somewhere other than `/var/run/postgresql`, or the `port` it writes for a socket on another port, wins over the URL's host and port, so an app deployed with `DATABASE_URL` naming a managed database connects to the local socket instead: silently, if that server runs a Postgres there, or with an error naming a socket path you never set. A `name`, `user` or `password` written for local work is used in every deployment too, and a written `sslmode` replaces the URL's. morm warns at startup whenever a value written in `[database]`, or in `[database.migration]`, overrides a different one in its URL, naming the field and both values, never a password, and `init` puts a `# WARNING:` line above each such line it writes. The `morm.toml` morm ships writes these fields as `${VAR}` placeholders, so it never overrides the URL.
>
> **When it's right.** Every deployment of the app uses this same value, such as this same socket or host for an app that only ever runs on the database's own machine, and none sets `DATABASE_URL` to another value for that part.
>
> **What you give up.** `DATABASE_URL` alone no longer moves the app: a deployment that sets only the URL keeps each value the file writes, its host and port, database, user or `sslmode`, with the startup warning as the only sign. A written `sslmode` weaker than the URL's, such as `sslmode = "disable"` against a URL with `?sslmode=require` or `verify-full`, drops the TLS the URL asked for, so queries, results, the parameters you bind and the password can cross the network unencrypted, as the notice on `sslmode`, "Over TCP morm requires TLS by default", says.
>
> **How to proceed.** Before deploying anywhere else, put each written field's placeholder back as the shipped `morm.toml` has it, naming its own variable, `MORM_DB_` and the field's name in capitals: `host = "${MORM_DB_HOST}"`, `port = "${MORM_DB_PORT}"`, `user = "${MORM_DB_USER}"`, `sslmode = "${MORM_DB_SSLMODE}"` and so on, and in `[database.migration]` `${MORM_MIGRATION_USER}` and `${MORM_MIGRATION_PASSWORD}`; then set those variables on this machine, as the `.env.example` `init` writes does for `MORM_DB_HOST` and `MORM_DB_PORT`. Or keep the lines and set each field's variable in each deployment, which overrides the file.

**R-1278** The README shows this notice loudly, beside the TLS settings and `sslmode`:

> **Over TCP morm requires TLS by default, so a server without it needs `sslmode = "disable"`.** `sslmode` defaults to `require`: a TCP connection is encrypted, and a Postgres or PgBouncer that doesn't offer TLS is refused, with an error naming this notice. Without the `tls` feature, your app stops at startup when a TCP host would need TLS. `morm-admin` always carries TLS, in every build and in the release binaries, and so does `morm-migrate`, used on its own as a library too, and the `morm-mgr` package `morm-admin init` creates turns `tls` on for its `morm`, so a migration's data hooks have it too: none of them stops for that. Your app is different: `morm-mgr` is a member of your app's Cargo workspace, and Cargo unifies features across the packages one build selects, so a build that includes `morm-mgr`, `cargo build --workspace` or a plain `cargo build` at a virtual workspace's root, gives your app's own `morm` `tls` too, while a build of the app alone, `cargo build -p <app>`, `cargo install` or a plain `cargo build` in your app's own directory, gives it only the features its own `Cargo.toml` turns on. So an app without `tls` that reaches its database over TCP can start in CI or dev and stop at startup in a deploy build, with an `Error::Config` naming `sslmode` and the `tls` feature. A Unix socket never uses TLS, whatever `sslmode` says, so a socket connection, morm's default `host`, works unchanged, with no `tls` feature and nothing set.
>
> **When `disable` or `prefer` is right.** A Postgres or PgBouncer on the same machine reached over TCP, such as `127.0.0.1` or a container's published port, or one on a private network you trust end to end. PgBouncer offers its clients TLS only when its `client_tls_sslmode` is set, so a PgBouncer reached over TCP without it needs `disable` too. Set it in `morm.toml`, as `MORM_DB_SSLMODE=disable`, or as `?sslmode=disable` in the URL, for that pool only.
>
> **What you give up.** With `disable`, and with `prefer` against a server without TLS or with the `tls` feature left out, queries, results and the parameters you bind cross the network unencrypted, and so does the password when the server asks for it in clear text; anyone on the path can read or change them. `prefer` falls back to no TLS whenever the server, or anyone on the path pretending to be it, says it has none. `require` encrypts but doesn't check who answered; `verify-full` does, with `sslrootcert`.
>
> **How to proceed.** On the same machine, connect through the Unix socket instead. Otherwise turn TLS on in Postgres, `ssl = on` with a certificate, and keep the default, or use `verify-full`, and enable morm's `tls` feature, which is off unless you turn it on, in your `Cargo.toml`: `morm = { version = "0.1", features = ["tls"] }`; without it morm stops at startup with an error naming `sslmode` and the feature. `morm-admin` and `morm-migrate` need nothing: every build of them carries TLS. Nor does `morm-mgr`: the `morm` dependency `init` writes for it has `features = ["tls"]`, so keep that line, even when your app leaves `tls` off. Don't count on a workspace build for your app's TLS: if it reaches Postgres over TCP, turn `tls` on in its own `morm` dependency, as above, and check what a deploy build gets with `cargo tree -p <app> -e features`, which shows `morm`'s `tls` only when your app turns it on, or test the binary `cargo build -p <app>` makes, the one you deploy. Set `sslmode = "disable"` only for a server you reach over a network you trust. Every connection morm opens gets the default: your pools, `[database.migration]`, `scratch_url`, each `pgbouncer_admin_urls` entry and `morm-admin`'s own. A connection given a URL of its own, such as `scratch_url` or an admin URL, takes `sslmode` from that URL, as `?sslmode=disable`.

**R-1237** The README shows this notice loudly, beside `pooler = "transaction"`:

> **Behind PgBouncer, morm needs PgBouncer 1.20 or later.** morm sends two settings when it connects: `application_name`, so `pg_stat_activity` shows your binary's name, and `TimeZone = 'UTC'` in the `options` startup parameter. PgBouncer passes both and keeps them per client, but only 1.20 and later accept `options`. An older PgBouncer refuses every connection with `unsupported startup parameter: options`, and morm stops at startup with `Error::Config` saying so. Upgrade PgBouncer, or, if you can't, add `options` to its `ignore_startup_parameters` and set the role's zone, `ALTER ROLE app SET timezone = 'UTC'`, which morm checks when the pool starts. Everything else morm would set at startup, such as `lock_timeout` and `search_path`, goes on the role. Prepared statements need 1.21 or later with `max_prepared_statements` set; on 1.20 set `statement_cache = 0` and `shape_cache = 0`.

**R-1253** The README shows this notice loudly, beside `pooler = "transaction"`, and it covers both modes:

> **A schema change made outside morm can fail calls inside transactions until morm repairs it, straight to Postgres and behind PgBouncer.** A change morm didn't make, such as an `ALTER` run by hand, can leave a cached statement stale: it fails every time until it's prepared again. Behind PgBouncer it's worse, because PgBouncer shares a prepared statement between clients by its text.
>
> - Outside a transaction a stale statement never reaches you: morm runs the call once more on a fresh statement, unnamed behind PgBouncer, and returns that answer; and if that run meets a function compiled before the change, it runs the call again as it does for any such function. The exception is a kept type renamed by hand without the reset the next notice gives, which that notice says loudly.
> - Inside one you get `Error::SchemaChanged`, once per connection straight to Postgres, or about once per `stale_pending_expiry`, 60 seconds by default, per process behind PgBouncer, plus the transactions that run the statement before morm has rolled back the first, checked the schema's state and marked the statement pending, and there on every transaction's first attempt that runs the statement with pending checks off, until the next repair, which a column change asks for itself, as the notice on the stale-session settings says. `.retry(n)` hides it: once an attempt gets `Error::SchemaChanged`, every later attempt of that transaction runs all its statements unnamed, so it meets no stale statement, however many it runs and whatever changes while it retries. What that costs: Postgres parses and plans each statement of those attempts, as it does a statement morm doesn't cache, and only on retries after a `SchemaChanged`; a transaction's first attempt, and every call outside one, runs on cached statements as before.
> - **morm runs again every cached statement that fails with a bad enum value, SQLSTATE `22P02` from Postgres's `enum_in`, because from that error alone it can't tell a stale statement from a bad label.** It reads no message text for it, so it works the same in every language and whatever your types are named: a stale statement a type swap made by hand leaves, one that keeps the old type without renaming its labels, is repaired as any other, even when its message names your current enum, as when the swap exchanged two enums' names, or kept a domain or a composite over your enum under another name and made it again over another. **What you give up:** a label your code sends that the enum doesn't have, to any cached statement, a single `$1::st` cast's included, and bad text in a column a cached statement converts, by its own SQL or in a function it calls, such as `c::st` or `SELECT f(c)`, cost what a stale statement's repair costs: outside a transaction one more run, which returns its `22P02`; inside one an `Error::SchemaChanged` before its own `22P02`, so with no `.retry(n)` you get `Error::SchemaChanged` in place of the `22P02`, about once per `stale_pending_expiry`, 60 seconds by default, per statement, once more after each repair morm makes for any statement, more often with a shorter `stale_pending_expiry`, and at every such call with pending checks off, as the notice on the stale-session settings says; with `.retry(n)` the next attempt returns the `22P02`; and with pending checks on, that statement then runs unnamed, parsed and planned at every run, for up to `stale_pending_expiry`. A `PgEnum` sends such a label only while the database lacks one your binary has; a `String` bound as an enum in raw SQL can send one at any time. **When it's right:** always, because it's what keeps every stale statement from reaching you; there's no setting for it. **How to proceed:** check a label against the enum before you send it, or give the transaction `.retry(1)`, so you get the `22P02` itself.
> - **Inside `tx.transaction(..)`, a savepoint, `Error::SchemaChanged` fails the whole transaction,** as the notice on savepoints says, so `.retry(n)` runs the whole closure again. On a `db.hold()` connection inside a transaction you opened yourself, a stale statement's own error reaches you instead, as the notice beside `db.hold()` says.
> - **Each stale thing a transaction meets costs it one attempt.** Its stale statements cost one between them; straight to Postgres a stale session, such as a plpgsql function compiled before the change, costs one, because the next attempt runs on a newly opened connection; and a deadlock or a serialization failure costs its own, as always. So straight to Postgres `.retry(1)` hides a stale statement or a stale session, and **`.retry(2)` hides a stale statement and a stale session together**. Behind PgBouncer `.retry(1)` hides a stale statement, and a stale session heals only when PgBouncer replaces the server connection, as the notice on stale functions behind PgBouncer says.
> - morm clears every connection's statement caches, or behind PgBouncer moves every process's statements to fresh text, at most once per `stale_cooldown`, 60 seconds by default, per pool, plus once per migration the pool sees in between.
> - Behind PgBouncer, a statement run only inside transactions, with no `.retry(n)` and different values each time, fails about once per `stale_pending_expiry`, plus the transactions that run it before morm marks it pending, or at every such transaction with pending checks off, until morm's next repair, which a column change asks for itself, so a column change heals within `stale_cooldown`, or until it runs outside a transaction, PgBouncer gets `RECONNECT`, or its `server_lifetime` passes.
>
> **Three cases give a wrong answer with no error,** because Postgres itself raises none:
>
> - **A transaction open across a schema change,** morm's or anyone's: its statements that take no new lock see the catalog as it was before the change.
> - **A type swap made outside morm that keeps the old type without renaming its labels,** or renames them without the reset the next notice gives: a cached statement, or a plpgsql function compiled before the swap, that compares or converts a label both types share answers by the old type's order. For a statement that ends when it's prepared again, which morm does on every connection within `stale_cooldown` of the first stale error it confirms after the swap, or when its own stale error is repaired, or when its connection is replaced; for a function, when its session ends, which straight to Postgres is when morm replaces the connection and behind PgBouncer is `RECONNECT` or `server_lifetime`. If nothing in the pool ever errors, it lasts until the connection, or the server session, is replaced. While morm keeps such a statement pending, straight to Postgres and behind PgBouncer alike, its runs are unnamed and right, but between those times, and always with pending checks off, the old order can come back until one of those ends it.
> - **A value that is itself a retired label,** `_morm_retired_<random>_<label>`, converted by a plpgsql function compiled before the cutover that renamed that type's labels: the function takes it, where a new session refuses it, until its session ends. A client can't guess the random part, so only text copied out of the database, from the retired column's rows or from `pg_enum`, can be one. **Don't copy a retired column's values, or labels read from `pg_enum`, into text your functions convert,** and refuse text starting `_morm_` before it reaches one.
>
> morm's own migrations leave only the first and the third: they re-plan every cached statement and rename a kept type's labels, so stale code fails loudly instead. Run schema changes through morm, and use `.retry(n)`.

**R-1294** The README shows this notice loudly, beside the notice on schema changes made outside morm, R-1253's:

> **A type swap made outside morm that keeps the old type without renaming its labels leaves functions failing until each session ends.** Say you swap an enum by hand: `ALTER TYPE st RENAME TO st_old`, then `CREATE TYPE st AS ENUM (...)` with a new label. A plpgsql function compiled before the swap, such as one with a `DECLARE v st` variable, still holds the old type in every session that called it. Given a label only the new type has, it fails with SQLSTATE `22P02`, `invalid input value for enum st_old`, at every call that reaches that session, inside a transaction or not, while a new session answers. morm can't tell that error from a bad label your code sent without opening a new session, so it repairs nothing for it and returns it as it is, as `Error::Postgres`, from a statement morm caches after the one more run, or inside a transaction the `Error::SchemaChanged`, that the notice above gives every cached statement's bad enum value: straight to Postgres until the connection is replaced for some other reason, behind PgBouncer until `RECONNECT` or `server_lifetime`, and on a `db.hold()` connection until you release it. A label both types share gives no error and runs on the old type's order, as the notice above says.
>
> **When it's right:** a swap that has to keep the old type's labels as they are, such as one with a table column still on the old type. **What you give up:** every call of such a function with a new label fails until its session ends, and morm ends none of those sessions for you. **How to proceed,** one of two ways:
>
> - **End the sessions after the swap,** which works whatever is still on the kept type: restart your app's processes, send `RECONNECT` to each PgBouncer's admin console, and release any `db.hold()` connection that fails this way.
> - **Rename the kept type and its labels as morm's cutover does, with its reset, only once no table column, default, constraint, view or function you still use is on the kept type.** In one transaction: `ALTER TYPE st_old RENAME TO _morm_retired_byhand_st`; `ALTER TYPE _morm_retired_byhand_st RENAME VALUE 'a' TO '_morm_retired_7c1e9a04b52fd386_a'`, with 16 random hex digits of your own in place of these, such as `SELECT substr(md5(gen_random_uuid()::text), 1, 16)` gives, so text a client sends can't be one of the renamed labels, which the function would take with no error, and the same for every other label, cutting one over 32 bytes short yourself, each to a different label, because Postgres refuses a label over 63 bytes; then the reset, `CREATE OPERATOR public.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq)` and `DROP OPERATOR public.### (int4, int4)`, in any schema you can create in, which marks every cached plan in every session invalid. Any type name starting `_morm_retired_` works, so use a word no migration of yours has, as `byhand` here: a later cutover names its retired type `_morm_retired_<migration>_<type>` and fails if that name is taken. The function's error then names `_morm_retired_`, which morm knows as a stale session and cures, straight to Postgres by running the call on a newly opened connection and behind PgBouncer as the notice on stale functions behind PgBouncer says. `import` and `verify` then leave the type out, and `check_schema` mentions its labels in a warning.
>
> **If something is still on the kept type, don't rename it.** A column's rows then read `_morm_retired_7c1e9a04b52fd386_a`, which no `PgEnum` label can be, so reading one through a model fails with `Error::UnknownEnumValue`; a query or a write using an old label gets `22P02` naming `_morm_retired_byhand_st`, from new sessions too, which morm takes for a stale session: straight to Postgres at up to `max` replaced connections in each of morm's `stale_cooldown` periods for stale sessions, apart from, in a pool that reaches several servers, one for each connection open on a server when its `<n>` is written there, by a migration, a lowering or a comment set by hand, even to the same value, and the transaction-id spares that notice states, as the notice beside `read_only` says, so up to twice that in any span of `stale_cooldown`, and `max` more per migration the pool sees from `stale_cooldown` before that span to its end; behind PgBouncer one more run outside a transaction, on a connection checked out again, and inside one `Error::SchemaChanged` in place of the `22P02` about once per `stale_cooldown` per statement and pool, and once more after each pool-wide repair, migration the pool sees or push-out, as the notice on stale functions behind PgBouncer says, for as long as such queries run; and SQL that names `st_old` stops parsing. morm's own cutover is safe because it retires the column along with the type. **And don't rename without the reset, which silences morm's repair of a cached statement.** Plans already made keep the old type's values, so a function or a cached statement that holds a constant label answers with `_morm_retired_7c1e9a04b52fd386_a` and no error. And a cached statement that converts a value to the enum, one your code binds or text its own SQL converts, stays on the kept type and fails with `22P02` naming `_morm_retired_byhand_st`, at every value, which morm takes for a stale function's error and not for a stale statement it could prepare again. Straight to Postgres that error reaches you, as it is, on each connection opened since morm's current `stale_cooldown` period for stale sessions began, in a pool that reaches several servers one whose server morm finds unchanged since it opened, as the rename alone leaves it, as the notice beside `read_only` says, inside a transaction or not and under `.retry(n)` too, for up to `stale_cooldown`, 60 seconds by default, after the rename, or, on a standby in such a pool, after that standby's replay of it, or after Postgres last refused a connection; **behind PgBouncer it comes back again and again:** each time the statement fails inside a transaction, its error then reaches calls of it as it is, inside a transaction or not, for up to `stale_cooldown`, less when other statements push it out of morm's cool-down, which holds `stale_cooldown_max` of them, until `RECONNECT`, `server_lifetime`, the next time morm moves that pool's statements to fresh text for another reason, or your next migration. It's never right to leave the reset out. If you did, run it now, in a transaction of its own: every session then plans again, so the cached statements answer and the wrong labels stop, behind PgBouncer too.
>
> Better still, make the swap a morm migration, whose cutover does all of this for you.

**R-1258** The README shows this notice loudly, beside `pooler = "transaction"`:

> **Behind PgBouncer, a stale function heals at the next server reconnect.** A plpgsql function compiled before a migration that morm couldn't refresh, one your migrating role doesn't own, stays stale in each PgBouncer server session that called it, because PgBouncer hands a new client the same server session. It heals when PgBouncer replaces that server connection. Without anything set, that's within PgBouncer's `server_lifetime`, an hour by default: lower it, such as `server_lifetime = 300`, if an hour of failures is too long.
>
> **To heal it at once,** list every PgBouncer process's admin console in `[migrations] pgbouncer_admin_urls`, or `MORM_PGBOUNCER_ADMIN_URLS`, and `migrate`, `rollback` and `purge` send each one `RECONNECT` after every migration, and when a run stops partway after one of its steps has committed. Each URL must name the `pgbouncer` database, or morm stops with `Error::Config`. Each URL gets `sslmode`'s default, `require`, as every connection morm opens does, and PgBouncer offers its clients TLS only when its `client_tls_sslmode` is set, so a TCP URL to a PgBouncer without it fails its send, with an error naming the notice on `sslmode`: give PgBouncer client TLS, or add `?sslmode=disable` to that URL if you reach it over a network you trust; a Unix-socket URL needs neither. Nothing in flight is interrupted: each server connection closes once its transaction ends. `RECONNECT` also clears the prepared statements a schema change left stale in PgBouncer's server sessions, because every server connection is replaced.
>
> **What it costs.** The URLs carry an admin login, so give PgBouncer a user that's in `admin_users` and nothing else, and pass its password through `${MORM_PGBOUNCER_ADMIN_PASSWORD}` or a secret, never in `morm.toml` itself. List every PgBouncer process: one left out keeps its stale sessions until `server_lifetime`. With `so_reuseport`, several processes share one address and a connection reaches only one of them, so morm must reach each process through its own Unix socket, which works only from the PgBouncer's own host: run `migrate` there, with each process's socket listed. Any TCP URL to such a PgBouncer is reported as a failed send on every migration, because morm can't tell which process it reached. From another host, such as a deploy runner, leave such a PgBouncer out and let `server_lifetime` heal it, or run `RECONNECT` on each process yourself. A hosted pooler with no admin console, such as a cloud provider's proxy, can't be told to reconnect, so it heals only by its own connection lifetime. After each migration every server connection on each listed PgBouncer is replaced as it's released, so expect a burst of new server connections to Postgres, as many as the PgBouncers' pools hold. If a `RECONNECT` fails, `migrate` reports which PgBouncer and exits with code `1`, with the migration still applied: run `RECONNECT` on that PgBouncer's console yourself, because running `migrate` again applies nothing and sends nothing.
>
> **After lowering morm's statement generation while PgBouncer's server connections stay up, send `RECONNECT`.** The generation, `<n>`, is the number in the `_morm` schema's comment, and morm's statement text behind PgBouncer starts with `/* morm g<n> */`. Restoring a dump into the live database, which puts back an older comment, or setting the comment lower by hand, lowers it without ending PgBouncer's server connections, so they can still hold statements prepared under an older `g<n>` text before a later schema change. A running pool that sees the lower `<n>` adds a fresh salt to its text, so it never meets them, but a process started after the lowering reads the lower `<n>` and uses that `g<n>` text unsalted, and can meet those statements: one more `Error::SchemaChanged` inside a transaction, or, after a type swap made outside morm that kept the old type, a wrong answer with no error until its first salt. `RECONNECT` on each PgBouncer's admin console replaces every server connection as it's released, so no such statement survives. It's right after any lowering that leaves the server connections up; a restore that recreates the database, a point-in-time restore and a failover end them anyway. What you give up: a burst of new server connections, as after a migration with `pgbouncer_admin_urls` listed. How to proceed: run `RECONNECT` on every PgBouncer process yourself, or run any migration with `pgbouncer_admin_urls` listed, before starting new processes; until then start no new app processes, or accept the cases above.
>
> **Meanwhile, behind PgBouncer,** a call whose function hits a retired enum label, or another error from code compiled in the server session before a migration, `type of parameter ... does not match` or `cache lookup failed for type`, runs once more outside a transaction, on a connection morm checks out again, another one when one is idle, and inside one returns `Error::SchemaChanged`, because morm can't reach the stale server session; after that its error returns at once for up to `stale_cooldown`, 60 seconds by default, ending sooner at morm's next pool-wide repair or a migration it sees, or when other statements push it out of morm's cool-down, which holds `stale_cooldown_max` of them, 64 by default, after which the next such call inside a transaction returns `Error::SchemaChanged` again, and one outside a transaction runs once more again. That second run gives the call's own connection back first, so it never waits for one while holding one, and it can wait in the pool's queue a second time, up to `wait_timeout`; if it gets none, you get the first error. For a stale function morm never clears its statement caches or adds a salt, because new statement text runs in the same server session and calls the same compiled function; it heals when PgBouncer replaces that connection.

**R-1268** The README shows this notice loudly, beside the pool settings:

> **The stale-session settings change how fast stale state heals and what it costs, and two of them can turn a check off.** `stale_cooldown`, `stale_cooldown_max`, `stale_pending_expiry` and `stale_pending_max` default to 60 seconds and 64 entries, the values morm's rules were designed and tested with. Each holds per pool. What a longer and a shorter value cost:
>
> - **`stale_cooldown`,** `1s` to `10m`, the one window for pool-wide repairs: morm clears every connection's statement caches, moves its statements to fresh text behind PgBouncer, or, straight to Postgres, replaces every connection, at most once per window, plus once per migration the pool sees in between. Longer: fewer clears and replacements when clients cause stale errors on purpose; but straight to Postgres a connection opened just before a change can return its stale error that long, a refused connection pauses replacements up to that long, and behind PgBouncer a statement hitting a stale server session returns its error at once for up to that long, until morm's next pool-wide repair, a migration it sees or a push-out by `stale_cooldown_max` ends that sooner, after which its next failure inside a transaction returns `Error::SchemaChanged` again. Shorter: more pool-wide repairs, one per window, each a cache clear or, straight to Postgres, a replacement of every connection, and, straight to Postgres, up to the pool's `max` more replacements in each `stale_cooldown` period for stale sessions, because a period's replacements come at each connection's next failure, so up to four times `max` in any span of its length, plus a round of each per migration the pool sees from one window before that span to its end, and in a pool that reaches several servers one more for each connection open on a server when its `<n>` is written there, by a migration's replay, a lowering or a comment set by hand, even to the same value, and the transaction-id spares that notice states, as the notice beside `read_only` says, and behind PgBouncer that `Error::SchemaChanged` about once per window per statement. A migration counts in these bounds when the pool first sees it, at a read of morm's statement generation that finds it moved, which can be long after it ran, because morm reads it only when the pool starts and after a stale error.
> - **`stale_pending_expiry`,** up to `10m`, how long morm keeps a statement pending after a stale error inside a transaction. Longer: a client's bad label makes that statement run unnamed, straight to Postgres and behind PgBouncer alike, for every caller that long. Shorter: a statement run only in transactions with no `.retry(n)` fails with `Error::SchemaChanged` more often after a change made by hand, more so below `stale_cooldown`, where a pending check can end before the repair it asked for, and a bad enum value a cached statement meets inside a transaction, a label your code sends or text a column holds, gets `Error::SchemaChanged` in place of its `22P02` more often, about once per `stale_pending_expiry` per statement, and at every such call with pending checks off, below; `.retry(n)` hides it either way, because its later attempts run every statement unnamed.
> - **`stale_cooldown_max` and `stale_pending_max`,** at most `4096`. Each entry is a few bytes, keyed by statement text, so client values add none, and the ceilings hold morm to about 200 KB per pool. A value smaller than the number of statements pending, or hitting a stale server session, at once makes them push each other out: a statement pushed out costs a transaction with no `.retry(n)` one more `Error::SchemaChanged`, or behind PgBouncer one more run on a connection checked out again, never a new connection. `stale_cooldown_max` matters only behind PgBouncer.
>
> **What's refused.** `stale_cooldown` under one second, `"0s"`, `0` or `"off"`; `stale_cooldown_max` at `0`; any duration above `10m`; any count above `4096`; and a duration written as a bare number, `stale_pending_expiry = 0` and `"0"` among them, stop the pool at start with `Error::Config`, naming the key and the limit. So does `stale_first_failure_max`, a setting morm no longer has.
>
> **What `"off"` turns off.** `stale_pending_expiry = "off"` or `"0s"`, and `stale_pending_max = 0`, turn pending checks off. **The largest cost:** every bad enum value a cached statement meets inside a transaction, a label your code sends that the enum doesn't have or bad text a column holds that it converts, then returns `Error::SchemaChanged` in place of its `22P02`, at every call, straight to Postgres and behind PgBouncer, as the notice on schema changes made outside morm says; `.retry(1)` gets the `22P02`, because its next attempt runs the statement unnamed. Straight to Postgres a statement a change made by hand left stale still heals, as each connection's copy fails once. And a statement under a `search_path` set per transaction, over tables of different shapes, fails inside a transaction about every time the path switches, straight to Postgres and behind PgBouncer, against about once per `stale_pending_expiry` with them on, as the notice beside `tx.set_local` says; `.retry(1)` hides it. Behind PgBouncer a statement a change made by hand left stale, run inside transactions, returns `Error::SchemaChanged` on every transaction's first attempt, until morm's next repair, which a column change asks for itself, so a column change heals within `stale_cooldown`, or until a call outside a transaction repairs it, PgBouncer gets `RECONNECT`, or its `server_lifetime` passes, though `.retry(n)` still hides it, because its later attempts run the statement unnamed, and while an old type is kept, a value both types share can run on the old type's order meanwhile, with no error. Leave them on unless you've read that and accept it.

## Test obligations

None beyond one tagged test per requirement.
