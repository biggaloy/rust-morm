# Step 15 focused check 4 (fix 3): PR #40, head `2f623d9`

Independent checker; I didn't write the step or the fix. Scope: `git diff ffb7e930 origin/step-15-reads` without what the merges of `main` brought in. Read against `plans/reviews/step-15-check-3.md`, INDEX Decisions "Step 15's focused check 3" and "Owner answers (2027-01-01)", `plans/briefs/step-15-fix-3.md` and the PR body's fix round 3 section (choices 38 to 45 and the open question). `plans/models/` was not read or run.

**Verdict: not ready to merge.** S15-19 to S15-27 are fixed as decided: I found no read that hangs, in any mode. But the new prepare-then-run path breaks things that worked at `ffb7e93` when a PgBouncer keeps prepared statements. Six findings block: S15-28 to S15-31 are in code, S15-32 and S15-33 in text. Choice 40 blocks (S15-29). One more bug, S15-36, is older than this PR and goes to the owner.

## How it was checked

- **Servers:** throwaway Postgres 15.20, 16.16, 17.11 and 18.6, each behind PgBouncer 1.20.1 and 1.26.1, with the configs in `.github/pgbouncer/` on other ports. Postgres 15 and 16 and both PgBouncers were built from their projects' tarballs, checked by SHA-256.
- **Probes:** test files of my own, never committed, run on this head and again on `ffb7e93` ("before" below).
- **Modes:** *direct* is straight to Postgres, *pooled* is `pooler = "transaction"` with the caches on, *off* is the same with both caches at 0.

## Findings

### Blocking

**S15-28 — blocks — R-0716, R-1316, README — `exec.rs` (`begin`, `transaction_run`), `lookup.rs` (`remove`)**

- **What's wrong:** with the caches off behind a PgBouncer that *does* keep prepared statements, one schema change makes raw SQL fail for good. `transaction_run` prepares the caller's text as it is, without choice 40's comment. PgBouncer answers that prepare from the server statement it planned before the change, so the run gets `0A000`, and so does its one retry.
- **Evidence** (this head on 15.20 to 18.6, before on 17.11; 1.26.1 with `max_prepared_statements = 200`, the value in `1.26.1.ini`):

  | After `ALTER TABLE .. ADD` a column | This head | Before |
  |---|---|---|
  | `SELECT * FROM t WHERE id = 1`, 10 runs | 10 fail, `0A000` | 10 right |
  | `INSERT INTO t(id) VALUES (2) RETURNING *`, 10 runs | 10 fail | 10 right |
  | The `SELECT` from a new pool | fails | right |

  - Changing a column's type does the same. 1.20.1, and 1.26.1 with `max_prepared_statements = 0`, are right.
  - It lasts until PgBouncer drops the server statement or its session, by default up to an hour.
- **The cost is wrong there too.** PgBouncer renames the statements it prepares, so morm's `DEALLOCATE "s6"` fails. Each raw run then takes six round trips, not the four the README gives, and logs an `ERROR` on the server: `prepared statement "s6" does not exist`.
- **Impact: the library behaves wrongly**, and it's a regression. The mode is easy to reach: PgBouncer 1.24 made 200 the default, so an app set up with the caches off for 1.20.1 gets here by upgrading PgBouncer. Nothing in the README or the config forbids it.
- **Fix:** end the text with a comment of its own in this mode too, and leave out of the `DEALLOCATE` the names the session doesn't list. The comment alone, tried in a scratch copy, makes every case above right (17.11); the cost stays at six until the `DEALLOCATE` changes. Add 1.26.1 with the caches off to T-0350.

**S15-29 — blocks — choice 40 — `exec.rs` (`fresh_once`)**

- **What's wrong:** each pooled unnamed run leaves one more statement in PgBouncer's per-server cache, so ordinary raw SQL pushes out the app's own cached statements. The PR says PgBouncer then only prepares them again. But if a column's type changed in between, PgBouncer prepares the new one, no `0A000` comes, and morm goes on decoding by the old description.
- **Evidence** (this head on 15.20 to 18.6, before on 17.11; 1.26.1, caches on; a cached list read, then 900 runs of `SELECT 1`, then the change, then 40 reads):

  | Change | This head | Before |
  |---|---|---|
  | `integer` to `bigint`, `i32` field | 40 fail, `error deserializing column 1` | 40 right |
  | `double precision` to `bigint`, `f64` field, value 7 | **40 return `3.5e-323`** | 40 fail with that error |

  - Raising the statement generation in the same transaction, as morm's own migrations do, gives the same results.
  - 150 raw runs, too few to fill the cache, don't trigger it.
- **Impact: the library behaves wrongly, and can return wrong data without an error.** An app that runs raw SQL loses morm's recovery from a migration. Nothing heals it, since the recovery waits for a `0A000`.
- **What else choice 40 costs,** over 60,000 raw runs on three server sessions (17.11):

  | | Start | After |
  |---|---|---|
  | The app's 50 cached statements still on a server session | 50 | 0, within the first 20,000 runs |
  | Statements on a session | 58 | 200, PgBouncer's limit |
  | Memory of a session | about 3.1 MB | about 4.2 MB, then flat |
  | PgBouncer's memory | 11.0 MB | 11.1 MB |
  | `pg_stat_statements` | | one entry; its text shows the first run's comment |
  | A cached statement's run (debug build) | 0.42 ms | 0.63 ms when it had been pushed out |

  Memory is bounded, so those costs alone wouldn't block. Before, all 50 stayed.
- **What else would work:**
  - **(a) Share the comment.** Plain raw SQL and a shape's first use end with one fixed comment, and only the retry after a stale error and `.custom_plan()` get one of their own. Tried in a scratch copy for raw SQL, it gives the "before" results in the table (17.11). An app that builds more than 200 different raw texts still pushes its statements out.
  - **(b) Make a pushed-out statement harmless,** which S15-36 needs anyway. Then choice 40 costs only a parse now and then, and can stay.
  - **Recommendation:** (a) now, and (b) for the owner with S15-36.

**S15-30 — blocks — R-0716, README, choices 39 and 40 — `exec.rs` (`fresh_once`)**

- **What's wrong:** in pooled mode the prepare and the run are two PgBouncer turns, which can reach two server sessions. If a column's type changes between them, the second session prepares the text afresh, so there is no `0A000` to retry, and the rows are decoded by the first session's description.
- **Evidence** (15.20, 16.16 and 18.6, 1.26.1; a proxy holds the run while the type changes and another session becomes the free one), raw SQL:
  - `double precision` to `bigint`: described as `float8`, read `2.08e-322`; the row holds 42.
  - `time` to `timestamptz`: read as a time of day, `3:04:05`.
  - Before, `query_typed` described and ran in one message, so this couldn't happen.
- **Impact: wrong data without an error**, but only when a change commits in the moment between the two. The README's "If a column's type changes between the two, morm does both once more" isn't true here. PR test `a_type_changed_between_the_prepare_and_the_run` runs its pooled case against Postgres itself, where both reach one session.
- **Fix:** S15-36's fix covers it. If that waits, the README must say so. Running both in one transaction would also close it, at two more round trips.

**S15-31 — blocks — choice 39 — `exec.rs` (`fresh_run`)**

- **What's wrong:** the retry assumes a `0A000` with no rows means "nothing run". A `CALL` can commit and then meet a `0A000` of its own, and morm runs it all again.
- **Evidence** (15.20 to 18.6, caches on and off; before on 17.11): a procedure inserts a row, commits, then executes an SQL-prepared statement whose table it altered. One `CALL` left two rows; before, one. The caller gets the error both times.
- **Impact: a committed write happens twice.** It's rare, since few procedures prepare SQL by name, but the fix is small.
- **Fix:** don't retry `CALL` or `DO`, or retry only when the error has no context (`where`), which an error from inside a function or procedure carries.

**S15-32 — blocks, text only — R-0393, R-0707, R-0755, R-1246, R-0677, the docs of `.custom_plan()`**

The new path isn't carried into the text around it:

- **`.custom_plan()`'s doc comment** (`reads.rs`), which users read, and **R-0393** still say it runs "through `query_typed`" with "no extra round trip". It takes two, as the README's table says.
- **R-0707:** a shape's first use runs "in one round trip". It takes two.
- **Step 14's "A fresh run", "A pending entry" and "`.retry(n)`'s later attempts"** still say `query_typed`. The first adds that behind PgBouncer the run is one "which PgBouncer never shares".
- **R-0755** rules out a per-request id in SQL, and R-1246 says its own comment is allowed because it's "not per request". Choice 40's comment is per request. Say why it's allowed there, or drop it under S15-29 (a).
- **R-0677 (step 22):** with the caches off "everything runs through `query_typed`". Raw SQL doesn't.

**S15-33 — blocks, text only — R-1316, T-0351 (step 20)**

- **What's wrong:** R-1316 puts the `DEALLOCATE`s in the message that commits the user's transaction. If one fails, the whole transaction is rolled back. That happens when the user's SQL dropped the statements itself, and on every run behind a PgBouncer that keeps prepared statements (S15-28). Step 14 guards its own transaction with the savepoint `morm_end`, and the text doesn't tell step 20 to.
- **Impact:** built as written, a correct transaction would fail at its commit.
- **Fix:** have R-1316 require the same guard, and add both cases to T-0351. The rest of R-1316 is what step 20 needs.

### Nits

- **S15-34 — nit — README, the caches-off notice:** "every read of that model" fails after a type change, but a read returns its rows on a connection where raw SQL has already met the new type (`citext`, 18.6). So the same call can work or fail by connection.
- **S15-35 — nit — small ones together:**
  - The cost table's "first two uses" is right for lists. A read through `statement_cache`, such as `get`, costs two only on its first (by reading).
  - Off mode, `;;SELECT ..` is taken for a utility, so an unknown type gives the mismatch error, not the rows.
  - Off mode, `SELECT pg_export_snapshot()` is refused, since it runs inside a savepoint.
  - `exec.rs`'s header and `Mode::Unnamed` still say unnamed runs go through `query_typed`.

### Older than this PR, for the owner

**S15-36 — step 14's code, already on `main` — cached statements behind PgBouncer**

- **What's wrong:** S15-29's failure needs no raw SQL. A cached statement also meets a server session that never prepared it whenever PgBouncer opens a new one, by default after an hour's life or ten idle minutes. PgBouncer prepares the text there, after the change, and morm decodes by the old description.
- **Evidence** (this head on 15.20 to 18.6, `ffb7e93` on 17.11; 1.26.1): a `RECONNECT` in place of the raw runs gives the same table on this head and on `ffb7e93`: `integer` to `bigint` fails 40 of 40, and `double precision` to `bigint` returns `3.5e-323` 40 of 40, with the generation raised or not.
- **Impact: wrong data without an error,** or reads that fail until the client connection is replaced. The likely case is a quiet app, whose sessions PgBouncer replaced between a migration and the next read. A server session still holding the old copy gives the `0A000` that heals the pool.
- **Options:**
  - **(a)** Cast each result column to its built type in morm's select lists, as `("n")::int4`. No round trips, and a value that no longer fits is a loud error. But it replaces R-1309's decoding by the real type for these reads, and doesn't cover raw SQL.
  - **(b)** Describe on every run. The driver has no call for it, so it needs a change there or a second round trip.
  - **(c)** Read the statement generation more often, such as when a connection has been idle. This narrows it, and misses changes made by hand.
  - **Recommendation:** (a), with a design check first. It wasn't prototyped.

## What holds

- **S15-19 and S15-21: no hang found.** In each mode, over 20,000 rows on a connection that had met no type (18.6): enums, domains over domains, arrays of domains, nested composites and arrays of them, custom ranges and multiranges, whole rows, `ROW(..)`, `citext[]`, set-returning functions, `RETURNING`, a `WITH` that writes, and `CALL` with unseen `INOUT` types. Check 3's own cases are the PR's tests, which pass.
- **Cancelled calls:** 2,000 concurrent calls a mode, most cut off after 0.1 to 9 ms. Each pool still worked, with no transaction left open and nothing counted busy.
- **S15-20, S15-22 to S15-27:** fixed. The README's cost table is true direct, pooled, and off behind 1.20.1 or `max_prepared_statements = 0`, but not in S15-28's case.
- **`wire.rs`:**
  - **Parsing:** right with the server's bytes cut into pieces of 1 to 613 bytes and the client's of at most 97, with 3 MB values. By reading, it follows message lengths, so no SQL or value can look like a lookup.
  - **A driver update:** the off-mode tests in `unnamed.rs` and `config.rs` would hang past their bound and fail if the driver looked types up another way.
  - **The connection closes:** 300 caught reads from six callers on three connections took 0.6 s. One session was left and nothing was busy.
  - **Cost:** too small to measure. In a release build on 18.6, 200,000 rows take 27.3 to 28.1 ms watched and 27.1 to 27.4 ms not, and a one-row read takes 64 µs, the same as before. In the other modes there's only a check for a watch that isn't there.
- **Choices 41 and 42:** sound. `VACUUM`, `CREATE INDEX CONCURRENTLY`, `REINDEX .. CONCURRENTLY`, `CREATE DATABASE`, `ALTER SYSTEM` and a `DO` that commits all run in every mode, and nothing leaves a transaction open.
- **Choices 38, 43, 44 and 45:** no objection. The README tells the user about 38 and 45.
- **The C2 panic's test** fails without `has_slot`, with the same panic (`held until drop`), and passes with it (17.11, 1.26.1).
- **The open question's facts are right:** raw SQL returning `citext` or `citext[]` uncast works in every mode, and a cast saves only the first lookups on a connection.

## Checks

- **Coverage:** `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain: 1316 requirements, 351 test obligations, 0 problems.
- **`check_step_refs.py` and `decisions_by_step.py`:** 0 gaps. **`budget.py`:** 0 over the cap.
- **CI on `2f623d9`:** green, push 53168450201 and pull_request 53168456925, 26 of 26 jobs each, no PgBouncer version skipped.
- **The PR's own suites, locally:** the `unnamed`, `reads`, `statements`, `config`, `stale`, `hold` and `pool` tests pass on 15.20, 16.16, 17.11 and 18.6, and so does everything the `pooler` job runs behind 1.20.1 and 1.26.1. (One run on 18.6 failed while my probes used the same PgBouncer; run alone, it passes.)
- **PR body:** accurate except choice 39's "between the prepare and the run" (S15-31), choice 40's "which PgBouncer then prepares again" (S15-29), and "raw SQL takes 4" in S15-28's case.
- **Merging:**
  - `origin/main` (`9c3fab3`, and `20f7a34` on its own), PR #41 (`67b7298`) and PR #47 (`a68c289`) merge cleanly, one after another.
  - **PR #48** (`0490a2a`) conflicts in `tests/Cargo.toml` only, on tokio's features. Keep both lists.
  - **PR #49** (`ce8374b`), after #48, conflicts in `connect.rs` and `pool.rs`, where both sides add a field or an argument. Keep both: `drive` takes `place` and `wire`, and the shutdown after a caught lookup goes before `drain(sock, limit, place)`.
  - On the tree of all of them, `cargo check --workspace --all-targets` and every plan checker pass. Regenerate `decisions_by_step.md` after merging.
  - **One test has to change too, with no conflict to show it.** PR #49's new `behind_pgbouncer_max_bounds_the_client_connections_not_the_server_processes` (`pooler.rs`) leaves the caches on in front of 1.20.1, so on the merged tree its raw SQL fails with `26000` (choice 45), and the statements it leaves behind fail `pooler_reads` after it. Set its caches to 0 when `MORM_TEST_PGBOUNCER_CACHES` is `off`, as this PR does in that file's other test.
  - **With that change** the pooler suites pass on 15.20 and 18.6, behind both PgBouncers. The `stale`, `pool`, `reads`, `unnamed`, `slow_exits`, `statements`, `hold` and `config` tests pass on 17.11 and 18.6.
  - PR #49's own review (`a0e6926`) found blockers, so its head will move. This holds for `ce8374b`.

## Not run

- Probes ran on one or two Postgres versions each, as named. The PR's own suites ran on all four.
- PgBouncer 1.19.1 and 1.22, and the standby job: CI only.
- A real network, and TLS through PgBouncer. TLS straight to Postgres is in the PR's test, which I ran.
