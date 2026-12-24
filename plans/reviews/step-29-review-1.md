# Step 29, review 1 (deep): PR #32 at `7515bfa`

This is the independent review of step 29 (schema IR, catalog and scratch): PR #32, branch `step-29-schema-ir`, head `7515bfa`. It covers the whole PR (`git diff origin/main...origin/step-29-schema-ir`).

**Read on the PR branch:**
- `rules.md`
- `contracts.md`
- `steps/29-schema-ir.md`
- its "Reads" list: `10-config.md` and `33-execution.md`

**Read on `origin/main` (`7640b25`, then `fc75847`):**
- INDEX's "Step 29 built (2026-12-24)"
- INDEX's step 09 entries on R-0545, from "Step 09's check 6 choices" to "Step 09's focused check 8 and merge"
- the PR body

To answer the brief's questions on choices 2, 5 and 8, I also read the parts of `30-schema-diff.md`, `32-proof-files.md` and `39-safe-forms.md` that name fingerprints, the migration files and column order. `plans/models/` wasn't read or run.

## Summary

**Blocks: 9 (S29-1 to S29-9).** Two of them, S29-5 and S29-6, are design questions for the owner.

- **S29-1 behaves wrongly (R-0545):** an `E'..'` string followed by a newline and `'..'` is one escape string to Postgres. The check reads the second part as a standard string. A default built this way passes the check and adds a column to database B. Shown on 18.6 and 17.11.
- **S29-2 behaves wrongly and misleads (R-0528, R-0546):** `REVOKE EXECUTE ... FROM PUBLIC` on a function, or `REVOKE USAGE ... FROM PUBLIC` on a type, reads the same as the default ACL. So a schema with the revoke and one without it read equal.
- **S29-3 behaves wrongly (R-0546):** a grant's object is written as unquoted text joined with dots. So `a."b.c"` and `"a.b".c` give the same grant, and two schemas that differ only in which table is granted read equal.
- **S29-4 behaves wrongly (R-0543, R-0544, R-0545):** a temporary database is dropped only by an explicit `drop()`. If a `chain_schema` or `models_schema` call is cancelled, panics, or a `ScratchDb` is dropped without `drop()`, the database is left on the scratch server.
- **S29-5 behaves wrongly; design question (R-0544, choice 5):** the replay runs each migration's up SQL as one script. A chain holding a `no-tx` step, such as `CREATE INDEX CONCURRENTLY`, fails to replay. No step's text says who reads `morm-migrations/` and replays it step by step.
- **S29-6 misleads; design question (R-0528 against R-1174):** on Postgres 18 a `NOT NULL ... NOT VALID` sets `attnotnull`. So a column that can still hold NULLs reads as `not_null: true`, the same as a validated one.
- **S29-7 behaves wrongly (R-0546):** the reader's schema filter uses `LIKE 'pg\_temp\_%'`. On a session with `standard_conforming_strings = off` the backslashes are dropped. A user schema such as `pgxtempxfoo` is then skipped.
- **S29-8 test gap (R-1183, T-0259):** no test shows that a partition's held key under another name, such as `p3_other`, doesn't match a declared `pk`. The ATTACH case uses a key already named `p2_pkey`, so it can't show the name taken over.
- **S29-9 wrong tag (T-0298):** `lib.rs`'s config test is tagged T-0298, which it doesn't exercise.

**Nits: 3 (S29-10, S29-11, S29-13),** for `plans/backlog.md`.

**Owner question that doesn't hold up PR #32: S29-12.** It concerns who computes `meta.json`'s fingerprints, in steps 32 and 33.

**Is PR #32 ready?** No.
- S29-1 to S29-4 and S29-7 to S29-9 need the fix round.
- S29-5 and S29-6 need the owner's answers first.
- CI is green and every checker is clean.
- The branch merges cleanly with `origin/main` (`fc75847`) and with step 56's PR #33.

## What was checked and holds

### Built as written and tested on real servers

- **R-1174:** the reader leaves out every constraint with `coninhcount > 0` or `conparentid <> 0`, every index with a parent in `pg_inherits`, and every trigger with `tgparentid <> 0`. It never reads `contype = 'n'`. A partitioned table's `ON ONLY` is read as `ON`, with the index name quoted as `pg_get_indexdef` quotes it. Each part of T-0259 is in `what_a_child_or_a_partition_holds_reads_once_on_its_parent`, apart from S29-8.
- **R-1183:** a partition records the key it holds (`HeldKey`), with the parent and the parent's key. `Table::key_matches` follows R-1183's rule: the same columns, the same order and the same name match, a model with no `pk` matches, and anything else is compared as on a plain table.
- **R-1187 and T-0265:** a partition's column always reads with no identity. The parent's reads with its sequence's options. All of these are covered: `PARTITION OF`, `ATTACH` of a table with no identity, a partition of a partition, `ADD GENERATED` after the partitions exist, `DETACH`, and a `bare` model with `pk` matching.
- **R-0986:** labels come from `pg_enum` by `enumsortorder`. `read_in` works inside a transaction after `ADD VALUE`, where `enum_range` fails. A swap to the same labels reads equal.
- **R-0528 and R-0546:** every object kind R-0528 lists is read through `pg_get_*` and `format_type`, with `search_path` empty. The objects of `_morm`, of Postgres's own schemas and those an extension owns are left out. `read_in` puts the caller's `search_path` back. Apart from S29-2, S29-3, S29-6 and S29-7, I found no object kind or attribute that two databases built differently would read the same.
- **R-0545:** each default is wrapped as `DEFAULT (` + text + `\n)`. The session sets `standard_conforming_strings = on` before any DDL. The default check runs before anything is written. Every case R-0545's own test names passes. I checked the lexer against Postgres's `scan.l` for:
  - nested comments;
  - `--` ending at `\r` or `\n`;
  - dollar-quote tags, including a mismatched inner tag;
  - `$` inside identifiers;
  - `U&` strings and quoted names;
  - `B'`, `X'` and `N'` strings;
  - a number followed by a letter, which Postgres 15 and later refuse as trailing junk.

  All of these hold. The one gap is S29-1.
- **R-0918:** a role with `NOCREATEDB` gets `Error::ScratchRefused`, naming `CREATE DATABASE`, the server's `permission denied` and `scratch_url`.
- **R-1286 and T-0327:**
  - rustls and tokio-rustls are plain dependencies, behind no feature;
  - the connector loads only for a TCP host whose `sslmode` isn't `disable`;
  - a socket host gets `SslMode::Disable`;
  - the refusal for a server with no TLS names the host and the README notice, as `morm`'s does;
  - the test covers every case T-0327 names.
- **The end-to-end check** passes. It doesn't show the column-order claim (S29-10).
- **Local run:** `cargo test -p morm-migrate --all-features` and `--no-default-features --features postgres-tests` each passed on throwaway Postgres 18.6 and 17.11: unit 7, `catalog` 4, `scratch` 5, `tls` 1.

### CI

Both runs of `7515bfa` are green: push run 51554115006 (attempt 2) and pull-request run 51554125860. The PR body names only the push run (S29-10).

In run 51554125860, the integration job ran the migration suite on 15 to 18, over TCP and over the socket, with both feature sets (unit 7, `catalog` 4, `scratch` 5, `tls` 1 each). The `cargo tree ... | grep -q "rustls v"` step passed.

### Workflows and policy tests

- **`ci.yml`:** the new commands, their `covers:` tags and the `cargo tree` check are right.
- **`nightly.yml`:** the `property` job and `full-chain` have the socket volume and `MORM_TEST_TCP`/`MORM_TEST_SOCKET` the tests need.
- **`release.yml`:** the `test` job already had them.
- **`repo_policy.rs`:** it pins each new command in its job.
- **`ALLOWED_DEPS`:** it lists `tokio`, `rustls` and `tokio-rustls` for `morm-migrate`. The dev-only crates (`morm-tests`, `rcgen`) aren't among the normal dependencies.
- **`--all-features`:** `morm-migrate` has no default features, so `--all-features` and `--no-default-features --features postgres-tests` build the same thing today. That still meets T-0327.

### The agent's own choices

| Choice | Verdict |
|---|---|
| 1 | Sound. `morm-migrate` can't use `morm::Error`, and its `Connect` carries the same message, built the same way. |
| 2 | Sound for step 29, since no step 29 requirement needs column order. Step 39's R-1064 does need it (S29-13). |
| 3 | Ownership out of the IR: sound, since R-0528 lists grants, not owners. But leaving out the owner's entries while reading only explicit ACLs hides `REVOKE ... FROM PUBLIC` (S29-2). |
| 4 | Sound. No step's text reads or changes an extension's version, and scratch's default version can differ from production's. |
| 5 | Not sound as built (S29-5). Step 32 owns the files (R-0595) and `makemigrations`, but neither step 32's nor step 33's text says it reads `morm-migrations/` and replays it. Replaying up SQL as one script can't run a `no-tx` step. |
| 6 | Sound until a manifest has type entries. |
| 7 | Sound. It's the same pattern as `morm-tests`' features. The feature needs a "use this when" line (S29-11). |
| 8 | Sound for step 29. The IR holds labels in order with no OID or sort position, which is all R-0986 asks. Step 33's text owns the fingerprint: R-0600, and R-1176's "Fingerprints are built from the reader's IR". But `meta.json`'s `schema_before` and `schema_after` are written by step 32's `makemigrations` (R-0595), which runs before step 33, and no step says how it computes them (S29-12, an owner question that doesn't hold up PR #32). |

### Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 29 --code crates tests benches fuzz .github` (PR head, and the tree merged with `fc75847`) | 1307 requirements, 342 test obligations, 0 problems |
| `check_coverage.py` (plain) | 0 problems |
| `check_step_refs.py` | 0 gaps |
| `budget.py` | 0 over the cap. Step 41 is at 179,953 on the PR head and 179,964 merged with `fc75847`, of 180,000. |
| `decisions_by_step.py` | 0 gaps (388 Decisions merged) |
| Merge with `origin/main` (`fc75847`) | clean (`git merge-tree`). The PR changes nothing under `plans/`. |
| Merge with PR #33 (`step-56-enum-types`) | clean |

### README notices and "use this when" lines

- **README notices:** the PR silences no check and stops no developer, so it needs no new notice. The `sslmode` refusal names the existing notice.
- **"Use this when" lines:** they're listed for the main calls, but several new public calls have none (S29-11).

## Findings

### S29-1: blocks (behaves wrongly). An `E'..'` string's continuation passes the default check and reaches past its column

- **ID:** R-0545
- **File:** `crates/morm-migrate/src/default_text.rs` (`check`, `string`)
- **What's wrong:** Postgres's lexer joins two string parts separated by whitespace that holds a newline (`{quotecontinue}`; `--` comments may sit in it too). The joined part stays in the state the string started in: after `E'..'`, the next `'..'` is read with backslash escapes, so `\'` doesn't end it. `check` reads every `'..'` it meets outside a word as a standard string, so it closes the second part early. Everything Postgres reads as code after that, the check reads as inside a string.
- **Evidence:** the default `E'a'` + newline + `'\' '), y int DEFAULT (2 -- '`, on a `text` column, with a later `integer` column:
  - `check` accepts it, and `Scratch::models_schema` builds the table;
  - reading it back gives the columns `["a", "b", "y"]`;
  - this is the same on Postgres 18.6 and 17.11, through the library;
  - in `psql`, with `standard_conforming_strings = on`, the same DDL creates columns `a`, `y` and `b` on both versions.

  So a model's default adds a column to database B, and the IR built from the models is wrong.
- **Fix:** when a string closes, look ahead as Postgres does:
  1. skip spaces and tabs, then a newline;
  2. skip further whitespace and `--` comments, each ended by a newline;
  3. if a `'` follows, carry on in the same string mode (escape mode after `E'`).

  Add this default to the unit cases and to `BAD_DEFAULTS`. With the fix it's refused, because it closes a parenthesis it didn't open. Add a case with a `--` comment between the two parts.

### S29-2: blocks (behaves wrongly and misleads). `REVOKE ... FROM PUBLIC` is invisible

- **ID:** R-0528, R-0546
- **File:** `crates/morm-migrate/src/catalog.rs` (`grants`)
- **What's wrong:** the reader explodes the stored ACL as it is, and leaves out every row whose grantee is the owner. A function or type with the default ACL (`proacl`/`typacl` null) gives PUBLIC `EXECUTE` or `USAGE`, but has no rows. After `REVOKE ... FROM PUBLIC`, the ACL becomes `{owner=X/owner}`, and its only row is the owner's, which is left out. So both read as no grants. The same happens on any object when the owner's own privileges are revoked. A migration must change these, so two schemas that differ read equal. Scratch would also never show a model's revoke as drift against a live database.
- **Evidence:** two scratch databases, each with `f()` and an enum `e`; the second also runs `REVOKE EXECUTE ON FUNCTION f() FROM PUBLIC; REVOKE USAGE ON TYPE e FROM PUBLIC`. `catalog::read` gives equal schemas on 18.6 and 17.11. The only grant in each is `public`'s schema USAGE. In `psql`, `proacl` is null for one function and `{postgres=X/postgres}` for the other, and both give 0 rows under the reader's filter.
- **Fix:** explode `coalesce(acl, acldefault('<f|T|r|s|n>', owner))`, so the defaults are explicit. Then record the owner's own entry in a form that doesn't name the role, such as grantee `OWNER`, when it differs from `acldefault`'s owner entry. That keeps choice 3's point, that the owner differs between scratch and live. Test: the revoke alone reads differently from the default, for a function and for a type.

### S29-3: blocks (behaves wrongly). A grant's object text is ambiguous

- **ID:** R-0546 (the brief's "objects in schemas with odd names, quoted names")
- **File:** `crates/morm-migrate/src/catalog.rs` (`grants`, `n.nspname || '.' || c.relname` and the column and routine forms)
- **What's wrong:** names are joined unquoted with `.`, so different objects give the same `Grant::object`.
- **Evidence:** both databases hold schemas `a` and `"a.b"` and tables `a."b.c"` and `"a.b".c`. One grants SELECT on `a."b.c"`, the other on `"a.b".c`. `catalog::read` gives equal schemas on 18.6 and 17.11. A column grant on table `t` column `"a.b"` and one on table `"t.a"` column `b` collide the same way. No test uses a quoted or odd name anywhere in the reader.
- **Fix:** give `Grant` structured fields: a `QualifiedName`, a column `Option<String>` and a routine's arguments. Or build the text with `quote_ident` on each part. Add a test with schemas and tables whose names hold `.`, `"`, a space and capitals, covering a grant, a column grant, a partitioned table's index (`without_only`) and a trigger.

### S29-4: blocks (behaves wrongly). A temporary database survives cancellation, a panic, or a dropped `ScratchDb`

- **ID:** R-0543, R-0544, R-0545
- **File:** `crates/morm-migrate/src/scratch.rs` (`Scratch::create`, `chain_schema`, `models_schema`, `ScratchDb`)
- **What's wrong:** only `ScratchDb::drop(self)` drops the database, and `ScratchDb` has no `Drop` guard. These all leave a `morm_scratch_*` database on the scratch server:
  - a cancelled `chain_schema` or `models_schema`, such as `makemigrations` under a timeout or Ctrl-C in an async caller;
  - a panic between `create` and `drop`;
  - a caller that drops a `ScratchDb` it got from the public `Scratch::create()`;
  - cancellation between `CREATE DATABASE` and the end of `create`.

  Errors are handled, but nothing tests that either.
- **Evidence:** `tokio::time::timeout(500ms, scratch.chain_schema(&[a migration running pg_sleep(3)]))` left one `morm_scratch_*` database five seconds after the timeout, where there were none before, on 18.6 and on 17.11.
- **Fix:**
  - Give `ScratchDb` a `Drop` that, when `drop()` wasn't called, sends `DROP DATABASE ... WITH (FORCE)` on its admin session. That could be a task spawned on the current runtime, or a guard holding the admin client. Close the scratch session first.
  - Arm the guard in `create` right after `CREATE DATABASE` succeeds.
  - Tests:
    - a cancelled `chain_schema`;
    - a cancelled `models_schema`;
    - a `ScratchDb` dropped without `drop()`;
    - a failed replay;
    - a refused default.

    Each leaves no `morm_scratch_*` database of its own. Wait for the guard's task to finish.

### S29-5: blocks (behaves wrongly; design question for the owner). The replay can't run a real chain, and no step says who reads it

- **ID:** R-0544 (choice 5)
- **File:** `crates/morm-migrate/src/scratch.rs` (`ChainMigration`, `ScratchDb::replay`). Plan: `32-proof-files.md`, `33-execution.md`.
- **What's wrong:** `replay` runs each migration's `up` with one `batch_execute`, which is one implicit transaction. R-0595's `up.sql` is split into `-- morm:step tx | no-tx | batch` steps. A `no-tx` step, such as `CREATE INDEX CONCURRENTLY`, can't run inside a transaction block, so replaying a chain holding one fails.

  Choice 5 leaves reading `morm-migrations/` to "a later step". That fits the order of the plan: step 32 owns the file format (R-0595) and `makemigrations`. But neither step 32's nor step 33's text says that `makemigrations` reads `morm-migrations/` and replays it into database A, or how the steps are run on scratch. So R-0544 has no owner for the folder, and the replay's shape is a design choice the step files don't settle.
- **Evidence:** `psql -c "CREATE TABLE cic (a int); CREATE INDEX CONCURRENTLY cic_a ON cic (a);"` (one simple query, as `batch_execute` sends) fails on 18.6 with `CREATE INDEX CONCURRENTLY cannot run inside a transaction block`. Searching step 32's and step 33's text for "replay", "database A" and "read ... chain" finds nothing.
- **Options:**
  - **(a)** Step 29's replay takes each migration as its steps, each with its kind. It runs each `tx` step in its own transaction and each `no-tx` step's statement on its own. Step 32's text gains a line saying `makemigrations` reads `morm-migrations/` (R-0595's layout), splits each `up.sql` at its step markers, and replays the chain through it.
  - **(b)** Keep `ChainMigration` as one script, but write into step 32's text that it passes each step as its own `ChainMigration`. Step 29 then adds only a test that a `no-tx` statement replays when given on its own.
- **Recommendation:** (a). The replay then runs a migration as `migrate` would, and step 29's own test can replay a chain holding a `CREATE INDEX CONCURRENTLY` step. Either way, the owner's answer goes into step 32's text, since it's step 32's `makemigrations` that reads the folder.

### S29-6: blocks (misleads; design question for the owner). A `NOT VALID` NOT NULL on Postgres 18 reads as a validated one

- **ID:** R-0528 ("constraints (including deferrable and validated state)") against R-1174 ("Nullability stays a column's, read from `attnotnull` on every version")
- **File:** `crates/morm-migrate/src/catalog.rs` (`columns`), `crates/morm-migrate/src/schema.rs` (`Column::not_null`)
- **What's wrong:** Postgres 18 can add a NOT NULL as `NOT VALID`. It sets `attnotnull = true` while the column may still hold NULLs; only the `pg_constraint` row's `convalidated` tells them apart. Reading `attnotnull` alone, as R-1174 says, gives `not_null: true` for both. A live table where someone added the constraint by hand would then show no drift against a model that declares the column NOT NULL. `makemigrations` would never write the `VALIDATE CONSTRAINT` the column still needs, and the plan would tell the user the column holds no NULLs. Step 29 built what R-1174 says, so this is a gap between two requirements, not a build error.
- **Evidence:** on 18.6, `CREATE TABLE nn (a int, b int); ALTER TABLE nn ADD CONSTRAINT nn_a_not_null NOT NULL a NOT VALID; ALTER TABLE nn ALTER COLUMN b SET NOT NULL;` gives:
  - `a`: `attnotnull = t`, `convalidated = f`;
  - `b`: `attnotnull = t`, `convalidated = t`.
- **Options:**
  - **(a)** The column records whether its NOT NULL is validated, read from the `contype = 'n'` row's `convalidated` on 18, and always validated on 15 to 17. The NOT NULL rows still aren't objects of their own, as R-1174 says. R-1174's sentence gains "and, on 18, whether it's validated".
  - **(b)** Keep R-1174 as it is. Step 33's preflight refuses, with exit code `2`, a managed column whose NOT NULL isn't validated, naming `ALTER TABLE ... VALIDATE CONSTRAINT`.
- **Recommendation:** (a). The IR then reads two schemas that differ as different, which is what R-0528 asks of validated state, and the diff can plan the `VALIDATE`.

### S29-7: blocks (behaves wrongly). The schema filter skips a user schema when `standard_conforming_strings` is off

- **ID:** R-0546 (the brief's "objects in schemas with odd names")
- **File:** `crates/morm-migrate/src/catalog.rs` (`USER_NS`)
- **What's wrong:** `n.nspname NOT LIKE 'pg\_temp\_%'` relies on the session reading `'pg\_temp\_%'` as a standard string. The reader never sets `standard_conforming_strings`. On a live database, or a scratch role, where it's off, Postgres reads `\_` as `_`, and the pattern's `_` matches any character. So a user schema named like `pgxtempxfoo`, `pg1temp2...` or `pgxtoastxtempx...` is left out of the IR, and the diff would create it again. Database B sets the setting on for its own session, but databases A and the live one don't.
- **Evidence:** on 18.6, after `SET standard_conforming_strings = off` (a separate statement), `SELECT 'pgxtempxfoo' LIKE 'pg\_temp\_%'` returns `t`, with Postgres's `nonstandard use of escape` warning.
- **Fix:** in `read_in`, set `standard_conforming_strings` to `on` locally beside `search_path`, and restore it afterwards. Or write the filter with no backslashes: `left(n.nspname, 8) <> 'pg_temp_' AND left(n.nspname, 14) <> 'pg_toast_temp_'`. Test: a role whose sessions have the setting off reads a schema named `pgxtempxfoo`.

### S29-8: blocks (test gap). R-1183's "differs in its name" isn't tested, and T-0259's take-over name can't be told from Postgres's

- **ID:** R-1183, T-0259
- **File:** `crates/morm-migrate/tests/catalog.rs`
- **What's wrong:** R-1183 says a declared `pk` that differs from the held key "in its columns or its name" doesn't match. It also says a key held as `p3_other` or `p5_pkey1` is drift until it's renamed. The tests cover different columns (`P1_OTHER`, `P1_ORDER`), but not a different name. T-0259 asks that a partition record "the name its own key had when `ATTACH PARTITION` took it over". `p2`'s own key is already `p2_pkey`, the name Postgres would give it anyway, so the test can't tell the take-over from Postgres's naming. `rules.md` asks for a test for each rule a requirement holds.
- **Fix:**
  - Attach a partition whose own key on `(id, k)` is named `p4_other`. Check that its `held_key.name` is `p4_other`, and that a model with `pk = ["id", "k"]` (scratch names it `p4_pkey`) doesn't match.
  - Add a `p5_pkey1` partition beside a relation named `p5_pkey`.
  - After `RENAME CONSTRAINT p4_other TO p4_pkey`, check that the model matches.

### S29-9: blocks (wrong tag). `lib.rs`'s config test is tagged T-0298

- **ID:** T-0298
- **File:** `crates/morm-migrate/src/lib.rs` (`the_engine_refuses_the_file_the_app_refuses`)
- **What's wrong:** T-0298 asks that `Db::connect` and `connect_as` return `Error::Config` for `timezone` in `[database]`, `[database.migration]`, `[pool]` and a profile. It also asks that `morm-admin` stop with the same message, and that a session report `TimeZone` as UTC. This test does none of that: it checks `timezone` in `[migrations]` through `morm-migrate`'s loader. Its other tags fit: T-0322 names `morm-migrate`'s config load, and R-1275 and R-1235 name `morm-core`'s shared refusal.
- **Fix:** drop `T-0298` from the tag, then re-run both forms of the coverage checker. T-0298 is covered by step 10's own tests.

### S29-10: nit (records). PR body

- **File:** PR #32's body; the doc comment on `chain()` in `crates/morm-migrate/tests/scratch.rs`
- **What's wrong:**
  - "CI" names only the push run (51554115006). The pull-request run 51554125860 is green too.
  - Choice 8 sits under "New dependencies" as a stray "8.".
  - "the second migration adds a column the model declares in the middle" isn't true: `ORDER` declares `note` last, and the chain adds it last. So the end-to-end check doesn't show that column order doesn't matter. Choice 2 rests on that claim, though the IR keys columns by name, so it holds by construction.
- **Fix:**
  - Name both runs.
  - Move choice 8 into "My own choices".
  - Either put `note` before `total` in `ORDER`'s columns, so the claim is shown, or reword the claim.

### S29-11: nit (records). Missing "use this when" lines

- **File:** PR #32's body ("New public calls")
- **What's wrong:** these new public items have no line:
  - `morm_migrate::load_config()` and `load_config_from(file, env)`;
  - `connect::Session::{client, client_mut, tls, close}`;
  - `scratch::ScratchDb::{name, session, session_mut, admin}`;
  - `Connector::connection`;
  - `schema::HeldKey::new` and `QualifiedName::new`;
  - the opt-in cargo feature `postgres-tests`.
- **Fix:** add a line for each, for step 50's table. For example:
  - `load_config()`: you use the engine as a library and want the same `morm.toml` the app reads;
  - `postgres-tests`: never in an app; it runs `morm-migrate`'s own tests on a real server.

### S29-12: owner question (doesn't hold up PR #32). Who computes `meta.json`'s fingerprints

- **ID:** R-0595 (step 32), R-0600 and R-1176 (step 33), R-0986 (step 29)
- **File:** plan, `32-proof-files.md` and `33-execution.md`
- **What's wrong:** step 33 owns the fingerprint gates. R-1176 says fingerprints are built from the reader's IR, and R-0600 says what they cover. But `schema_before` and `schema_after` in `meta.json` are written by `makemigrations`, step 32's (R-0595). Step 32 depends on 31 and runs before 33, and its text never says how it computes them. Step 29's choice 8 is right to leave the hash out. This is a gap between steps 32 and 33, found while answering the brief's question on choice 8.
- **Recommendation:** write into step 32's text that `makemigrations` computes `schema_before` and `schema_after` as R-0600 and R-1176 say. Then step 33 reads `32-proof-files.md` for the function, or the function moves to step 32 and step 33 uses it. Add step 32 to step 33's Reads list, or the reverse, as `check_step_refs.py` requires. It's a nit for PR #32, since nothing in step 29 changes.

### S29-13: nit (records, for step 39). Column order isn't in the IR, and step 39 needs it

- **ID:** R-1064 (step 39), choice 2
- **File:** `crates/morm-migrate/src/schema.rs` (`Table::columns`, a `BTreeMap`)
- **What's wrong:** nothing in step 29 needs column order. Step 39's R-1064 builds objects in a scratch database "in the live table's column order", which the IR can't give. If step 39 adds the order to `Table`, the derived `PartialEq` would start failing the chain-against-models equality, since a chain can only add a column last.
- **Fix:** none in step 29. The backlog entry should tell step 39 to read the order from `pg_attribute` itself, or to keep it in the IR as data that `PartialEq` and `matches` don't compare.

## Cleanup

- Two throwaway servers, Postgres 18.6 and 17.11, ran under `.claude/scratch/` in this worktree, with sockets under `~/.claude/scratch/r29s/`. They were stopped and deleted.
- `CARGO_TARGET_DIR` was inside the worktree's scratch and was deleted.
- A local probe test (`crates/morm-migrate/tests/zz_review_probe.rs`) was never committed and was deleted.
- Nothing was pushed to the PR branch.
