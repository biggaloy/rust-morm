# PR #50, review 1: cached reads never decode by an old type

Head `7c679f37`. I tested `02288f4d`; the one commit since changes only `repo_policy.rs`. Postgres 15 to 18, direct and through PgBouncer 1.26.1 (prepared statements kept and not) and 1.20.1.

**Not ready to merge: 2 findings block.** P50-1 is a code bug that reads and stores wrong values. P50-2 is a text that misleads. There are 4 nits.

The fix itself works: in none of my runs was a result decoded by an old type, apart from P50-4, which `main` has too.

## Blocks

### P50-1. A cached run behind a pooler can send a parameter as the wrong type, silently

**The library behaves wrongly: it matches wrong rows, and it stores a wrong value.** New in this PR.

`described_run` in `crates/morm/src/exec.rs` binds each value by the type this call gives it (`q.params.bind()`). The server reads it by the type the statement was prepared with. Before, `query_raw(&statement, ..)` encoded by the statement's own types and refused a value that didn't fit. So when one SQL text is used with two Rust types, the second one's bytes are read as the first one's type.

On 1.26.1 with the caches on, after the same text ran with an `i64`:

| Second call | This PR | `main`, and straight to Postgres |
|---|---|---|
| `INSERT INTO t VALUES ($1) RETURNING v`, `7.0_f64` | `Ok`, and **4619567317775286272 is stored** | error: a f64 can't be sent as int8 |
| `SELECT $1 AS a`, `5.0_f64` | `Ok`, 4617315517961601024 | the same error |
| `SELECT $1 AS a`, `i32` or `i16` | `08P01`, insufficient data left in message | works, widened |
| One value too few | the server's `08P01` | the driver's error: expected 2 parameters but got 1 |

The rows above go through the internal query entry point. The public API reaches it as well, on 15 to 18: models over one table whose field is a domain over `int8`, declared as `PgDomain(i64)` in one, `PgDomain(f64)` in another and a `String` with `sql = "\"rv_dom\""` in a third. After the first model's `.by(..).count()`, the `f64` model's gives `Ok(0)` for 7.0 where a row has 7. The `String` model's gives `Ok(1)` for `"00000007"`, by matching the row whose integer has those eight bytes. `main` returns an error for both. One of those declarations is a mistake, but the PR turns its error into wrong data.

**Fix:** when the run has a prepared statement, take each parameter's type from `prepared.params()`, and check the count before sending. I tried the types part: the errors and the widening came back as on `main`. Add a test that runs one text with `i64`, then `f64`, `i32` and a wrong count, a write included. No test notices this today.

### P50-2. "That one call … The next call works" is wrong for a pool

**It misleads a user, about a write in particular.** Text only.

The README's "Very large results" notice says one call returns `SchemaChanged` and the next works. Types met are remembered per connection, so it happens once on each connection. With 8 connections, a 20 MB result of a new enum and new server sessions, 8 of 8 calls failed, then all worked. Someone who retries a write once can get the error again, with both writes made.

**Fix:** say "once on each connection" in the README, and in R-1317's "the next call is right". `Error::SchemaChanged`'s docs say "this connection", so only their "once" needs it.

## Nits

- **P50-3. The README doesn't say what a kept result costs in memory.** The 16 MB limit is on the bytes kept, and the buffer doubles as it grows. A 15.9 MB result peaked 32.5 MB up, one over the limit 25 MB, and 12 connections at once 217 MB. Say that each connection may hold this at the same time after a migration, or reserve more tightly.
- **P50-4. "You never get a value read by an old type" has an exception.** When a composite's attribute changes type, its type number stays and the driver remembers the old attributes. A `FromSql` written by hand for it read 7 as 3.5e-323, in every mode, straight to Postgres too, and on `main`. The design's section 6 expected this without running it. morm's own composites are read as text and aren't affected. The sentence is new here, so give it the exception.
- **P50-5. No test notices when `same()` stops comparing names.** With that half removed, `pooler_types`, `pooler_reads` and the unit tests pass, and so did my runs with names swapped, since each row carries its own columns. Either test what it protects, or correct the comment that says the names count.
- **P50-6. `contracts.md`'s comment on `SchemaChanged`** now has "or behind a pooler read no result (R-1317)", which doesn't say what happened. Try "or, behind a pooler, a result couldn't be read (R-1317)".

## What I ran

**Wrong values, lost or doubled writes**
- The PR's `pooler_types` and `pooler_reads` pass on 15 to 18 behind all three setups. Its stress test passes at 25 seconds a setup on 15, 16 and 18.
- My own random run: schema changes between 13 kinds of statement (`SELECT *`, renames and swaps, `RETURNING`, views, functions, `CALL`, composites, arrays, domains, enums), each compared with a fresh direct connection. No wrong value, and every write made once. `main`'s library fails it by step 20.
- `FETCH` and `EXECUTE` in 15 spellings, comments included, are never cached. Model streams, stopped early or not, are right before and after a change, also over the limit and through TLS.
- After `DEALLOCATE ALL` or `DISCARD ALL`, also hidden in a `DO`, errors are the same as on `main`, and never another statement's result.

**Wire code**
- My fuzz against a simulated server: 200,000 random pipelines, 1.6 million followed runs, 420,000 kept and replayed. Messages were cut at random in both directions, with overlaps, errors, notices, copies and statements closed between runs. No fault.
- On real servers: `COPY` both ways, and the random run through a PgBouncer that requires TLS.

**Keep-aside**
- 30 dropped calls left nothing in memory. A cancel during it gives `57014`, and the next call works.
- A lookup that never answers ends with the caller's timeout. A refused one gives `SchemaChanged` once, then the real error, with the write made once.

**Tests, by breaking the code 16 ways**
- 14 are caught. The name comparison isn't (P50-5). Nor is the extra wake-up after a replay; I saw no hang without it, so I don't count it as a finding.
- No new test depends on a cool-down window, so none needs the stopped clock.

**Cost** matches the PR's: behind a pooler 3 to 7 µs and 16 allocations more for 1 row, no steady difference at 10,000. At 10 rows it's 17 allocations more, and the times were too noisy to give a figure. Straight to Postgres nothing changed.

**Answers A to E and the choices**
- A to E are built as decided. Choice 58 agrees with D: D covers a type that changes between an uncached run's describe and its run, while 58 is R-0716's model read with the caches off.
- I found nothing against choices 54 and 56 in steps 14 and 15.
- Choice 59's "the next one is right", in the PR body, holds only for the first change. After a second change within the cool-down, all 12 `CALL`s on 3 sessions failed with `0A000`, and `main` does the same. The README already has it right ("until it replaces the server session"), so nothing needs fixing in the repo.

**Texts:** I compared R-0716 sentence by sentence and found no rule lost. Apart from the findings above, the changed texts say what the code does.

**Checks**
- `check_coverage.py` in both forms, `check_step_refs.py` and `decisions_by_step.py` report no problems. `budget.py` has nothing over the cap; step 14 is at 99%.
- `morm`'s 197 unit tests pass, as do `unnamed`, `contracts`, `reads` and `statements` straight to Postgres 15 and 18.
- CI is green on `7c679f37`, both runs (53266928375 and 53266935215).
- It merges cleanly with `main` at `756fcfce`, which has PR #48, and with PR #41. With PR #49 there's one conflict, in the `use` lines of `connect.rs`: keep `Place` and `SocketPlace` from #49, and `Reader` from this PR. `check_coverage.py` (plain), `check_step_refs.py` and `budget.py` pass on that merge too, with step 14 at 100% of its budget but not over.

**Not run:** the stress test at 25 seconds on 17 (the normal 3 seconds passed there), and my TLS runs on anything but 18.
