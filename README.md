# morm

Define PostgreSQL models in Rust, track them with rock-solid up and down migrations, and write queries in plain SQL.

morm is under construction and has no public API yet.

```rust
use morm as _;
```

## Notices

> **`keep_case` turns off the lowercase-name check.** Table and column names are lowercase only, and an uppercase letter is a compile error. `#[model(table = "Users", keep_case)]` or `#[col(name = "userID", keep_case)]` allows one and keeps the name exactly as written, quoted in every statement morm writes.
>
> - **When it's right:** only for an existing table or column whose name already has uppercase letters.
> - **What you give up:** Postgres folds unquoted names to lowercase, so your own SQL must quote the name every time. Written as `userID` without quotes, it means `userid`: another column, or none.
> - **How to proceed:** quote the name in hand-written SQL (`"userID"`), or rename it to lowercase with a migration, using `was` so the data is kept.

> **`db_set` drops the field's value on insert.** `#[col(db_set)]` never sends the column on insert: Postgres sets it, and the insert reads Postgres's value back into the field. It also lets a field with a default such as `now()` compile without a literal the generated `Default` can copy.
>
> - **When it's right:** only when Postgres always sets the value, through a default, an identity or a trigger, and the app never chooses it, as with `created_at`.
> - **What you give up:** a value you set on the field before `insert` is discarded, with no error, and replaced by Postgres's.
> - **How to proceed:** for a value you sometimes set and otherwise leave to the default, declare the field `Option<T>` with `not_null`, or `morm::OrDefault<T>`, instead of `db_set`.

> **A foreign key on a column type morm doesn't know isn't type-checked at compile time.** `#[model]` checks that a foreign key's column has its target's SQL type, for the built-in types it knows (`bigint`, `text`, `uuid` and the rest, however they're spelled). When either column's `sql` names another type, such as a domain, an enum or an extension's type, and has no `sql_base`, the check is skipped: the model compiles, and if Postgres refuses the pair, `makemigrations` reports Postgres's own error when it builds the models on its scratch database, before any migration is written.
>
> - **When it's right:** a domain or another type whose base morm can't see, such as a column on an existing table that uses a domain.
> - **What you give up:** a mismatched pair is caught when the migration is built, not by `cargo build`.
> - **How to proceed:** for a domain over a built-in type, add `sql_base` naming that type, as `#[col(sql = "email_d", sql_base = "text")]`, and the check runs again, comparing the domain as its base type.
>
> Use `sql_base` when a column's `sql` is a domain over a built-in type and it's a foreign key or a foreign key's target.

> **A model or `sql!` query in a binary crate or an example stops `morm-admin`'s build of `morm-mgr`.** morm-admin reads your models and queries through `morm-mgr`, a package in your workspace that it builds with `--cfg morm_mgr`. With the same flag it builds every binary of the workspace that depends on morm, the examples of each member that depends on it (as a dependency or a dev-dependency), and each such binary or example with `required-features`, with those features. `morm-mgr` can link only libraries, so a `#[model]` or `sql!` in any of them would be left out of the manifest: migrations would never see the model's table, and `check-sql` would never check the query. Under that flag each one is a compile error naming it and saying to move it into a library. A library that depends on morm but is only a `cdylib` or `staticlib`, which `morm-mgr` can't link either, is refused before anything builds, naming it. A plain `cargo build` is unaffected.
>
> - **When it's right:** always: a model `morm-mgr` can't see would make morm-admin plan migrations as if its table weren't declared, and a query it can't see would pass `check-sql` unchecked.
> - **What you give up:** models and `sql!` queries written in a binary's or an example's own source, and a morm library built only as a `cdylib` or `staticlib`.
> - **How to proceed:** move the model or query into a library crate, the package's own `src/lib.rs` or a crate of its own, and use it from the binary; for a `cdylib` or `staticlib`, add `"rlib"` to its `crate-type`. On every build that needs the manifest, morm-admin itself lists in `morm-mgr` each crate your workspace builds for this host whose library depends on morm, through its members' dependencies (but not a proc-macro's, which are compiled for the compiler, not the app): members, path dependencies outside the workspace (a nested workspace's crates too), git and crates.io crates, each with its own source and the features cargo resolves for it, with every member binary's and example's `required-features` on. A crate from another registry is refused, naming it: add it to `morm-mgr`'s `Cargo.toml` above the `# morm-admin: crates` line, as the crates that use it name it, and morm-admin names it in `morm-mgr`'s `src/crates.rs`. The lines between `# morm-admin: crates` and `# morm-admin: end of crates` are morm-admin's own; a line written there by hand stops the build, naming it, so it's never lost.

> **A feature turned on only with `--features` on cargo's command line is unknown to `morm-admin`.** morm-admin builds `morm-mgr` with the features cargo resolves from your workspace's `Cargo.toml` files, as `cargo build --workspace` would, so a model behind a feature that only a command line such as `cargo build -p app --features shop/extra` turns on is left out of the manifest, and migrations would plan as if its table weren't declared. The `required-features` of your binaries and examples are on too, as cargo turns them on to build each one. One of a dependency's features (`dep/feature`) whose key `dep` is also the name of another member is refused, naming it, since cargo's command line would take it for that member's feature. So is one whose key another member uses for a different crate (another package, path or source), optional or not, naming both members, the key and both crates: cargo's command line turns `dep/feature` on for every member's dependency of that key, so it would stop on cargo's resolver error, or turn on an optional crate the app never builds.
>
> - **When it's right:** when the features in your `Cargo.toml` files are the ones you build the app with.
> - **What you give up:** models behind a feature turned on only on the command line.
> - **How to proceed:** turn the feature on in a `Cargo.toml`, such as the app's dependency on the crate (`shop = { path = "../shop", features = ["extra"] }`) or the app's own `default` features. For a refused `dep/feature`, give that dependency another key in the binary's package.

> **A feature only a dev-dependency, a build-dependency, a proc-macro or another platform's dependency turns on can put a model in the manifest that the app's own build lacks, so migrations create a table the app never declares.** `cargo metadata`, which morm-admin builds `morm-mgr` from, resolves features for the workspace as a whole: a feature that only a dev-dependency, a build-dependency, a proc-macro's dependencies or a `[target.'cfg(..)'.dependencies]` table turns on is on in `morm-mgr`'s build, though the app's own build keeps it off. A model behind such a feature is in the manifest, and migrations create its table, which the app never uses. Nothing is lost. A binary's or example's required `dep/feature` reaches every member with a dependency of key `dep`, which could turn on another member's optional dependency of that key and add a crate the app never builds; morm-admin refuses a required `dep/feature` whose key another member uses for a different crate (see the notice above), so another package is never added. Another member's dependency of that key on the same crate, the same package from the same source whatever its version requirement, gets that feature too; if it's optional, cargo also turns it on there, with that member's feature of the same name, so a model behind that feature can add an unused table, and a requirement semver-incompatible with the binary's (`"2"` beside `"3"`) adds that other version of the crate, with its models. Nothing is lost.
>
> - **When it's right:** almost always: the cost is an unused table, never a dropped one.
> - **What you give up:** a manifest exactly as the app's own build sees it; the table of a model behind such a feature is created, unused.
> - **How to proceed:** if you don't want the table, don't put a model behind a feature that only those dependencies turn on: move it into a crate of its own, which the app either depends on or doesn't.

> **A crate that depends on morm only on another platform stops `morm-admin`.** morm-admin lists the crates cargo builds for the host it runs on. A crate that depends on morm only through another platform's dependencies, such as `[target.'cfg(windows)'.dependencies]`, or a target triple's when you cross-compile the app, or that depends on morm only under such a table itself, would have its models left out of the manifest, and a later migration would drop their tables. So morm-admin refuses it before anything builds, naming the crate and the `cfg` or target that brings it in.
>
> - **When it's right:** always: the database's schema is the same on every platform, so a model only one platform builds would be lost on the others.
> - **What you give up:** models in a crate that only some platforms build.
> - **How to proceed:** make that dependency unconditional (move it from the `[target.'…'.dependencies]` table to `[dependencies]`), or move the models into a crate every platform builds and keep the platform-specific code where it is.

> **A pool opened when the connection budget is used up keeps 1 connection over it, and a second is refused.** Pools open in one process share each server's connection budget, `(max_connections - reserved - 5) / processes`, however they reach the server (socket, TCP or another name). When the process's other pools on that server already hold all of it, the next pool keeps 1 connection over the budget and warns; one more on that server is refused with `Error::Config`.
>
> - **When it's right:** a small extra pool, such as `db.pool("jobs")`, beside a default pool whose generous automatic `max` takes the whole budget.
> - **What you give up:** that 1 connection eats into the margin of 5 kept for other clients of the server, which may then get "too many clients".
> - **How to proceed:** lower `[pool] max` on the pools opened first, so each pool fits, or raise `max_connections` in Postgres.

> **No pool opens for a role that can't run `pg_control_system()`.** At login, morm runs `pg_catalog.pg_control_system()` and `pg_catalog.pg_is_in_recovery()` to tell which server a pool reaches, so pools on one server share its connection budget however they reach it. Every role can run both by default. If an administrator revoked either, or a hosted Postgres doesn't allow it, opening the pool is refused with `Error::Config`, naming the function the server refused, the role and the grant that fixes it, with the server's own message. The same holds for `pg_catalog.current_setting(text)` and `current_setting(text, boolean)`, which the same statement runs to read `max_connections` and the reserved slots for the budget. If the server's message names none of these functions, the error quotes the server and names no grant.
>
> - **When it's right:** always: morm doesn't guess the server or its budget, because a wrong guess lets two pools on one server each take the whole budget.
> - **What you give up:** a role locked down this far can't use morm until the grant is made.
> - **How to proceed:** grant the function to the role morm logs in as, as the error says.
>
> Use this when the refusal names a function: `GRANT EXECUTE ON FUNCTION pg_catalog.pg_control_system() TO app_role;` (or `pg_is_in_recovery()` or `current_setting(text)`, whichever it names), run as a superuser or the function's owner.

> **Behind PgBouncer, morm needs PgBouncer 1.20 or later, and an older one refuses every connection.** morm sends `TimeZone=UTC` and `standard_conforming_strings=on` in the `options` startup parameter, which PgBouncer accepts from 1.20 on. PgBouncer 1.19 and older refuse every connection with `unsupported startup parameter: options`, and `Db::connect`, `connect_as`, `connect_to` and `db.pool(name)` return `Error::Config` quoting it and naming both fixes; with `pooler = "none"`, it first says to set `pooler = "transaction"`.
>
> - **When it's right:** always: falling back to a session `SET` isn't safe in transaction mode, where the setting would stay on a server connection other clients share.
> - **What you give up:** PgBouncer older than 1.20 doesn't work unless it's told to drop `options`.
> - **How to proceed:** upgrade PgBouncer to 1.20 or later; or add `options` to its `ignore_startup_parameters`, set the role's timezone to UTC, `ALTER ROLE app_role SET timezone = 'UTC'`, and keep the role's `standard_conforming_strings` on, both of which morm checks when a pool starts.

> **A pool whose sessions aren't in UTC refuses to start.** morm reads and writes times as UTC and sends `TimeZone=UTC` at startup. A pooler that drops it, such as PgBouncer 1.26.1 or later with `TimeZone` in `ignore_startup_parameters`, leaves sessions in the role's zone, and then opening the pool returns `Error::Config` naming the zone.
>
> - **When it's right:** always: a session in another zone would read and write wrong times through raw SQL.
> - **What you give up:** a pooler set to drop `TimeZone` can't be used as it is.
> - **How to proceed:** let the pooler pass `TimeZone` (take it out of `ignore_startup_parameters`), or set the role's timezone to UTC: `ALTER ROLE app_role SET timezone = 'UTC'`.

> **A pool whose sessions have `standard_conforming_strings` off refuses to start.** morm finds each `$n` in SQL text you write (`.q()`, `set_expr`, `q_unchecked`, `sql_unchecked`) by reading its strings as `standard_conforming_strings = on` reads them, where a backslash in `'..'` is an ordinary character, and sends `standard_conforming_strings=on` at startup, which wins over the server's, the database's and the role's setting. A pooler that drops it, such as PgBouncer 1.26.1 or later with `standard_conforming_strings` in `ignore_startup_parameters`, leaves sessions with the role's or database's setting, and if that's off, opening the pool returns `Error::Config` saying so. A `SET standard_conforming_strings = off` you run yourself on a held connection is yours to undo: morm doesn't check it again.
>
> - **When it's right:** always: with it off, `'\' $1 \''` is one string to Postgres, and morm would bind a parameter inside it, or miss one.
> - **What you give up:** a database or role kept on the pre-9.1 string syntax can't be used through a pooler that drops the setting.
> - **How to proceed:** let the pooler pass `standard_conforming_strings` (take it out of `ignore_startup_parameters`), or set it on for the role: `ALTER ROLE app_role SET standard_conforming_strings = on`.

> **With `pooler = "transaction"`, `db.hold()` returns `PoolerMode`, and `[pool] max` can't be `"auto"`.** PgBouncer in transaction mode hands each transaction any server connection, so a session can't be kept: `db.hold()` and everything that needs one (`LISTEN`, temp tables, session advisory locks, `SET`) return `Error::PoolerMode`. Postgres's `max_connections` isn't the limit there either, PgBouncer's `max_client_conn` and pool size are, and morm can't see them, so the startup adjustment to `max_connections` is skipped and opening a pool whose `max` is `"auto"` returns `Error::Config`.
>
> - **When it's right:** whenever the app reaches Postgres through PgBouncer in transaction mode.
> - **What you give up:** session features through PgBouncer, and morm's automatic `max`.
> - **How to proceed:** set `[pool] max` (or `MORM_POOL_MAX`, or `Db::options().max(n)`) to this process's share of PgBouncer's pool size. Only `application_name`, `TimeZone` and `standard_conforming_strings` go at startup there, so set `lock_timeout`, `idle_in_transaction_session_timeout`, `client_connection_check_interval` and `search_path` on the role, with `ALTER ROLE app_role SET ...`. For session features, open a pool straight to Postgres beside it. Migrations hold a session advisory lock, so `MORM_MIGRATION_URL` must point at Postgres directly, never at PgBouncer.

> **A field can't sit on a Postgres built-in type morm doesn't map, such as `"char"`, `name`, `money`, `interval` or `timetz`.** A string field (`String`, `&str`, `Box<str>`, `Cow<str>`) may sit on a type morm doesn't know, an extension's type such as `ltree`, a domain or a type of your own, sent as `text` cast to it. Postgres's own types whose text input cuts or rounds with no error aren't such a type: `'abc'::"char"` stores `a`, a `name` keeps 63 bytes, `money` rounds to the locale's fraction digits, and `interval` and `timetz` round past the microsecond. `#[col(sql = "name")] pub label: String` is a compile error naming the field, its type and the `sql`. So is a system catalog's row type, such as `pg_class`, and an array by Postgres's own `_` name is read as that array: `_cid` is `cid[]`, refused, and `_tstzrange` is `tstzrange[]`, which a `String` doesn't carry. The built-ins whose text input refuses what it can't hold, `xml`, `bit`, `varbit`, `macaddr` and `pg_lsn`, take a string field (`macaddr` reads back in Postgres's own form, `08:00:2b:01:02:03`). An `sql` is one column type and nothing else: `sql = "text not null"` or `sql = "text collate \"C\""` is a compile error too, since morm writes the `sql` into every cast.
>
> - **When it's right:** always; it stops a value being stored as something other than what the app wrote.
> - **What you give up:** a string field on those built-in types, and a constraint or collation written into `sql`.
> - **How to proceed:** use a type morm maps (`text`, `varchar(n)`, `numeric(p,s)`, `timestamptz`), or a type of your own whose `impl morm::SqlType` lists the column type in `CARRIES` and converts it exactly. Write the column's type alone in `sql`.

> **chrono is unmaintained upstream, so morm's `chrono` feature is off by default.** chrono calls itself deprecated and unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)). morm's default timestamps are the `time` crate's (`OffsetDateTime`, `PrimitiveDateTime`, `Date`, `Time`), with `morm::Timestamp`, and a default build has no chrono in it. chrono's `DateTime<Utc>`, `NaiveDateTime`, `NaiveDate` and `NaiveTime` work as model fields, parameters and ranges only with `features = ["chrono"]` on `morm`, which also turns on tokio-postgres's chrono support.
>
> - **When it's right:** an app that already uses chrono's types and can't move off them yet.
> - **What you give up:** a dependency that gets no fixes: a bug or security problem found in chrono stays unfixed, and `cargo deny` reports the advisory for your build, so your `deny.toml` must ignore RUSTSEC-2026-0543 with a reason, as morm's own `deny-chrono.toml` does for its chrono build.
> - **How to proceed:** use the `time` crate's types, or `morm::Timestamp`, which morm maps the same way: `OffsetDateTime` for `timestamptz`, `PrimitiveDateTime` for `timestamp`, `Date` for `date` and `Time` for `time`. They have no `Default`, so a model with one needs `no_default`, a literal `default`, or `morm::Timestamp`, which has one.
>
> Use this when an app's code already passes chrono values to and from its models: `morm = { version = "..", features = ["chrono"] }`.

> **`#[model(deserialize)]` lets JSON set every column of the model, so never parse a request body into it.** A model has no `Deserialize` unless it opts in, so parsing a request into a model is a compile error: a client can't set `id`, `is_admin` or `created_at` (mass assignment). `#[model(deserialize)]` turns that off for the whole model: every field can be read from the data, secrets included.
>
> - **When it's right:** data your own code wrote, such as a cache or a file, which no client can change.
> - **What you give up:** the compile-time guard against mass assignment for that model: any code may parse untrusted JSON into it, and every column the JSON names is set.
> - **How to proceed:** parse request bodies into a view with `input` (a new row) or `patch` (a partial update), which takes only the fields it lists and refuses any other.
>
> Use `#[model(deserialize)]` when a model's rows round-trip through storage you control, such as a cache.

> **`#[pg_enum(unknown)]` and `#[text_enum(unknown)]` turn off the error for a value the binary doesn't know.** Without them, a stored enum value your enum has no variant for is `Error::UnknownEnumValue`, naming the type and the value, for each row that holds it. With one on a unit variant, every such value decodes to that variant instead, with no error.
>
> - **When it's right:** a binary that must keep reading rows while a newer release adds values it doesn't have yet, such as during a rolling deploy, and that can treat every new value alike.
> - **What you give up:** the value itself: every unknown value reads as the same variant, so a row read and written back can't keep it, and writing that variant returns `Error::Validation`, since it has no label. Serializing that variant fails too, with "`Mood`'s `unknown` variant has no label" for an enum `Mood`, so a row read through the fallback can't be returned as JSON as it is: the whole response's serialization fails. (Step 23, which owns JSON formats, may change this.)
> - **How to proceed:** match the fallback variant where you read the field, and don't write it back; before serializing a row, map the variant to a value of your own, or return a view without the field; once every binary knows the new value, add its variant.
>
> Use this when a running binary must read values a newer release adds: `#[pg_enum(unknown)] Other` or `#[text_enum(unknown)] Other`.

> **A session whose `DateStyle` isn't `ISO` can't read a composite holding a time.** Inside a composite, Postgres sends a time as text in the session's `DateStyle`, and morm reads only `ISO`, Postgres's default: `2024-01-02 03:04:05.5+00`. If a role, database or server setting (`ALTER ROLE .. SET DateStyle`, `ALTER DATABASE .. SET DateStyle`, `datestyle` in `postgresql.conf`), or a `SET` on a held connection, gives the session another style, such as `SQL, DMY`, every read of a `PgComposite` with a time field (a `morm::Timestamp`, the `time` crate's or chrono's types, or an `Option` or a `Vec` of one) fails with an error naming `DateStyle`, never a misread value. morm doesn't set `DateStyle` for you. Writing such a composite, and times in their own columns, which travel in binary, work in any `DateStyle`.
>
> - **When it's right:** always; `22/01/2024` and `01/22/2024` can't be told apart without knowing the style, so refusing is the only safe read.
> - **What you give up:** composites holding times on a server, database or role set to another `DateStyle`.
> - **How to proceed:** set `DateStyle` to `ISO` for the app's role, `ALTER ROLE app SET DateStyle = 'ISO, MDY'` (or the database, `ALTER DATABASE app SET DateStyle = 'ISO, MDY'`), and don't `SET DateStyle` on a held connection; `SHOW DateStyle` in the app's session should start with `ISO`.

> **Nothing checks a `PgComposite` field against its attribute unless the field names one.** morm never reads a composite's attribute types (that would be a type lookup, which it never does), so a field's Rust type is compared with nothing: you match each field to its attribute yourself, or give it `#[pg_composite(sql = "..")]`. A mismatched time loses part of its value when it's written, with no error: an instant or naive time on a `date` attribute keeps only the date, on a `time` attribute only the time of day, and a `time` on a `timetz` attribute takes the session's offset. Reading that row back then fails, but the stored value has already changed. An `f64` on a `real` attribute is rounded the same way, with no error. Inside a composite every value is written as text, so a type a column of that attribute's type would take can still be wrong: a `u128` on a `uuid` attribute is written as decimal digits, which `uuid` reads as hex, so a value of exactly 32 digits is stored as another UUID with no error and any other fails the write; an `f32` on a `double precision` attribute is stored as the `double precision` nearest its decimal text, `0.1`, not the `f32`'s own value, `0.10000000149011612`. A `PgDomain` field is written as its inner type's text, and nothing checks a domain's base type, with `sql` or without, so the same holds for a domain over `uuid` or `double precision` holding an integer or an `f32`. Postgres refuses most other mismatches with an error on the write, such as a value too large for an `int4` attribute or too long for a `varchar(3)` one (checked on Postgres 18.6).
>
> - **When it's right:** leaving a field unchecked is right only when its type is one its attribute maps to inside a composite: `timestamptz` to an instant (`morm::Timestamp`, `OffsetDateTime`, `DateTime<Utc>`) or a naive time, `timestamp` to a naive time (`PrimitiveDateTime`, `NaiveDateTime`) or an instant, `date` to a date, `time` to a time, `uuid` only to `Uuid` (never an integer, as a column's `u128` is), `double precision` only to `f64` and `real` only to `f32`, and a domain only to a `PgDomain` whose inner type is one its base type maps to; `timetz` has no Rust type in morm.
> - **What you give up:** without `sql`, the compile-time guard a model field's `sql` gives: a type that narrows its attribute compiles, and data is cut on the write.
> - **How to proceed:** write the attribute's type on each field, as the attribute was created, `#[pg_composite(sql = "timestamptz")] at: morm::Timestamp`. It's checked at compile time as a model field's `sql` is, and for a composite's text form too: a type its attribute can't hold whole (`i64` on `int4`), one whose `SqlType` doesn't carry the attribute's type (an instant on `date`), one whose text form the attribute reads as another value (an integer on `uuid`, an `f32` on `double precision`), or the wrong shape, is a compile error naming the field. An `sql` other than the attribute's own type makes the check pass while the attribute still loses data, and a field without `sql` isn't checked at all.
>
> Use `#[pg_composite(sql = "..")]` when a composite has time fields, or any field whose attribute type you want checked at compile time.

> **Two objects in one schema that share a relation name stop the migration before any SQL runs.** Postgres keeps one relation per name in a schema, and tables, indexes and the indexes behind primary keys, unique and exclusion constraints all take one. So morm refuses models where two of them would share a name, such as two models' generated unique constraints (`__UNQ_a_b_c__` from table `a`'s `b_c` and table `a_b`'s `c`), or an explicit index name equal to another model's table or index, with exit code `2`, naming both models and their fields.
>
> - **When it's right:** always: Postgres would refuse the second object partway through the migration.
> - **What you give up:** a generated name that happens to collide.
> - **How to proceed:** give one of the two an explicit `name`, as the message says.

> **Dropping a sequence something else uses stops `migrate` and `rollback` before the first step.** Giving a `serial` key identity drops the sequence the column owns, and taking identity off, or dropping an identity or `serial` column or its table, drops a sequence too. When anything else depends on that sequence, such as another table's default, an inheritance child's default, a view or a `BEGIN ATOMIC` function calling `nextval` on it, morm refuses the migration with exit code `2`, changing nothing, naming the sequence, the column and each dependent. `makemigrations` refuses the same way when scratch shows the dependent, and `migrate` and `rollback` check the live database, which can hold dependents no model declares.
>
> - **When it's right:** always: Postgres would refuse the drop, or, for an inheritance child, leave the child's inserts failing with `23502`.
> - **What you give up:** the change, until nothing else uses the sequence.
> - **How to proceed:** in an earlier migration, give each dependent a sequence or default of its own, or keep the column's default (or its identity, or the column) as it is.

> **On Postgres 15 and 16, identity can't be added to a partitioned table's column.** There `ADD GENERATED ... AS IDENTITY` on a partitioned table leaves its partitions with no identity and no default, so a row inserted straight into a partition fails with `23502`. So on those versions morm refuses giving such a column identity, whether it has a default such as `serial`'s or none, with exit code `2` before the first step, changing nothing, naming the version, the table and its partitions. Postgres 17 and 18 give every partition the identity, and the migration runs there. Taking identity off such a column runs on every version, whether it becomes a plain column or goes back to `serial`, and so does its `rollback`: the down only puts back the identity the up took off, so on 15 and 16 the partitions read as they did before the up, and only a migration that gives a column identity is refused.
>
> - **When it's right:** always on 15 and 16: the migration would leave direct inserts into a partition failing.
> - **What you give up:** identity on partitioned tables until the server runs Postgres 17 or later.
> - **How to proceed:** keep the column as it is (a `serial` default keeps working on every partition) until the server runs Postgres 17 or later, then make the change.

> **Identity taken off a column comes back safely only through `rollback` and `migrate`.** When a migration takes identity off a column, `migrate` reads the identity's sequence's next value on your database, inside the step that drops it, and records it in its ledger. The down gives the identity back starting from that value, so no key the sequence gave is given again, even one whose row was deleted. The same record holds the sequence's privileges and comment, which the down gives the identity's new sequence, so a role granted `SELECT` and `UPDATE` on it keeps them. If a role holding one of those grants was dropped since the up, the down refuses with an error naming the role, and changes nothing. The down's SQL reads the value from a setting that `rollback` gives it, `morm.next_` and a hash. Run by hand, as `sql ID` prints it, the down refuses with an error naming that setting, and changes nothing.
>
> The same holds the other way. When `rollback` undoes a migration that gave a column identity, its down takes the identity off, and `rollback` records the next value, privileges and comment the same way. The next `migrate` of that migration gives them back, so the identity starts after every key it gave before, with its grants and comment. That up's SQL reads the same setting but doesn't need it: run by hand without it, as `sql ID` prints it, it starts the identity after the column's highest key, so a key a deleted row had can be given again, and the sequence gets the default privileges and no comment.
>
> Either command gives the latest value its ledger holds for that column, whichever migration and command recorded it, so a chain of migrations on one column (identity taken off, added, taken off again), undone with `rollback --to`, still gives no key twice. The record is kept by the column's name, so it ends with the column only when morm's own migration ops end it: a migration whose diff drops or creates the table, or the column, or makes it a generated column, which drops it and adds it back, records an empty value for it, either way. Then identity given later to a table or column made again under that name starts after its own highest key, with the default privileges and no comment, never with an old sequence's grants. A drop that morm can't see keeps the record (see the next notice).
>
> - **When it's right:** always: without the value, the down, or the up after a `rollback`, would start after the column's highest key and could give a deleted row's key again.
> - **What you give up:** running that down's SQL by hand as it is, running that down while a role it gives a grant to is dropped, and running the up's SQL by hand after a `rollback` without losing the record.
> - **How to proceed:** undo the migration with `morm-admin mgr rollback`, and apply it again with `morm-admin mgr migrate`. If you have to run either by hand, first run `SELECT set_config('<setting>', '<value>', true)` in the same transaction, with the latest value the ledger holds for that setting, from any migration, recorded by `migrate` or `rollback` (`{}` when that's the empty value). For a role the error names, create it again, then run the command again.

> **A table or column dropped and made again outside morm's own ops keeps its old identity record.** morm can't see what a hand-written step's SQL does (a `makemigrations --empty` migration), or a change made outside morm. So when such a step, or someone by hand, drops a table or column whose identity a migration took off and creates it again under the same name, the ledger still holds the old sequence's record for it. A later migration that gives that column identity is given the record: it starts past the old next value, which never gives a key twice, but it also grants the old sequence's privileges and sets its comment on the new sequence. If a role among those grants has been dropped since, that `migrate` refuses with an error naming the role, and changes nothing.
>
> - **When it's right:** only when the new table or column is meant to carry on from the old one. Otherwise it's the record of an object that's gone.
> - **What you give up:** the default privileges and no comment on the new identity's sequence, and a `migrate` that runs while a role the old record names is dropped.
> - **How to proceed:** make such a drop and re-create through the models, so the diff's ops end the record. If it has already happened, the record stays in the ledger until a newer one replaces it: a later `drop_identity` on that column, or an op that drops or makes the table or column. So go through `migrate`: if a role the error names was dropped, create it again; run `migrate`; then revoke the grants you don't want on the new sequence, set its comment to `NULL` (`COMMENT ON SEQUENCE ... IS NULL`), and drop the role again.

> **`q_unchecked` turns off the check that a read's SQL text is fixed at compile time.** `.q()` takes only `&'static str`, so text built with `format!` doesn't compile and a request's value can't become SQL. `.q_unchecked(String)` takes any string, as it is, into the read's `WHERE`.
>
> - **When it's right:** a name known only at run time, such as a column a config file picks, quoted with `morm::quote_ident(name)`.
> - **What you give up:** the compile-time guarantee: a value pasted into the string is SQL, an injection. Its text is also put together on every call, where a fixed read's is kept.
> - **How to proceed:** put values in `.qc(column, op, &value)`, bound through the column, or `.q(text, &[&value])`, and sort columns a request names through `.order_by_allowed(..)`.

> **`get_by`, `get_where` and `get_q(..).one()` return the first matching row when several match.** They read with `LIMIT 1` and no error for a second match, so on a column that isn't unique the row you get is whichever Postgres finds first.
>
> - **When it's right:** a lookup by a unique column, or a check that any row matches.
> - **What you give up:** being told the column wasn't unique.
> - **How to proceed:** use them on unique columns; for several rows use `get_all_by(..)` or `select()` with `.limit(n)`, and `.exists()` or `.count()` to test for rows.

To read the rows where a column is NULL, write `.q("col IS NULL", &[])` in a `select()`, or `get_where(F.col, "IS NULL", &[])` for one row. `.by`, `get_by` and `get_all_by` compare with `=`, which never matches NULL, so they refuse `None` with `Error::InvalidQuery` naming the call and the column, before anything is sent.

A list's `.limit(n)` caps `.count()` and `.exists()` too, so they agree with the rows `.fetch()` reads. `.fetch_one()` and `.fetch_opt()` always read with `LIMIT 1`, and under `.limit(0)` find no row without sending anything. A negative limit is refused with `Error::InvalidQuery` before anything is sent, as are a `.q()` fragment that can't be read and `Alias::read` on a row without the prefix's columns.

`.order_by_allowed(&input, (F.name, F.age))` takes a tuple of columns, and the request names their Rust field names (`"name"`, `"-age"`), each mapped to its column, so a field whose column is renamed is sorted by the field's name, and a flattened field by its path, such as `"shipping.city"` or `"-shipping.city"` for a `shipping` field's `city`, never its column's name, `shipping_city`, which is `InvalidOrder`.

> **Behind a pooler with morm's caches off, a model with a column of your own type that has no text form is refused.** With `pooler = "transaction"` and both `statement_cache` and `shape_cache` at `0`, as behind a PgBouncer that keeps no prepared statements, such as 1.20.1, every statement runs unnamed. morm reads each enum, composite and domain over one, and a `String` field on a type it doesn't know, as `::text`, so the driver never looks a type up. A type of your own whose `impl morm::SqlType` reads an extension's type in binary, such as PostGIS's `geometry`, has `READ_AS = ""`, so its column comes back as that type, and tokio-postgres would have to look the type up through a named statement of its own, which another server session doesn't have. So in that mode every read of such a model returns `Error::Config` naming the type, before anything is sent. `.count()`, `.exists()` and `.filter_cols(..)` are refused too, even when they don't read that column.
>
> - **When it's right:** always, behind such a pooler. Straight to Postgres, or with the caches on behind a PgBouncer that keeps prepared statements (1.21 or later, `max_prepared_statements` above `0`), such a model reads normally.
> - **What you give up:** a model with such a field can't be read behind a pooler that keeps no prepared statements.
> - **How to proceed:** give the type a text form: set `READ_AS = "text"` and read Postgres's text form in its `FromSql`, or make the field a `String` with `#[col(sql = "<type>")]`, which morm reads as `::text`; or use a PgBouncer that keeps prepared statements and turn the caches on.

> **With morm's caches off behind a pooler, raw SQL takes four round trips, and a model read whose column changed type is an error that closes its connection.** This is the same mode as above. morm can't know which types raw SQL returns, and the driver would look an unknown one up in the middle of the rows, which leaves a large result hanging for good. So morm runs each raw statement in a transaction of its own: `BEGIN`, describe, run, `COMMIT`, one round trip each, whether or not the pooler keeps prepared statements, and a few more the first time a connection meets a type. A utility, such as `VACUUM` or `SET`, runs alone in one. While a raw statement runs, an `ALTER` of a table it reads waits. A model read stays at one round trip, because its select list casts each of your own types to text. But when a column's real type isn't the one your binary was built with, such as `text` changed to `citext` or to an enum by a newer build's migration, or an `expr` column returns a type that isn't built in, the call returns `Error::SchemaMismatch` naming the column, and morm closes the connection.
>
> - **When it's right:** only when your pooler can't keep prepared statements. Everywhere else leave the caches on: an ordinary read is then one round trip, and a changed column doesn't cost you the connection.
> - **What you give up:** three extra round trips on every raw statement, and, after such a migration, reads of that model until a build with the new type is running. Don't take one that works for a sign that all do: on a connection where raw SQL has already returned the new type, the same read can return its rows. A write that returns rows may have taken effect before its error.
> - **How to proceed:** use PgBouncer 1.21 or later with `max_prepared_statements` above `0` and turn the caches on. To stay in this mode, deploy the build with the new column type together with the migration, and cast an `expr` that returns a type that isn't built in, as in `lower(email)::text`.

What a statement costs on an open connection, in round trips:

| | Straight to Postgres, or behind a pooler with the caches on | Behind a pooler with the caches off |
|---|---|---|
| A cached read, the ordinary case | 1 | |
| A list's first two uses on a connection, the first use of a fixed read such as `get`, and every `.custom_plan()` | 2 | 1 |
| Raw SQL that isn't cached | 2 | 4 |
| `CALL` | 2 | 4 |
| The first time a connection meets a type that isn't built in | a few more | a few more, raw SQL only |

The extra round trip of an uncached run describes it: the driver learns every result type from it before any row arrives. Behind a pooler it leaves nothing there, so raw SQL, however many different texts you send, takes none of PgBouncer's `max_prepared_statements` from your cached reads. If a column's type changes between the two, morm does both once more straight to Postgres. Behind a pooler it reads the rows by their new type, or, when that type isn't built in and the connection has never met it, returns `Error::SchemaMismatch`, which says that a write may have taken effect: run a read again, and check a write first.

> **`CALL`, `DO` and utility statements are never run again after an error.** When a schema change makes a statement fail, morm runs it once more where it can, because Postgres undid the failed one. A procedure or a `DO` block can `COMMIT` and then fail, and so can a utility such as `VACUUM` or `CREATE INDEX CONCURRENTLY`, so morm returns their error as it is. Straight to Postgres it first closes a connection whose session was stale, so the next call gets a new one.
>
> - **When it's right:** always: a committed write is never made twice.
> - **What you give up:** right after a migration, a `CALL` can fail where a `SELECT` wouldn't: once on each connection straight to Postgres, and behind a pooler until it replaces the server session.
> - **How to proceed:** run it again yourself when the procedure is safe to repeat.

Behind a PgBouncer that keeps no prepared statements, 1.20.1 and older or any with `max_prepared_statements = 0`, set both `statement_cache` and `shape_cache` to `0`. With them on, cached reads fail there with `26000`, `prepared statement "s1" does not exist`, and so does raw SQL that returns a type that isn't built in.

> **`[lint] accept` silences a `lint` finding.** `mgr lint` leaves out each finding whose key, `<rule>:<subject>` as it prints them, `[lint] accept` in `morm.toml` lists, such as `"redundant-index:public.orders.orders_customer"`.
>
> - **When it's right:** when you've looked at the finding and the risk is one you mean to take, such as a rewrite of a table you know is quiet when it runs.
> - **What you give up:** `lint` says nothing more about it, though it stays true: a risky statement still locks or rewrites its table, and a weak schema stays weak. A statement's key names its op, its table and the column, constraint or index the op names, such as `"table-rewrite:set_type public.orders.total"`, so accepting it doesn't accept a change to another column, but it does accept the same op on that column in every later migration too.
> - **How to proceed:** accept by the exact key, one finding at a time, and drop a key once it's fixed; `lint` names each accepted key that matched no finding on stderr. Keys are matched before `--url` leaves out small tables, so a key isn't named unused just because `--url`'s database has a small table.

> **`mgr lint --url` leaves out risky statements on small tables.** With `--url <url>`, `mgr lint` reads that database's table sizes and reports a table rewrite, a scan under a lock that stops writes, and what an op declares of its own, only on tables of `[lint] big_table_rows` estimated rows (10,000 by default) or `[lint] big_table_size` (`"10M"`, indexes and TOAST included) or more. Each bound counts at "or more", and either one is enough. The rows are the planner's estimate: the table's pages now, times the rows per page its last vacuum or analyze counted, or, for a table never analyzed, the rows a page holds by its columns' widths, so an unanalyzed table is still judged by its real size; a partitioned table's are the sum of all its partitions', analyzed or not, and each partition is judged by its own size. The estimate ignores a table's `fillfactor`, so one under 100 on a table never analyzed counts more rows, never fewer.
>
> - **When it's right:** when the database `--url` names holds the data the migration will run on, such as production or a copy of it, so a lock on a small table is over before anyone waits.
> - **What you give up:** reports on tables just under the bounds, where a lock may still be felt, and an estimate that can be off until the table is analyzed. Data lost is never left out: `data-loss` is reported on every table, with or without `--url`, and so are the schema and model findings. A table the migration chain has and that database doesn't is reported as big, and named on stderr, since that database isn't at the chain's state: check that `--url` names the right one. A table the pending migration creates is new, so its statements are left out.
> - **How to proceed:** run `mgr lint` without `--url` to see every risky statement on every table; lower the bounds in `[lint]` to see more with `--url`; run `ANALYZE` on the database for a closer estimate.

> **`mgr lint` with no migrations lints against an empty chain.** A relative `[migrations] dir`, a relative `MORM_MIGRATIONS_DIR` too, is resolved against the folder of the `morm.toml` that was loaded, the one `MORM_CONFIG` names or the one in the current directory, and against the current directory when none was loaded; morm-admin never asks cargo for it. So run from a workspace member's folder, which has no `morm.toml` of its own, it reads `morm-migrations/` in that folder, not the root's. When that folder doesn't exist or holds no migration, `mgr lint` says so on stderr, with the absolute folder it read, and takes every model's table as new, so it reports no risky statement.
>
> - **When it's right:** for a project with no migrations yet.
> - **What you give up:** nothing for such a project; if the stderr line names a folder you didn't expect, `[migrations] dir` or the folder you ran it from is wrong, and nothing in the pending migration was checked.
> - **How to proceed:** run it from the folder that holds your `morm.toml`, or set `MORM_CONFIG` to that file, so the line names your `morm-migrations/`.

> **`makemigrations` writes nothing until every decision is answered.** Every rename, lossy change (a dropped table or column, a type change that can lose values, a plain column made generated) and missing backfill (a `NOT NULL` column with no default added to a table that has one, or a column made `NOT NULL`) is a decision with an ID, its evidence and options. At a terminal it asks each one; with `--json`, or with no terminal, it prints each, its ID quoted for the shell, and exits `3`, writing nothing. Answer by pasting the printed ID: `--decide '<ID>'=<option>`, once per answer, or a `--decisions` file of `ID=OPT` lines. The ID holds the migration's id and a hash of what it's about, so a rerun on the same models asks the same IDs, and an edit to the object, or another target for a rename, asks again. An ID no decision of the run has is named on stderr and ignored.
>
> - **When it's right:** always: a rename taken for a drop and an add, or a drop you didn't mean, loses data.
> - **What you give up:** a `makemigrations` that writes with no question asked. Evidence about rows and sizes is "not known on scratch", which holds no rows: `migrate`'s preflight reads the live database.
> - **How to proceed:** answer `rename` or `drop` for a rename, `accept` or `refuse` for a lossy change, and `empty-table` or `refuse` for a backfill; answered `refuse`, the run stops with exit code `2`. Give a field or a model `was = "<old name>"` to answer a rename in the code, where it's reviewed; a `was` whose old name is gone is ignored.

> **`makemigrations` refuses a migration whose `lint` finding isn't accepted.** Before it writes, it runs `lint`'s checks on the models and the pending migration. Any finding stops it with exit code `2`, naming the finding and the `[lint] accept` key that would accept it, unless `[lint] accept` lists it. A data-loss finding on a change you answered `accept` as a lossy decision is accepted by that answer. So a type change that rewrites its table, or a key given identity, which reads its table under a lock, needs its key in `[lint] accept`.
>
> - **When it's right:** always: a migration with a risk nobody looked at shouldn't be written.
> - **What you give up:** writing such a migration without saying so in `morm.toml`; a key you add there accepts that op on that object in every later migration too.
> - **How to proceed:** read the finding, then fix the model or add its key to `[lint] accept`, and run it again.

> **`makemigrations`' rows don't hold every value a type can.** Its proof fills database A with rows from a table of values per column type (NULLs, boundaries, empties and a few distinct ones) before the up. It leaves out a value the column's type refuses, one that wouldn't come back unchanged through a type change the up makes, a column type's largest value where the up gives the column identity, any value an op says must not appear, and a row the table's constraints or triggers refuse, those the migration adds among them (next notice). A column of a type the table doesn't know gets only NULL, and a table with a `NOT NULL` column of such a type, or whose columns a backfill decision covers, gets no rows. So the proof shows that the rows it wrote survive up and down, not that every row of your database will.
>
> - **When it's right:** always: a proof needs values the migration can carry; a lossy change is a decision of its own.
> - **What you give up:** a check of values the table leaves out, and of tables that get no rows.
> - **How to proceed:** read each decision's evidence, and run a risky migration on a copy of production before production.

> **`makemigrations` leaves out of its proof the made-up rows a new constraint or a trigger refuses, and says so.** The rows are made up, so a model that adds `CHECK (price >= 0)` to a table meets one priced `-1.5`, which says nothing about your migration. Three kinds of row are left out, and each run that leaves any out prints a line starting `NOT PROVEN:` (`left_out` with `--json`) that names the table, how many of its rows, and what refused them:
>
> - **a row that a constraint the migration adds refuses:** a `CHECK`, a unique index or constraint, a foreign key, an exclusion constraint, `NOT NULL`, a domain's or a partition's, added `NOT VALID` or not, in a migration `makemigrations` writes or one written by hand, and every row that references it. A unique index on a materialized view the migration makes counts too. It's left out whether the constraint refuses the row itself or what a trigger or rule makes of it, such as a `slug` two names share. A row that a constraint the chain had already refuses in the up still stops the run: the migration's own SQL made that row wrong. So does a new constraint that refuses every row made up for a table, when it reads a column the migration adds or writes, such as a `NOT NULL` after a backfill that matches no row, or a `CHECK` the column's own default doesn't meet: give the column a right value, or add the constraint in the next migration, whose run then names the rows it refuses;
> - **a row that a trigger refuses,** with an error of its own, such as a `RAISE EXCEPTION` for a missing price, even when that's every row, or by writing for it what a constraint refuses. The line says how many such rows were refused before the migration too;
> - **every row of a table that loses a column its down can't fill:** a dropped field that's `NOT NULL` with no default, or whose default its own constraint refuses, such as a `UNIQUE` one. The down makes the column again with nothing to put in it. In a hand-written migration this is refused instead, since its `down.sql` can give the values. A foreign key to a table or a column the same migration drops isn't this case: its down makes the key again with nothing for it to name, so the run is refused, and says to drop the key in one migration and the table or column in the next.
>
> **A trigger is tried with the made-up rows, and only what they show is found.** After the up, each row is inserted beside the rows of the other tables, with deferred checks made as at `COMMIT`; each is updated to what it holds; and each is changed to what another row holds, except in the columns of a unique key. Then:
>
> - **The run is refused,** naming the trigger, when none of a table's rows can be inserted, or none updated, because of what a trigger or a rule does, though some could before the migration or the migration makes the table. That's every row the proof made up, not every row there is. A trigger that raises the error itself is named instead.
> - **A `NOT PROVEN:` line names it** when a trigger refuses only some rows, when it raises an error of its own for every one, when it refuses a change, when it drops a write with no error (a `BEFORE` trigger that returns `NULL`), and when no row of a table that has a trigger could go in. Read each one: the trigger may be there to do so, or may be wrong. One that raises for every row may ask for what no made-up row has, such as a code's format, or may have its condition the wrong way round, and then every write fails in production.
> - **Nothing is said** of a trigger on `DELETE` or `TRUNCATE`, which the proof never runs; of one whose `WHEN`, or a branch of whose function, no made-up write meets; of one that depends on a setting, a role or the time; or of one that writes a wrong value that no constraint refuses. Test those yourself.
>
> To tell a trigger from the row, morm tries the row with the triggers off, as the table's owner if the scratch role may act as it. Where it may not, the line says that it couldn't tell, and why.
>
> - **When it's right:** when your data fits the new constraint, the trigger is there to refuse such rows, or a rollback of the dropped column may fail.
> - **What you give up:** for the first, any sign that a database holding such a row refuses the migration, or, with `NOT VALID`, refuses the next write to that row. For the second, any sign that the trigger refuses rows it should take. For the third, any check of that table's rows and triggers, and the rollback: on a table that holds rows, the down fails.
> - **How to proceed:** before you migrate, count the rows the constraint would refuse on a copy of production (`SELECT count(*) FROM item WHERE NOT (price >= 0)`), and fix them in a hand-written migration first. Where a hand-written `up.sql` itself writes the value the constraint refuses, such as a backfill, that count finds nothing: check that statement instead, on the copy. Before you drop a required field, make it `Option` or give it a default in an earlier migration if you need to roll back. If the line names a trigger, write such a row on that copy and check that it should be refused, and, if it refused every row, that one it should take goes in. If the line says none of the table's rows is left, test its triggers, and what the migration does to its rows, yourself. The search for which rows are refused runs the migration on scratch once for each row it tries, and prints a line on stderr before it starts.

> **The grants Postgres gives a new object by itself aren't part of what a migration manages.** A new function or type can be used by `PUBLIC`, and every new object by its owner, unless an administrator ran `ALTER DEFAULT PRIVILEGES` on that database. So that such a database isn't refused, `meta.json`'s `objects` and its fingerprints leave those grants out, unless a migration of yours grants or revokes one itself (`GRANT EXECUTE ON FUNCTION f() TO PUBLIC`).
>
> - **When it's right:** when who may use a function or a type by default is the database's own business.
> - **What you give up:** any sign that a database gives one fewer, or more, than scratch does.
> - **How to proceed:** where your application needs such a grant, or needs it gone, write the `GRANT` or `REVOKE` in the migration that makes the object.

> **A hand-written migration is proven, not read.** `makemigrations --empty` writes a migration with no SQL, marked `hand_written` in its `meta.json`. Once you write its `up.sql` and `down.sql`, every command but `makemigrations` refuses the chain until `makemigrations` proves it: on scratch, with the chain before it replayed and synthetic rows in it, its up runs, its down returns to the schema before exactly, every property the catalog holds of its tables included, and its up again gives the same fingerprint; then it writes the migration's fingerprints, `objects`, `pg_major`, data effects and checksum into its `meta.json` (with `--plan`, it proves and writes nothing). Its data effects are worked out, not read from ops: each way's is the worst of what the diff's ops between its two schemas would do, and `lossy` when its SQL holds anything not known to keep every row and value (an `UPDATE`, a `DO` block, a `SELECT`, a `DROP TABLE` or `DROP TYPE`, an `ALTER COLUMN ... TYPE`, a `DROP IDENTITY`, a `CASCADE`, a function that isn't Postgres's own called over a table's rows, whatever its volatility, a change to `standard_conforming_strings`), when a table or column it kept has another's name after it, as when two swap names, or when its rows show that it changed a column it kept: the up's with rows of the schema before, the down's with rows of the schema after. When morm can't tell, it records `lossy`, so `rollback` asks for `--accept-data-loss` before a down that may need no such flag. The run prints each way's effect with why, each statement, name and column that makes it `lossy` (`effects` with `--json`). morm tells a function that isn't Postgres's own by its name alone, so a built-in `replace(...)` counts as one where an extension such as `citext` has a function of that name; naming a function without calling it, as `ALTER FUNCTION f() SET ...` does, doesn't. **What isn't detected:** what a function its SQL doesn't name does while DDL runs: an event trigger's, an extension's script's, an operator's, a cast's, or that of a domain's default or check, or of an index, constraint or generated column the table has already. `lint` doesn't read hand-written SQL, and the rows prove only what they hold. It can be edited and proven again only while it's the chain's last migration.
>
> - **When it's right:** when no op does what you need, such as a data fix, or a change the next sections say `makemigrations` refuses.
> - **What you give up:** `lint`'s checks of its statements, a decision for each lossy change in it, and any check of rows the synthetic ones don't hold; and `makemigrations` can't tell whether a database already applied it, so an edit after one did leaves that database behind.
> - **How to proceed:** write it, run `makemigrations` (with `--plan` first to see the proof), and edit it again only before any database runs it; once a migration follows it, an edit is refused like any other.

> **`makemigrations` refuses what no op of this `morm-admin` does yet, naming it.** Its proof compares the up's result with every object the models build, their sequences and enum types among them, not only their tables, and refuses with exit code `2`, writing nothing, when one still differs: an enum type's labels added, removed or reordered, for one, or an integer column made `serial`, whose sequence no op makes. And a dropped table's, column's, index's, constraint's or identity's down makes it again with what the catalog held: triggers, policies, rules and their states, extended statistics, grants, sequences, publications, security labels, replica identity, owner, column and index settings, and a table's column order, `UNLOGGED`, access method, tablespace and `toast.*` options. The proof then compares everything the catalog holds of every table, before and after, and refuses the same way whatever the down can't put back, naming it: a partitioned table, a table `OF` a type, a partition's or an inheritance child's place under its parent, a grant on a table's row type, one another role made, a foreign key's disabled triggers, a dependence on an extension, a dropped schema's place in a publication `FOR TABLES IN SCHEMA`, and rights or function settings someone changed on a dropped extension's own objects, such as a `REVOKE EXECUTE`.
>
> **What a down doesn't put back, and isn't refused for:** a dropped table's or column's rows, which its lossy decision names; its sequences' positions, which start again; a dropped column's place, since it comes back last in its table; and the column option `pg_attver`, which Postgres 15 from 15.20 and 16 from 16.16 keep for themselves and no SQL can set.
>
> - **When it's right:** always: a migration whose up doesn't reach the models, or whose down can't come back, would be written as proven when it isn't.
> - **What you give up:** those changes through `makemigrations` alone, until a later version of morm makes them.
> - **How to proceed:** keep the model as the chain has it, or make the change in a hand-written migration (`makemigrations --empty`, above), its down undoing it, and run `makemigrations` again; for a partition, detach and drop it in one, whose down makes it and attaches it again. Where a statement of morm's fails because something depends on what it drops, such as a view or a publication's column list, drop that in one first.

> **`min_postgres` knows a table of functions and syntax, not all of them.** `makemigrations` refuses, with exit code `2`, a model whose column type, default, generated column, index, constraint or storage settings use a function or syntax that Postgres 16, 17 or 18 added (`makemigrations::FEATURES`, such as `any_value()` and `IS JSON` from 16, `json_value()` and `AT LOCAL` from 17, `uuidv7()`, `casefold()` and `NOT ENFORCED` from 18) when `[migrations] min_postgres` is older, found outside strings and comments. **What a model's text can't show isn't refused**, since the same text is right on an older version for another value or type (`makemigrations::UNTOLD`):
>
> - from 16: a number with `_`, or in hex, octal or binary, in a string cast to a number or inside a `jsonpath`; `'+infinity'` as a date or timestamp; the unit `B` in `pg_size_bytes()`; an OID given to a `to_reg...()` function;
> - from 17: `jsonpath` methods such as `.bigint()`, `.date()` and `.string()`; `'infinity'` as an `interval`; `TZ` and `OF` in `to_timestamp()`'s format; `json()` of a `bytea`;
> - from 18: casts between `bytea` and the integer types; `reverse()` of a `bytea`; `RN` in `to_number()`'s format; `extract(week from ..)` of an `interval`; a `jsonb` null cast to a number or `boolean`; `LIKE` and `position()` with a nondeterministic collation.
>
> **This list isn't complete either.** It's what the three releases' notes and catalogs show; a change to how an old function reads a value may be missing from it. A function of your own with the name of a new one of Postgres's is refused too, unless its schema is written before its name.
>
> - **When it's right:** when the scratch server is newer than `min_postgres`, which then accepts what production refuses.
> - **What you give up:** a refusal of the forms above, and of any the list misses: the migration is written, and fails or behaves differently on the older server.
> - **How to proceed:** run the scratch server on `min_postgres`'s major version, since scratch must match production; then nothing that version refuses is proven.

## Views and secrets

- **Return a view from public endpoints, never a full model.** Declare the full model private (`pub(in crate::auth) struct UserAdmin`), and a public view of it for each endpoint: `#[view(pub UserOut, fields = "id, name, email")]` for a response body, `#[view(pub UserIn, input = "name, email, password")]` for a request body and `#[view(pub UserPatch, patch = "name, email, bio")]` for a partial update. The compiler then proves no other module reads a password.
- Public-facing views list what they allow (`fields`, `input`, `patch`): a column added later stays out until it's listed. `read_hide` and `write_hide` fail open, since a new column is exposed until someone hides it; use them for internal views.
- `#[col(secret)]` keeps a field, such as a password hash, out of every `Serialize` and prints it as `***` in `Debug`, on every model and view. Code can still read it, so a login can check a hash. `#[model]` writes `Debug` and `Serialize` itself, so deriving either on a model is a compile error.
- A request body parsing into an `input` or `patch` view never echoes a secret: an error for a `secret` field names the field, not what was sent, so a log of parse errors holds no password.
- In a `patch` view, `null` on a `NOT NULL` column is refused while parsing, a `#[col(not_null)] Option<T>` field included, which the view holds as `Patch<T>`. A flattened `#[morm::columns]` set is a nested object: whole in an `input` view, and in a `patch` view missing or sent whole, every key present.
- A `Decimal` field in a request body takes a string, read exactly, such as `"12.50"`, or an integer. A JSON number with a fraction is refused, since the client's JSON library may already have rounded it.

Use this when:

- `#[view(pub V, fields = "..")]`: an endpoint returns some of a model's columns.
- `#[view(pub V, input = "..")]`: an endpoint takes a request body for a new row.
- `#[view(pub V, patch = "..")]`: an endpoint takes a partial update, where a missing field must be left as it is and `null` must clear a nullable one.
- `#[view(pub V, read_hide = "..", write_hide = "..")]`: internal code needs every column but a few, such as a password it may set but never read back.
- `#[col(secret)]`: a field must never appear in JSON or logs, such as a password hash or an API token.

## Groups

> **Groups aren't enforced yet.** `#[col(groups = ..)]`, `#[col(sudo)]` and `#[model(groups = ..)]` record which groups may reach a field, but no query checks them in this version: every query, through `db` or anything else, reads and writes every field. The checks arrive with `db.groups(mask)` handles, and even then plain `db` is trusted server code that never checks.
>
> - **When it's right:** declaring groups now is safe; the declarations, masks and group views are what the checks will use.
> - **What you give up:** a grouped field is as open as any other to every query until then.
> - **How to proceed:** give each endpoint a view with only the fields its callers may see, such as `#[view(pub Moderator, groups = "moderator")]`, and check the caller's groups in your own code before a write, with `mask.contains(G.admin)`.

- Declare the app's global groups once, in plain Rust: `morm::groups!(admin, staff, moderator);` in `src/groups.rs`, then `use crate::groups::G;` beside each model. `sudo` is always there, at bit 0, without being listed. When models span several crates, put the call in a crate they all depend on.
- `#[col(groups = "admin, moderator")]` puts a field in groups; a caller needs one of them, and a field with none is open to everyone. `#[col(sudo)]` is `groups = "sudo"`. A name listed in `#[model(scoped_groups = "billing")]` is that model's own group, `UserAdmin::G.billing`, for its fields only; any other name is a field of `G`, so a typo doesn't compile, and neither does a scoped group with a global group's name. A model with scoped groups checks them against `G`, so it needs `G` in scope too.
- `#[model(groups = "staff")]` and `#[model(sudo)]` put every field without groups of its own in those global groups.
- **Store group names, never masks.** Bit numbers follow the order groups are listed, so they change when the list does. Convert stored names at run time with `Mask::from_names` (or `G::from_names`, the same call), which refuses a name that isn't a group.
- `G.admin | G.staff` is the app's mask holding both, and `G.staff | User::G.billing` is a `Mask<User>`. On a model with scoped groups but no global one, a global group taken by `with` or `|` sets nothing, as its name does in `Mask::<Model>::from_names`: the model has no global bits, so it grants nothing. A model with no groups at all takes a global group of any `groups!` in `with` and `|` and sets nothing too, but its `from_names` refuses every name but `sudo` (the notice below).

> **On a model with no groups, `Mask::<Model>::from_names` knows only `sudo`.** A model that names no group needs no `G`, so it can't tell the app's group names from typos: it takes `sudo` and refuses every other name with `UnknownGroup`, whose message says the model has no groups.
>
> - **When it's right:** always; refusing an unknown name is what keeps a typo from being ignored.
> - **What you give up:** generic code that converts a user's names per model, over `M: Model`, fails on such a model for a user with any group but `sudo`.
> - **How to proceed:** check stored names once with the app's `Mask::from_names`, and convert per model only for models with groups.

Use this when:

- `morm::groups!(..)`: fields or whole models are only for some callers, such as staff or admins, the same groups on every model.
- `#[model(scoped_groups = "..")]`: a group means something on one model only, such as `billing` on users.
- `#[col(groups = "..")]` and `#[col(sudo)]`: one field is only for callers in those groups.
- `#[model(groups = "..")]` and `#[model(sudo)]`: a whole model, such as an audit log, is only for those groups.
- `#[view(pub V, groups = "..")]`: an endpoint for one group returns the open fields and that group's, checked at compile time.
- `Mask::from_names(names)`, `G::from_names(names)` and `Mask::<Model>::from_names(names)`: a user's groups are stored as names, in the database or a token.
- `Mask::new().with(G.admin)` and `Mask::<Model>::new().with(Model::G.billing)`, or `G.admin | Model::G.billing`: code builds a mask from groups it names.
- `mask.contains(G.admin)`: code branches on whether a caller, given the app's mask, is in one group.
- `mask.intersects(&other)` on two `Mask<Model>`s: code asks whether a caller shares any group with a set of groups, such as a field's.
- `Model::groups()` and `Model::group_fields("billing")`: an admin screen or a test lists what a group can reach.

## Shutdown and held connections

- After `db.close()`, every checkout and `db.hold()` returns `Error::PoolClosed`, which never clears: end the loop that got it instead of retrying it, as you would `Error::PoolBusy`.
- `held.notification()` keeps every notification the hold receives in memory until it's read, so read them as they come, from one listener task fanned out to the sockets. A hold that listens but never reads, or stops reading, keeps every notification until it reads or is released, growing the process without limit while they keep arriving.
- It returns `Error::ConnectionLost` once when the connection was lost, even when the call was cut off (a `select!`, a timeout) while it found the loss, since notifications sent meanwhile are lost. The hold's statements are told separately: whichever runs next also returns `ConnectionLost` once, so a task sharing the hold with the listener learns its advisory locks, temp tables and `SET`s went with the session, even when the listener heard first. To miss nothing after that, in this order: reconnect first with `held.listen(channel)` again, which subscribes every channel again and never takes the other tasks' `ConnectionLost` from them (it returns `ConnectionLost` only if the new connection is lost too: call it again); then reload what the listener serves; then call `held.notification()` again. Notifications that arrive between are kept and may repeat what the reload read. Reloading first loses whatever is sent before the hold listens again.
- Server notices (`RAISE NOTICE`, `RAISE WARNING`, the server's own warnings) go to the `log` crate at `info`, from every connection, as tokio-postgres logs them.

## Numbers and times

- `numeric` maps to `Decimal` (the `decimal` feature, on by default) where every value fits its 28 significant digits, and to `morm::Numeric`, which holds every `numeric` value, `NaN` and `Infinity` included, otherwise. Neither is ever rounded: a value `Decimal` can't hold exactly is `Error::Decimal` on read, and a value with more digits after the point than a `numeric(p, s)` column's scale is a validation error on write, where Postgres would round it with no error. Use `clean` when rounding is what you want.
- `numeric` decoding is slower than integer decoding. When a column holds a fixed number of decimal places and speed matters most, store `bigint` minor units, such as cents, the fastest choice.
- Postgres stores microseconds and chrono and the `time` crate nanoseconds, so a value read from the clock can compare unequal to the same value read back. `morm::Timestamp::now()` truncates to the microsecond; compare stored values, not values read from the clock.
- Timestamps are the `time` crate's (the `time` feature, on by default) or chrono's (the `chrono` feature, opt-in, since chrono is unmaintained upstream; see the notice above); `Uuid` and `Uuid::now_v7()` come with the `uuid` feature, on by default, and so do the `"common_uuid"` and `"pk_uuid_only"` bases, which without it are a compile error saying so.

## The scratch server

- `makemigrations` builds and reads temporary databases on a scratch server, `[migrations] scratch_url` or `MORM_SCRATCH_URL`: a Postgres where its role can `CREATE DATABASE`, never staging or production.
- Each is named `morm_scratch_<hex>` and dropped when `makemigrations` is done with it, after an error, a timeout, a panic or Ctrl-C too. A `makemigrations` killed where it can't clean up (`kill -9`, a power cut), or a drop the server refused, can leave one: it's safe to drop, and the next `makemigrations` as the same role drops it at start once no session is on it and it's over an hour old.
- `morm_migrate::catalog::read_in(&tx)` reads a schema inside a transaction you have open, pinning the settings that change how Postgres prints for that transaction and putting them back when it's done. A cancelled `read_in` (a timeout, a `select!`) doesn't put them back: `TimeZone = UTC`, an empty `search_path`, `client_encoding = UTF8` and the rest stay in force in that transaction until it ends, so timestamps read and written in it would be in UTC. Roll the transaction back after a cancel instead of carrying on in it.

Use this when:

- `catalog::read_in(&tx)`: the schema must be read in the same transaction as other work, such as a migration's before it commits; roll `tx` back if the read is cancelled. Otherwise use `catalog::read(&mut client)`, which reads in a transaction of its own.

## Migrations

- `morm-admin mgr makemigrations` reads `morm-migrations/`, replays its chain into one temporary database and builds the models in another on the scratch server, and plans the ops between them. It writes the next migration, `NNNN_<name>/` with `up.sql`, `down.sql` and `meta.json`, only once its proof passes on scratch: the up reaches the models exactly, the down returns to the schema before it exactly, the up again gives the same fingerprint, the rows it wrote before the up are the same after up and down, rows written after the up (and then rolled back) go in, each op's own checks pass, and `lint` passes or each finding is accepted.
- It refuses, with exit code `2`, a model whose `extensions` the scratch server doesn't have, naming the model and the extension, since a proof on a scratch that differs from production proves nothing, and a model using a function or syntax `[migrations] min_postgres` (default 15) can't run, from a table of what Postgres 16 to 18 added, such as `uuidv7()` before 18 (see the notice above). Postgres itself checks every index's filter and expression when the models are built, and a bad one stops the run with exit code `1`, naming the statement.
- The same models write the same bytes on a rerun: every list is sorted, and nothing depends on the order macros registered models. `id` is permanent and `parent` forms the chain; the folder number is cosmetic. A chain where two migrations follow the same one, as when two branches each added one and were merged, is `diverged`: `makemigrations` refuses it, and `mgr rebase-chain` puts the branch whose first folder sorts last after the other, once its ups and downs replay after it on scratch, renumbering its folders and writing its fingerprints and checksum again, all or none: every new folder is written before any old one goes, and a run stopped at any point is finished by the next `rebase-chain`, which says so. The same change made on two branches is one migration in two folders, with one id: when their files match, `rebase-chain` keeps the folder that sorts first; when they don't, it says to keep one. `checksum` covers all three files, so an edited migration is refused, but for a hand-written one still last in the chain (see the notice above). A run stopped while writing leaves only a hidden `.<folder>.writing` folder, which nothing reads and the next write removes.
- `meta.json` records each answer with its direction, `up` or `down`, and under `op_data`, for the up's ops and the down's, each op's preflight checks and the settings an identity change leaves or reads its value in, so `migrate` and `rollback` need no models. `schema_before` and `schema_after` are `v1:` and the SHA-256 of a canonical form of the schema that `morm_migrate::fingerprint` defines and versions, so a later `morm-admin` reads them the same, and `objects` names every object the chain manages after the up, which `migrate`'s gate fingerprints alone on a live database. `phase` is `null` until rolling deploys split migrations.
- Exit codes: `0` ok, `1` error or drift, `2` refused by a guard, `3` open decisions; a refusal beside an open decision is `2`.
- `mgr lint` reads the same chain, and plans the pending migration as `makemigrations` does, with the renames a `was` answers, so its risky statements are that migration's, and with `--url` a table a `was` renames is sized under its old name; a rename no `was` answers plans as a drop and an add.

Use this when:

- `morm-admin mgr makemigrations`: you changed your models and want the next migration, proven.
- `makemigrations --plan`: you want to see the migration, and its proof's result, without writing it.
- `makemigrations --json`: a script, CI or an agent runs it, and reads the outcome and open decisions as JSON; nothing is asked.
- `makemigrations -n <name>`: you want the folder named for what the migration does, not `migration`.
- `makemigrations --decide '<ID>'=<option>`: you answer a decision it printed, in a script or a rerun.
- `makemigrations --decisions <file>`: you keep a migration's answers in a file, one `ID=OPT` per line, beside it.
- `makemigrations --empty`: no op does what you need, such as a data fix: write its `up.sql` and `down.sql` by hand, then run `makemigrations`, which proves them and writes its `meta.json` (see the notice above).
- `makemigrations --fast`: you want the one-transaction form where a form for live tables exists; every op so far has only that form, so it changes nothing yet.
- `morm-admin mgr rebase-chain`: two branches each added a migration, or made the same one, and the merged chain is diverged.
- `#[col(was = "..")]` or `#[model(was = "..")]`: you renamed a column or a table, and want the rename answered in the code.
- `Op::with_decision(..)`: your op kind needs an answer before it runs, about an object it reads on scratch.
- `Op::with_rows(..)`: your op kind needs values in, or out of, the proof's synthetic rows of a column.
- `Op::with_check(..)`: your op kind has a check of its own to run after the proof's up, on the database the rows are in.
- `decision::resolve_in_transaction(..)`: you build a decision's ID inside a transaction you hold open, which `decision::resolve`'s own `COMMIT` would end.
- `Schema::restrict(&meta.objects)`: you fingerprint a live database's objects the chain manages, leaving out what it doesn't.

## Lint

- `morm-admin mgr lint` reports text columns named like a secret that aren't `#[col(secret)]`, a `Decimal` on a `numeric` with no precision, foreign keys with no index, redundant indexes and `SECURITY DEFINER` functions with no `SET search_path` of their own, and the risky statements of the pending migration: a table rewrite, a scan under a lock that stops writes, data lost, and what an op declares of its own.
- A column is named like a secret when one of its name's words, split at `_`, `-` and changes of case, is `password`, `token` or `secret`, or `api` then `key` (`api_key`, `apiKey`, `apikey`), or a plural of one (`passwords`, `refresh_tokens`, `client_secrets`, `api_keys`, `apiKeys`), and its type can hold text (`text`, `varchar`, `char`, `citext`, `bytea`, `json`, `jsonb` or a list of one). So `secretary_id`, `tokenizer`, `token_count integer` and `max_tokens integer` aren't; a text column such as `max_tokens text` that holds no secret is reported, and accepted by its key in `[lint] accept`.
- With `--url`, it reads that database's table sizes, and nothing else from it, and reports risky statements, apart from data lost, only on tables of `[lint] big_table_rows` estimated rows (10,000 by default) or `[lint] big_table_size` (`"10M"`, indexes and TOAST included) or more (see the notice above).
- `--help` at any level works without reading `morm.toml`.
- Each finding prints as `<rule>: <subject>: <message>`; it exits `1` when there's any.

Use this when:

- `morm-admin mgr lint`: you want to know whether your models' schema has weak spots, or the pending migration a risky statement.
- `morm-admin mgr lint --url <url>`: you want only the risky statements that matter on that database, by its real table sizes (see the notice above for what it leaves out).
- `[lint] accept`: you've looked at a finding and mean to take its risk (see the notice above).
- `[lint] big_table_rows` and `big_table_size`: your idea of a table big enough to hurt isn't 10,000 rows or 10 MiB.
- `Op::with_finding(..)`: your op kind has a risk `lint` should report on its table.

## Enums, domains and composites

- `#[derive(morm::TextEnum)]` stores each variant's Rust spelling, `Pending` as `Pending`, in a `text` or `varchar` column with a CHECK listing them, so adding or removing a value is an ordinary migration. Prefer it to a Postgres enum.
- `#[derive(morm::PgEnum)]`, `#[derive(morm::PgDomain)]` and `#[derive(morm::PgComposite)]` bind to a Postgres enum, domain or composite type that already exists; morm doesn't create or change it. The type's name is the snake_case of the Rust name, `OrderState` as `order_state`, or `#[pg_type(name = "billing.order_state")]`. A `PgEnum` label is the snake_case of the variant, or `#[pg_enum(value = "..")]`; `#[pg_enum(was = "old")]` reads an old label as the variant too, after a rename.
- Each value is sent as `text`, or a domain as its base type, cast to the type's name, and each enum and composite column is read as `::text`, so no type OID is ever looked up or sent: an `ADD VALUE` or a type swapped by hand doesn't break a running binary, and reads work behind PgBouncer with no prepared statements. A `String` field on a type morm doesn't know, such as `citext`, `ltree` or a domain, is read as `::text` for the same reason.
- A plain `String` field or parameter binds to a column of a domain over `text`, as text, and Postgres checks the domain's constraints when it's stored. A `PgDomain` field names the domain in every cast, so a free value is checked against the domain too, and a foreign key compares it as its base type.
- A `PgComposite` field may be an integer other than `u8`, a float, `bool`, `String`, `Box<str>`, `Decimal`, `morm::Numeric`, `Uuid`, `morm::Timestamp`, the `time` crate's `OffsetDateTime`, `PrimitiveDateTime`, `Date` and `Time` (and chrono's `DateTime<Utc>`, `NaiveDateTime`, `NaiveDate` and `NaiveTime` with the `chrono` feature), another derived type, or an `Option` or a `Vec` of one. A byte list, such as `Vec<u8>`, can't be one, since morm maps it to `bytea`, which a composite's text form can't hold: it's a compile error naming the field. Nothing checks a field's type against its attribute's unless the field has `#[pg_composite(sql = "..")]`, so give each a type its attribute maps to inside a composite: as elsewhere in morm, except that `uuid` takes only `Uuid` and `double precision` only `f64`, since a value inside a composite is written as text. A time on a narrower attribute loses the rest of its value on the write, and a `u128` on `uuid` is stored as another UUID (see the notice above).
- A time inside a composite is read from Postgres's text form with `DateStyle` `ISO`, Postgres's default, to the microsecond, and written in the same form with `+00`: an instant as UTC, a naive time as that wall time in UTC, so a `timestamptz` attribute stores the same value whatever the session's `TimeZone`. A session with another `DateStyle` makes reading such a composite fail with an error naming `DateStyle`, never a misread value; `infinity` is `Error::OutOfRange`, as in a column.
- A `PgDomain` whose inner type has a text form, such as `String`, is read as `::text`, so a domain over a type morm doesn't map, such as `citext`, never makes the driver look a type up; a list of a domain over another domain is read as its base type's array.
- A `PgDomain` may be over a list type, such as `pub struct Tags(pub Vec<String>);` on `CREATE DOMAIN tags AS text[]`, as a field of its own: it's sent as its base's array cast to the domain and read as an array, NULL elements, empty lists and quoting kept exactly. A list of one, such as `Vec<Tags>`, would be a list of lists, which isn't a field or parameter type: it's a compile error naming the domain.

Use this when:

- `#[derive(morm::TextEnum)]`: a column holds one of a fixed set of values, and you want adding or removing one to be an ordinary migration.
- `#[derive(morm::PgEnum)]`: an existing table already uses a Postgres enum type.
- `#[derive(morm::PgDomain)]`: an existing column uses a domain, such as `email` over `text`, and you want its constraints checked on every value you send.
- `#[derive(morm::PgComposite)]`: an existing column uses a composite type.
- `#[pg_type(name = "..")]`: the Postgres type's name isn't the snake_case of the Rust name, or it lives in another schema.
- `#[pg_composite(sql = "..")]`: you want a composite field's type checked against its attribute's type at compile time, such as a time field.
- `#[pg_enum(value = "..")]`: a label isn't the snake_case of the variant's name.
- `#[pg_enum(was = "..")]`: a label was renamed, and rows may still hold the old one.

## Requirements

- Rust 1.99.1 or later
- PostgreSQL 15 or later
- Behind PgBouncer: PgBouncer 1.20 or later, in transaction mode

## License

BSD-3-Clause

## Contributing

> **A green `pooler` job can have skipped a PgBouncer version.** When a version can't be installed in a run, after one retry, or its download doesn't match its pinned SHA-256, its cases are skipped, not failed, and the job writes a `::warning::` naming the PgBouncer and Postgres versions, such as `PgBouncer 1.22 skipped on Postgres 17: install failed`. Open the run's summary and read its annotations before trusting a green run. If a version was skipped, rerun the job; if it's skipped again, say so in the PR, and don't merge a change to pooler behaviour until a run has covered every version.
