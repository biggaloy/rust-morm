# Step 15: Reads

- **Phase:** Runtime
- **Depends on:** 14, 07
- **Can run beside:** 08, 09, 29, 30, 31, 32, 33, 34, 35
- **Crates:** `morm`, `morm-macros`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 6. Borrowed `ProductRef<'r>`: pass
- `../proofs.md` › 9. `morm::Param` with `query_typed`: pass with a carrier and a cast for every parameter (DH2)

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Every way of reading, and the shared `by`/`any` builder.

## Deliverables

- `get` forms, `select`, `filter`, `filter_cols`, every list and single-result call, `order_by_allowed`, `.custom_plan()`, `.tag()` on queries, replicas through `db.pool`

## End-to-end check

A test app reads the same rows through every call and gets identical data, and each compile-time rule fails under `trybuild`.

## Out of scope

- `db.sql`, `load_related`, `keyset` (step 16)
- `fetch_json` formats (step 23)
- Groups on a handle (step 26)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Crates and tools / Configuration: `morm.toml`

**R-0116** **Read replicas** work through a named pool, opened once and kept: `let replica = db.pool("replica").await?;`, then `replica.select::<Order>()...`. You choose which queries go there. A replica can lag behind the primary, so a read straight after a write belongs on `db`.

### Models / Type inference

- **R-0206** **`citext`** works on a `String` field with `sql = "citext"` and `extensions = "citext"`.
- **R-1309** **Decoding follows the column's real type.** When a statement is prepared, morm reads each result column's type from the row description Postgres returns, chooses each field's decoder from it once, and keeps that choice with the statement in its cache entry. An unnamed run, which has no cache entry, chooses once from its own statement's description, and behind a pooler from its own result's, as a cached run there does when its columns aren't the prepared ones (R-1317). The internal query entry point then reads all of that statement's rows through `from_row` when every column has the type the binary was built against, so that path is unchanged, and through `from_row_as` with the statement's choice otherwise, deciding once before the first row and never per row. A re-prepare after a migration, on `0A000`, chooses again, so a statement cached before a cutover picks the new column type's decoder. This step builds it for every model read through the internal query entry point, with what the entry point and `RowSink` need to carry the choice (owner decision, 2026-12-25, the statements step's questions, Q1).
- **R-1314** **Behind a pooler with the caches off, a column of a type that isn't built in is read from its text.** With `pooler = "transaction"` and both `statement_cache` and `shape_cache` at `0`, as behind a PgBouncer that keeps no prepared statements, such as 1.20.1, every statement runs unnamed, and tokio-postgres would look a result column's type that isn't built in up through a named statement of its own, prepared once per client, which another server session doesn't have, so the call could fail with `26000`. So in that mode every select list morm writes, for model reads and for the rows a write returns, casts each column whose type isn't built in, an enum, a composite, a domain over a type that isn't built in, `citext` or another extension's type, to `text`, as `(<column>)::text`, and the field reads it through its type's text decoder, an enum's label, a composite's or a domain's text form, so no type lookup happens. Built-in columns read as before, and with the caches on or straight to Postgres the select list is the same text it already writes, no cast added. A hand-written `SqlType` for an extension's type with no text form, whose `READ_AS` is empty, isn't cast, so behind such a pooler every read of a model with such a field, `.count()`, `.exists()` and `.filter_cols(..)` included, is refused with `Error::Config` naming the type, before anything is sent, as a loud README notice explains; straight to Postgres or with the caches on, an unnamed run is described first, so its type is looked up before the run, never mid-result. A column whose real type isn't the model's returns `Error::SchemaMismatch` naming it there, and the connection closes (owner decisions, 2026-12-25, the statements step's part 3 question, Q9, and 2026-12-27, step 15's questions, Q3, and step 15's review 2 choices, S15-14 (a)).
- **R-1317** **Behind a pooler, every run of a cached statement is read by its own result's columns.** A pooler that keeps prepared statements prepares a text afresh on each new server session, where nothing is stale, so after a schema change Postgres returns no `0A000` and the columns the connection first prepared can be wrong: a `double precision` column changed to `bigint` read as 3.5e-323. So each cached run there describes its own result in the same round trip, for 7 bytes more sent: on their way to the server, inside TLS too, morm turns the messages of a `query_typed` into a bind, a describe and an execute of the prepared statement. Each value is written by the type the statement was prepared with, as the server reads it, whatever the call's Rust types are, or refused before anything is sent, a wrong number of values too. The result's columns, their names and types, are compared with the prepared ones once, before the first row. When they're the same the statement's choice of decoders holds, so a cached run still chooses nothing; when they aren't, the run is read by its own (R-1309) and the statement leaves the cache. A run that isn't cached is read by its own result too, a type changed since its describe included. **A result with a type the connection has never met is kept aside,** up to 16 MB, while the driver looks the type up, then read, so the statement runs once. When it's larger, the call returns `Error::SchemaChanged`, once on each connection, so a call made again can get it again on another; and when the type is gone by then, that call does. Outside a transaction a write may have taken effect each time, which the error's text and the README say loudly, with the memory a result kept aside takes. **`FETCH` and SQL `EXECUTE` are never cached,** whichever cache the caller names, straight to Postgres too, because their columns change with no error from it. A prepare that fails because a type was dropped before the driver looked it up has run nothing, so it's made again, up to three times. A composite keeps its type number when an attribute changes type, and the driver its old list of attributes, in every mode, so a `FromSql` written by hand for one must check the type numbers in the value, as the README says; morm's own are read as text. Runs that overlap each get their own columns, and a message morm doesn't expect closes the connection (owner decision, 2027-01-02, S15-36: A (a), B (a), C (a) and D (a)).

### Models / Generated per model

- **R-0217** `Product::F.alias("p")` works for JOINs, with prefix decoding for two models in one row.

### Reading and writing

**R-0332** In the examples, `F` is short for the relevant model's `F`, such as `Product::F`.

### Reading and writing / Get

**R-0335**

```rust
db.get::<User>(5).await?;                                  // by PK, Option<User>
db.get_by(User::F.email, &email).await?;                   // any column
db.get_where(Product::F.price, "BETWEEN $1 AND $2", &[&dec!(5), &dec!(2000)]).await?;   // any comparison
db.get_all_by(Order::F.user_id, &7).limit(50).fetch().await?;   // many rows

// several columns: one builder shared by get, update, delete, count, exists
db.get_q::<Hist>().by(F.owner_id, &1).by(F.app, &"chat").one().await?;
```

- **R-0337** `comp` is `&'static str`, so it can't come from a request.
- **R-0338** The statement is cached on first use, keyed by model, column and the `comp` pointer, so repeats allocate nothing.
- **R-0339** Composite PKs take tuples.
- **R-1222** **Reads bind through the field.** `get`, `get_by`, `get_all_by`, `.by`, `.any`, `.qc` and a composite key's tuple bind each value through its column: the SQL casts it to the column's type from the `F` constant, it's declared as the column's carrier, and it must fit the field at compile time. `comp` in `get_where` is bound through the comp's field too, so its values are `&[&dyn Fits<T>]` for the field's type `T`, and a list in the comp, as in `<> ALL($1)`, is passed as `morm::List(&ids)` and gets the column's list cast. A bare list there doesn't compile, so a list of values and an array value can't be confused. A comp whose value has another type, such as `> now() - $1` with an interval, is a compile error, and belongs in `.q()` with a free value. A `.q()` value is free: it's cast to its own type. Owner decision DH2, choice G.

### Reading and writing / Lists

**R-0387**

```rust
let rows = db.select::<Product>()
    .filter()
    .qc(F.vendor_id, "=", &vendor_id)
    .q(" AND ", &[]).qc(F.price, "<", &max_price)
    .order()                         // model's default ordering
    .limit(50)
    .fetch_ref().await?;

// only some columns; the row type comes from the columns
let rows: Vec<(i64, String)> = db.select::<Product>()
    .filter_cols((F.id, F.name))
    .qc(F.vendor_id, "=", &vendor_id)
    .limit(50)
    .fetch().await?;

let key = "color";
let products: Vec<Product> = db.raw::<Product>(sql!("SELECT * FROM products WHERE attrs ? ${key: &str}"))
    .limit(50).fetch().await?;
```

- **R-0388** `.filter()` selects every down column: all the columns this model or view may read, without hidden, write-only or `deprecated` ones. It's the `.filter_cols(...)` default, since Rust has no default arguments.
- **R-0389** `.filter_cols((F.a, F.b))` selects only those. `fetch()` returns tuples of the columns' Rust types and `fetch_ref()` returns borrowed tuples, so a wrong type is a compile error, and a partial row can't pass for a full `Product`. `fetch_json`, `stream_json` and `fetch_raw` work the same way.
- **R-0390** Columns come from `F`, so a view can't select what it hides. Group rules on a `db.groups(mask)` handle are in section 5.
- **R-0391** The column list is cached like other statements, so repeats allocate nothing.
- **R-0392** **Sort columns from a request** can't be parameters, and `.q()` won't accept them. `.order_by_allowed(&input, (F.name, F.age))`, a tuple since each column is its own type, takes `"name"` or `"-age"`, and returns `InvalidOrder` for anything not on the list. A request names Rust field names, each mapped to its column, so a field whose column is renamed sorts by the field name, and a flattened field by its path, `"shipping.city"`, never its column's name, `shipping_city`. `morm::quote_ident()` is only for names known at runtime in `q_unchecked` and `sql_unchecked`: it wraps a name in double quotes and doubles any quote inside it, so it can't break out. `F` columns are already quoted.
- **R-0393** `.custom_plan()` plans a query for its actual values, for skewed data where one customer has a million orders and most have ten. It runs unnamed on every use, so it needs no `SET`, and costs one round trip more than a cached read, a describe, except behind a pooler with the caches off. The `plan_cache_mode` setting does the same for a whole pool.

**R-0394** A list needs `.limit(n)`, `.all()` or `stream()`. Lists return one of:

| ID | Call | You get | Conversions | Use when |
|---|---|---|---|---|
| R-0395 | `fetch_json()` | JSON bytes built by Postgres | None in the app | The data goes straight to a client |
| R-0396 | `stream_json()` | The same, chunked | None in the app | Large responses, flat memory |
| R-0397 | `fetch_raw()` | Rows as Postgres sent them; columns read on demand | Only the columns you read | You need a few columns from each row |
| R-0398 | `fetch_ref()` | Borrowed `ProductRef<'r>` | Strings and `jsonb` borrowed from the row buffer, no per-field allocation | Reading and computing without keeping the data |
| R-0399 | `fetch()` | Owned `Product` | Row → struct | You keep or pass the data along |
| R-0400 | `stream()` | One row at a time | Row by row | Huge results |

**R-0401** `fetch_one`, `fetch_opt`, `fetch_val`, `exists` and `count` cover the single-result cases.

### Reading and writing / Query safety

- **R-0432** `.q()` accepts only `&'static str`, so `format!`-ed input won't compile. `q_unchecked(String)` is the visible escape hatch.

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0751 | Building SQL from strings | Compile error (`q_unchecked` is the visible escape hatch) |
| R-0752 | A list with no limit | Compile error: requires `.limit(n)`, `.all()` or `stream()` |
| R-0760 | A request-supplied sort column | `.q()` refuses it; `order_by_allowed` checks it against a list |

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0009 | trybuild | list with no limit |
| T-0021 | trybuild | non-static `q()`, and `db.sql()` given anything but `sql!` |
| T-0283 | trybuild | **Values that don't fit their field:** a `.by`, `.any` or `.qc` value of another type, an `i64` for an `i32` field, and a `get_where` comp value of another type, such as an interval for a `timestamptz` field, and a bare list in a `get_where` comp, each a compile error; and one that compiles: a `get_where` whose comp holds a field-bound value and a list passed as `morm::List(&ids)`, awaited inside `tokio::spawn` |
| T-0033 | integration | every get form |
| T-0035 | integration | views through every read |
| T-0063 | integration | `order_by_allowed` |
| T-0064 | integration | `.custom_plan()` |
| T-0079 | integration | models in several schemas |
| T-0083 | integration | `.limit()` sharing one statement across values |
| T-0105 | integration | `.tag()` in server logs and its character filtering |
| T-0304 | integration | **Enum and composite reads behind PgBouncer with no prepared statements, in the `pooler` job:** through 1.20.1, and through the 1.26.1 instance with `max_prepared_statements = 0`, morm's caches off on both, the two configurations where the driver's own named statements reach different server connections, each in front of Postgres 15 to 18 with at least three server connections, eight clients each run `get`, a list and `filter_cols` 50 times on a model with an enum, an enum array, a composite, a composite array, a domain over an enum, a list of a `PgDomain` over `integer` and a `String` on `citext`, reaching at least two server sessions, counted by `pg_backend_pid()`; every read decodes, none fails, and `pg_prepared_statements` on every server session shows no statement the driver prepared to look a type up |
| T-0330 | integration | **A list where one value is bound, in reads, on Postgres 15–18:** `get_all_by`, and `.by` and `.qc` on `get_q` and on `select`, each given a `morm::List(&ids)`, and a `Some(morm::List(&ids))` on an `Option` field, return `Error::ListOutsideComp` naming the call (`get_all_by`, `by`, `qc`) before anything is sent, and with one value in the list's place each runs and gives the right rows |
| T-0347 | integration | **Decoding follows the column's real type, on Postgres 15–18:** a cached statement on an `integer` column reads through `from_row`. After a hand-run change to `bigint`, its next run gets `0A000`, re-prepares and reads through `from_row_as` with the `bigint` decoder, and after the change back it reads through `from_row` again. A test build counts one choice per prepare and per `query_typed` call, and none per row, over a statement returning 10,000 rows, and a `query_typed` call on the changed column chooses from its own result. |
| T-0348 | integration | **Columns of a type that isn't built in behind a caches-off pooler, in the `pooler` job:** through PgBouncer 1.20.1 with the caches off, in front of each of Postgres 15 to 18 with three server connections and `server_round_robin = 1`, a model read returning an enum, a composite and a domain over the enum, run by six clients until at least two server sessions answered, counted by `pg_backend_pid()`, never fails and reads each value right, and its SQL casts each of those columns to `text`, by the server's log; after a hand-run swap that keeps the old type, relabels it, changes the column and ends with the reset and a raised generation, as a migration's `tx` step does, every such read by an old client and by a pool started after the swap is right; the same reads through 1.26.1 with the caches on send the same text the select list already writes, no cast added, by the server's log. Moved from step 14's stale-statement test behind PgBouncer (owner decision, 2026-12-25, the statements step's part 3 question, Q9). |
| T-0350 | integration | **No unnamed run hangs or is misled when a type isn't what the binary knows, on Postgres 15–18 and in the `pooler` job:** straight to Postgres, and behind a pooler with the caches on and off, each run within a bound. A `text` column changed to `citext` and to an enum under a running pool, and an `expr` column over `citext`, over 20,000 rows and over 5, read cached, for the first time and by `.custom_plan()`: the rows, or the decoder's error, and with the caches off `Error::SchemaMismatch` naming the column, over TLS too, the next call on a new connection. A type dropped and made again. A type changed between the describe and the run, to one the driver knows and one it doesn't, and, with the caches off, an `ALTER` that waits for it. Rows of an earlier call dropped between the two. A role with no `USAGE` on a type's schema, and a renamed type, through a list, `.count()`, `.exists()` and `.filter_cols(..)`. `FETCH`, `EXECUTE` and a statement after a nested comment or an empty statement, of an enum. A wrong statement's own error and position, inside a transaction too. With the caches off, a deferred constraint that fails the commit, `VACUUM`, a `CALL` that commits, `pg_export_snapshot()`, names another client left, and SQL that drops every prepared statement while it returns a type the connection hasn't met, each leaving no statement and no open transaction. Each mode's round trips, counted by a proxy, are the README's. Through PgBouncer 1.20.1 and 1.26.1, the latter keeping prepared statements and not, with the caches off, and on where it keeps them: the changed column; raw SQL returning a type the connection hasn't met, on at least two server sessions, and no statement kept where PgBouncer keeps none; `SELECT *` and `RETURNING *` right on every server session before and after a column is added and another changes type, in the README's round trips, with no missing statement in the server's log; 900 different raw statements, and `.custom_plan()` reads, that push no cached statement off any server session, so a type changed after them is read right; and a type changed while the run moves to another server session, each value read by its new type |
| T-0352 | integration | **A statement that may have committed runs once, on Postgres 15–18 and in the `pooler` job:** a `CALL` and a `DO` that each insert a row, commit and then fail, with the `0A000` of a statement they prepared themselves whose table they changed, with `XX000` `could not open relation with OID` and with a stale session's `XX000` `cache lookup failed for type`, each run uncached and through `Cache::Statement`, straight to Postgres and behind a pooler with the caches on and off, and through PgBouncer 1.20.1 and 1.26.1, keeping prepared statements and not: one row each time, the caller gets the error, and the next call runs. A `SELECT` with the same transient error is still run once more |
| T-0353 | integration | **A result is never read by an old type, on Postgres 15–18 and in the `pooler` job:** straight to Postgres and through PgBouncer 1.20.1 and 1.26.1, keeping prepared statements and not, with the caches on where it keeps them and off everywhere, on a server session that prepared the statement before the change and on ones that hadn't. Every way of reading a model, `.fetch_ref()`, `.stream(..)` and `.filter_cols(..)` included, after `integer` and `double precision` change to `bigint`, `bigint` to `timestamptz`, `text` to `bytea` and to `citext`, and an enum is swapped: the value, or a type error, never another value. Raw SQL cached and not: a changed type, `SELECT *` and `RETURNING *` with a column more, a column fewer and another column of the same type, an enum the connection hasn't met over 20,000 rows, functions, and a `CALL` whose result changes type or that had none. `FETCH` and `EXECUTE` in two round trips every time. A result over 16 MB, of a type met and of one not, whose write is made once and whose error says so. An error among rows kept aside, and a type gone before it's looked up. A type changed between the prepare and the first run, and between a `CALL`'s describe and its run. The same over TLS. One text run with values of other Rust types than it was prepared with, nulls, lists, a composite and a wrong number of them, a write included, and three models that declare one domain column differently: the value or the error that there is straight to Postgres. Cached statements of every kind, empty and failing ones included, give what they do straight to Postgres, as does the call after each. Two columns that change names only, whose decoders are chosen again. A composite read by hand whose attribute changed. The messages and bytes of a cached run, counted by a proxy. And a stress run on 6 connections while the schema changes and server sessions are replaced all the time, whole, with the messages cut into pieces of 1 and 7 bytes, and with calls dropped at random moments: no wrong value, no insert made twice or lost, and no open transaction left. Unit tests cut the messages at every byte, both ways, and overlap runs |
