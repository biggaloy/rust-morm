# Step 29, review 3 (the last review): PR #32 at `6bf52ae`

This is review 3 of step 29 (schema IR, catalog and scratch), PR #32, branch `step-29-schema-ir`, head `6bf52ae`. Under "Review cap" it's the last full review, focused on fix round 2. Scope: `git diff 06031b8 origin/step-29-schema-ir`.

**Read on `origin/main`:** `plans/reviews/step-29-review-2.md`, INDEX Decisions "Step 29's review 2", "Step 29's review 2 choices" and "Step 29's fix round 2", and `plans/briefs/step-29-fix-2.md`.

**Read on the PR branch:** R-0543, R-0546 and R-0595 (step files and `manifest.json`), the changed code, tests and workflows, and the PR body's fix round 2 section (choices 15 to 19). `plans/models/` wasn't read or run.

## Summary

**Blocks: 2 (S29-17, S29-18).** Both need only wording changes, so a focused check can close them.

- **S29-17 behaves wrongly, in a narrow case.** Step 32 is told to await the cleanup on "an error, a timeout, and Ctrl-C". R-0543 also promises a panic, and the text doesn't say how to cover one. A `makemigrations` built from R-0595 as written leaves a scratch database after a panic: I reproduced it on 18.6 and 17.11. R-0595 also doesn't name the calls or say they need one `Scratch` per run. R-0543's "which only a killed process leaves" isn't true. Nothing is lost: the sweep drops the leftover an hour later.
- **S29-18 misleads a user.** A `read_in` that is cancelled leaves `PINNED` in force in the caller's transaction, including `TimeZone = UTC` and an empty `search_path`, and its doc doesn't say so. A caller that carries on in that transaction reads timestamps in UTC and can write the wrong instants, with no error.

**Nits: 2 (S29-19, S29-20),** for `plans/backlog.md`.

**Everything else in fix round 2 is sound:**

- S29-14's pinned list covers every setting I found that changes printing. Role, database and startup values are covered. The values are restored after an error. The CI locale step is sound.
- S29-15: `finish` leaves nothing on the paths it's meant to cover.
- The sweep can't drop another live run's database, or anything that isn't a stale `morm_scratch_` database of this role.
- Choices 15 to 19 are sound.
- CI is green on both runs, and every checker is clean on the PR head and on the head merged with `origin/main`.

**Is PR #32 ready to merge?** Not yet. S29-17 and S29-18 need a wording-only fix and a focused check. After that, nothing holds it back.

## Fix round 2, finding by finding

All of this ran on throwaway Postgres 18.6 and 17.11, built from the PR head:

- **18.6:** `cargo test -p morm-migrate --all-features`.
- **17.11:** `--no-default-features --features postgres-tests`.

Both passed: unit 7, `catalog` 10, `scratch` 9, `tls` 1. The probes below lived in an uncommitted test file.

### S29-14: fixed

**The pinned list is complete for what the catalog functions print.**

- **Settings beyond `PINNED`:** on 18.6 and 17.11, I made a table with `money`, `numeric`, `float8`, `xml` (with and without a declaration), `date`, `time`, `timetz`, `tsvector`, `float8[]` and `point` defaults. I also made a view holding `to_char(.., '9G999D9')`, `XMLSERIALIZE(DOCUMENT ..)`, `XMLELEMENT(.., bytea)`, a `regconfig` constant and a one-argument `to_tsvector`. I printed every default and the view with the `PINNED` values, then again after setting:
  - `lc_numeric` and `lc_time` to `de_DE.UTF-8`;
  - `xmlbinary = hex` and `xmloption = document`;
  - `default_text_search_config = german`;
  - `timezone_abbreviations = India`.

  The output was byte-identical. These settings change only input, evaluation or `to_char`, never how a stored constant or expression prints.
- **`money`:** it follows `lc_monetary` alone (`cash_out` reads only the monetary fields).
- **IntervalStyle variants:** a pin to one value covers every variant. The test checks `iso_8601`.
- **Name and type constants:** `regclass` and `regtype` constants print through `search_path`, which is pinned.

**`client_encoding` (choice 15's exclusion) holds for the role and the database.** With `ALTER ROLE .. SET client_encoding = 'LATIN1'`, and again with `ALTER DATABASE .. SET client_encoding = 'LATIN1'`:

- a `Connector` session shows `client_encoding = UTF8`, because the driver's startup value outranks both;
- a schema with non-ASCII names, defaults, a CHECK and a view reads equal to the tests' session.

A session that runs `SET client_encoding` itself is S29-19.

**Restoring.** `read_in` restores each setting with `set_config(.., true)`:

- when the read returns `Ok`;
- when the read returns an error while the transaction can still run.

A Postgres error aborts the transaction, which then rolls back the local values anyway. `read` runs `read_in` in a transaction of its own, so nothing outlives it. The PR's test checks the values after `read` and after `read_in`, a `SET LOCAL` among them. It checks a role and a database, each setting all nine settings otherwise, and a session setting `TimeZone`. A cancelled `read_in` is S29-18.

**The CI locale step is sound.**

- `localedef --no-archive -i de_DE -f UTF-8 de_DE.UTF-8` runs, through `docker exec`, in every job that runs `morm-migrate`'s Postgres tests:
  - ci.yml's integration job on 15 to 18, over TCP and the socket;
  - nightly's `property` and `full-chain` jobs;
  - release's `test` job.
- In each, it runs against the `postgres` service the tests reach, and before the test command.
- Without the feature, no other job runs those tests.
- `repo_policy.rs` pins `MONEY_LOCALE` in all four jobs.
- The test asserts that `SET lc_monetary` works and fails naming the command otherwise (choice 19), so a missing locale can't pass quietly. The CI runs on `6bf52ae` show it built and used on all four majors.

### S29-15 and the owner's (b): fixed

**`finish`:**

- **On the paths it covers, nothing is left.** Every guard that is dropped armed pushes its task's handle before `Drop` returns. A timeout, `select!` or a `ScratchDb` that is let go drops the future in the caller's own code, so the handle is there before any later `finish`.
- **A panicking task:** Tokio drops the future before the `JoinHandle` resolves.
- **The task drops with `FORCE`.** `finish` waits for every handle and returns the first failure as `Error::ScratchLeft` (choice 18).
- **The test** uses a current-thread runtime that times out and is dropped. It leaves nothing with `finish` and one database without it. I re-ran it on both majors.
- **Not covered:** a panic in the code that would call `finish`, which is S29-17.

**The sweep can't drop anything it shouldn't:**

- **Only this role's databases:** `datdba` must be the current role, so another role's databases are never touched, even for a superuser.
- **Only scratch names:** the name must be `morm_scratch_` and 16 lowercase hex digits.
- **Only old ones:** its time must be more than `SWEEP_AGE` behind the same server's `statement_timestamp()`. A future-dated name is negative, and kept.
- **A live run is safe.** Its database has a session on it from just after its `CREATE DATABASE` until its drop. The only gap, between `CREATE DATABASE` and the connect, is when the name's time is seconds old.
- **Races:** `DROP DATABASE` without `FORCE` refuses with 55006 (`OBJECT_IN_USE`) when any backend, a prepared transaction or a replication slot holds the database, and the sweep then skips it. Postgres's shared-object lock orders a connect against the drop, so a session that arrives after the check either keeps the database or finds it gone.
- **Ending runs:** a run that has closed its session and not yet sent its own drop can only lose a database it's about to drop with `IF EXISTS` anyway.
- **The clock:** the name and the check both use the scratch server's own clock. With a host list, each server's databases are named and swept by that server's clock.
- **Who can see the sessions:** `pg_stat_activity.datid` is visible to every role, so a non-superuser sweeper sees other roles' sessions.

The test covers old, young, future-dated, busy, another role's, non-hex and too-long names, and the busy one going once its session ends.

### Choices 15 to 19: sound

- **15:** checked under S29-14. `extra_float_digits = 1` is Postgres's default and prints the shortest exact form.
- **16:** the name keeps 16 hex digits, now the server's seconds and a 32-bit hash. A name taken twice is retried up to 5 times on `DUPLICATE_DATABASE`.
- **17 and 18:** checked under S29-15.
- **19:** matches the test helper's "nothing is skipped". Where that helper's doc should say so is S29-20.

### Changed IDs

- **R-0546:** says what the code does.
- **R-0543:** the cleanup and the sweep are built. Its last clause is S29-17.
- **R-0595:** tells step 32 to sweep at start and await the cleanup. Its list of paths and its missing names are S29-17.
- **`manifest.json`:** `text` and `block` match the step files for all three IDs.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 29 --code crates tests benches fuzz .github` | 1307 requirements, 342 test obligations, 0 problems: on the PR head, and on the head merged with `origin/main` at `c610947` |
| `check_coverage.py` (plain) | 0 problems, both trees |
| `check_step_refs.py` | 0 gaps, both trees |
| `decisions_by_step.py` | 0 gaps: 378 Decisions on the PR head, 402 merged |
| `budget.py` | 0 over the cap. Step 41 is at 177,685 on the PR head and 177,696 merged, of 180,000. |
| CI on `6bf52ae` | green: push run 51605648604 and pull-request run 51605658794. Every job passed, including integration on 15 to 18 over TCP and the socket. |
| Merge with `origin/main` (`c610947`) | clean (`git merge-tree`) |
| Merge with PR #33 (`f738ee5`) | conflicts in `ci.yml`, `repo_policy.rs` and now also `README.md`, where both add a section. Whichever merges second takes main in. |
| PR body | accurate for fix round 2: what changed, choices 15 to 19, checks, both CI runs and the local counts. Once S29-17 is fixed, "on every exit path" will match R-0595's text. |

## Findings

### S29-17: blocks (behaves wrongly, narrowly; wording only). R-0595 leaves out a panic, and R-0543 says only a kill leaves a database

- **ID:** R-0595 (step 32), R-0543 (step 29)
- **File:** `plans/plan-approved/steps/32-proof-files.md`, `29-schema-ir.md`, `tools/manifest.json`
- **What's wrong:**
  - **A panic isn't covered.** R-0543 says `makemigrations` drops each temporary database "also after an error, a cancel or a panic, through a cleanup it awaits before it exits". R-0595, which step 32 builds from, lists only "an error, a timeout, and Ctrl-C". In a `#[tokio::main]` body, a panic unwinds out of `block_on`: the guard spawns its drop, then the runtime is dropped and cancels it, and no code is left to await `finish`. To await it after a panic, `makemigrations` must run its work in a spawned task, await the `JoinHandle` (which catches the panic), and then await `finish`. Nothing tells step 32 that.
  - **The calls aren't named.** R-0595 says "step 29's sweep" and "step 29's scratch cleanup", but not `Scratch::sweep()` and `Scratch::finish()`. Nor does it say that `finish` only waits for drops that came from the same `Scratch`, so one `Scratch` must serve the whole run.
  - **R-0543's last clause isn't true.** "Which only a killed process leaves" is wrong. A panic outside a task leaves one, as does a drop that failed (`Error::ScratchLeft`), or a caller that never awaits `finish`.
- **Evidence:** on 18.6 and 17.11, a current-thread runtime ran `select!` over `chain_schema` (a 3 s `pg_sleep` migration) and a 500 ms sleep that panics, and was then dropped, as `main` unwinding drops it. Four seconds later, `pg_database` held one `morm_scratch_*` database owned by the probe's role (`morm_scratch_6b2d31dc6c5dbc2d` on 18.6, `morm_scratch_6b2d32096e500465` on 17.11). The same work in `tokio::spawn`, with its `JoinHandle` awaited and then `scratch.finish()`, left none on either.
- **Effect:** a `makemigrations` that panics leaves a temporary database on the scratch server until a later run's sweep, an hour or more later. Nothing is lost, but it contradicts R-0543.
- **Fix (wording):** in R-0595, say:
  - `makemigrations` calls `Scratch::sweep()` at start;
  - it runs its work in a task it awaits, through one `Scratch`;
  - it awaits `Scratch::finish()` before it exits on every path: an error, a timeout, a panic, which the task's handle catches, and Ctrl-C, for which it installs a handler.

  In R-0543, replace "which only a killed process leaves" with "which a killed process, or a drop that failed, leaves". Update `manifest.json`'s `text` and `block` for both.

### S29-18: blocks (misleads a user; wording only). A cancelled `read_in` leaves `PINNED` set in the caller's transaction

- **ID:** R-0546
- **File:** `crates/morm-migrate/src/catalog.rs` (`read_in`'s doc)
- **What's wrong:** `read_in` sets `PINNED` with `set_config(.., true)` and restores them after the read. When its future is dropped (a timeout, a `select!`), the restore never runs. The caller's transaction then keeps all nine pins until it ends:
  - `search_path = ''`;
  - `TimeZone = UTC`;
  - `DateStyle = ISO, MDY`;
  - and the rest.

  The doc says the settings are "the same afterwards as before, also when the read fails while the transaction can still run a statement", and is silent on a cancel. A caller that times out a fingerprint read and carries on in the same transaction then reads every `timestamptz` in UTC. It also writes every zone-less timestamp text it sends as UTC, so it stores other instants than it meant, with no error.
- **Evidence:** on 18.6 and 17.11, in a transaction with `SET LOCAL DateStyle = 'SQL, DMY'`, I ran `read_in` under a timeout of 200 µs to 8 ms. Each time it was cut off, `current_setting('search_path')` read `''` and `DateStyle` read `ISO, MDY` afterwards. The only exception was the 200 µs cut on 18.6, which landed before the pins were sent.
- **Fix (wording):** `read_in`'s doc says a cancel leaves `PINNED` in force in the transaction until it ends, so a caller that cancels it rolls the transaction back. Also say it in the "use this when" line for `read_in`. No code change is needed. A savepoint wouldn't help, since a cancel leaves that open too.

### S29-19: nit. A session that sets `client_encoding` itself makes the reader panic

- **ID:** R-0546 (choice 15)
- **File:** `crates/morm-migrate/src/catalog.rs` (`qualified`, `char_at` and the reader's other `row.get` calls)
- **What's wrong:** choice 15 holds for a role or database setting (see above). A session that runs `SET client_encoding = 'LATIN1'` and then reads a schema with a non-ASCII name panics at `catalog.rs:180` ("error deserializing column 2") instead of returning an error. Every text query on that session breaks the same way, so this is a driver limit, not a wrong read.
- **Evidence:** 18.6 and 17.11, `probe_client_encoding`: the role and database cases read equal, and the session case panics.
- **Fix:** add `("client_encoding", "UTF8")` to `PINNED`, as a session may set it, or have the reader use `try_get` and return `Error::Postgres`. Or say in choice 15 that a session must leave it as the driver set it.

### S29-20: nit. The test helper's list of what the server needs leaves out `de_DE.UTF-8`

- **ID:** R-0546 (choice 19)
- **File:** `tests/src/lib.rs` (module doc)
- **What's wrong:** the doc lists everything the test server needs (`MORM_TEST_SPACE_LOCALE`, `MORM_TEST_RESTART` and so on). It doesn't say that step 29's reader test needs a `de_DE.UTF-8` locale where the server runs. A contributor finds out only from the test's failure message. With no `MORM_TEST_DSN`, the helper's own throwaway server relies on the host having that locale.
- **Fix:** add a line naming the locale and the `localedef` command.

## Cleanup

- Two throwaway servers, Postgres 18.6 and 17.11, ran with their data under `.claude/scratch/` in this worktree and their sockets under `~/.claude/scratch/r29c/`. Both were stopped and deleted, with every database the probes left.
- `CARGO_TARGET_DIR` was inside the worktree's scratch and was deleted.
- The probe file, `crates/morm-migrate/tests/zz_review3_probe.rs`, was never committed and was deleted.
- Nothing was pushed to the PR branch.
