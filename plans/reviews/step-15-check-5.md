# Step 15 focused check 5 (fix 4): PR #40, head `b834826c`

Independent checker; I didn't write the step or the fix. Scope: `git diff 2f623d95 origin/step-15-reads` without what the merge of `main` brought in. Read against `plans/reviews/step-15-check-4.md`, INDEX Decisions "Owner answers (2027-01-01)" and "Step 15's focused check 4 (2027-01-02)", `plans/briefs/step-15-fix-4.md` and the PR body's fix 4 section (choices 46 to 51, the open questions). `plans/models/` was not read or run.

**Verdict: not ready to merge yet, for two small things, neither in the library's code.** S15-28 to S15-35 are fixed, and I found no case where the library misbehaves, loses data or returns a wrong value. What blocks is one sentence of step 20's text that can't work as written (S15-37), and one rule that no test checks (S15-38). Two nits.

| | Would it misbehave, lose data or mislead? |
|---|---|
| S15-37 | Not today. Step 20 built as written fails every raw statement in a transaction in this mode; its own test T-0351 would show it |
| S15-38 | Not today: the code is right, but breaking it again fails no test |

The PR also needs `main` merged in before it can be merged: see "Merging".

## How it was checked

- **Servers:** throwaway Postgres 15.20, 16.16, 17.11 and 18.6, each behind PgBouncer 1.20.1, 1.26.1, and 1.26.1 with `max_prepared_statements = 0`, with the configs in `.github/pgbouncer/` on other ports. I reused another agent's local builds of Postgres 15 and 16 and of both PgBouncers; I checked the 1.20.1 tarball's SHA-256 against the pinned one, and every server's reported version.
- **Probes and fuzz tests** of my own, never committed, run on this head and, where "before" is named, on `2f623d9`.
- **Modes:** *direct* is straight to Postgres, *on* is `pooler = "transaction"` with the caches on, *off* is the same with both caches at 0.

## Findings

### Blocking

**S15-37 — blocks, text only — R-1316 (step 20)**

- **What's wrong:** it says to describe the text with no name "inside a savepoint, released once the describe returns". Postgres drops the unnamed statement at the next simple query, and morm sends its `RELEASE` as one. So the described statement is gone before the run that step 14 makes with it. Before this fix the statement had a name, so the sentence was right then.
- **Evidence** (15.20 and 18.6 direct, and 18.6 through all three PgBouncers): `BEGIN`, `SAVEPOINT`, describe, `RELEASE`, run gives `26000`, `unnamed prepared statement does not exist`. Running before the `RELEASE` works.
- **Step 14's own transaction is right:** it sends nothing between the describe and the run.
- **Fix:** have R-1316 run the text as a watched `query_typed` after the release. It's the same transaction and the connection has met the types by then, so it costs no extra round trip. Releasing after the run also works, but then `SELECT pg_export_snapshot()` is refused inside the savepoint, as in S15-35.

**S15-38 — blocks, tests only — R-0716, T-0350 — `lookup.rs` (`remove`)**

- **What's wrong:** S15-28's second half was a `DEALLOCATE` of a name the session doesn't have. The fix removes only the names the session lists, and that works. But with that condition taken out, all of `unnamed.rs` (17.11) and all of `pooler_reads.rs` behind 1.26.1 (18.6) still pass.
- **What it would let through** (the same change, 18.6, caches off behind 1.26.1 keeping prepared statements): raw SQL that returns an enum, a composite or another type of your own fails the first time a connection meets it, because the failed `DEALLOCATE` rolls its transaction back. 224 of 600 calls failed in my probe; on the PR's head, none.
- **Why no test sees it:** none runs raw SQL of such a type with the caches off behind the 1.26.1 that keeps statements. T-0350 asks for that instance with the caches off, but `a_changed_column_and_raw_sql_never_hang_behind_pgbouncer` uses only the one that keeps none, and `raw_sql_survives_a_schema_change_behind_every_pgbouncer` returns built-in types. The `DEALLOCATE ALL` case in `unnamed.rs` runs after the connection has met the types, so there's nothing to remove.
- **Fix:** add that mode to the first of those tests, and have the `DEALLOCATE ALL` case return a type the connection hasn't met.

### Nits

- **S15-39 — nit — `wire.rs` (`Unnamed::names`):** a describe that fails, such as raw SQL naming a missing table, leaves its name in the list, since the driver never closes it. Every later message then searches the list. In a release build with the caches on, a one-row raw call went from 129 to 274 µs after 20,000 failures on one connection, and from 193 to 951 µs after 100,000. `max_queries`, 50,000 by default, limits it unless it's turned off. Fix: forget the name when the prepare returns an error.
- **S15-40 — nit — two texts:**
  - `Connector::watching`'s doc comment (`connect.rs`) still says it's for the caches-off mode only.
  - R-1253 (step 50) lists two exceptions to "outside a transaction a stale statement never reaches you". Choice 48 is a third one behind PgBouncer: a type swapped between the describe and the run is `Error::SchemaMismatch`.

## What holds

- **S15-28:** after an added, changed or dropped column, 30 of 30 raw calls are right in every mode on 15.20 to 18.6, from a new pool too. Before, 30 of 30 failed with the caches off behind 1.26.1 (18.6).
- **S15-29:** after 900 raw runs, the same text or all different, then a type change, 40 of 40 cached reads are right (`integer` to `bigint`) or a decoding error (`double precision` to `bigint`), on 15.20 to 18.6. Before, 40 of 40 of the second returned a wrong number (18.6).
- **S15-30:** closed. The PR's test moves the run to another real server session, and each value is read by its new type.
- **S15-31:** complete. I removed each of the five no-rerun guards in turn, and the test in `unnamed.rs` failed each time with two rows. Every kind of statement morm still reruns, `EXECUTE` included, can't commit by itself. No recovery step 14 promises is lost except those its text now names.
- **S15-32 to S15-35:** fixed, apart from S15-37's sentence.
- **The new tests catch the defects:** with `2f623d9`'s crates, the four new tests in `pooler_reads.rs` fail behind 1.26.1, one behind 1.20.1, and three in `unnamed.rs`, on 15.20 and 18.6.
- **The wire rewriting:**
  - **Property test:** 30,000 random message streams against a model of my own, 100 MB, with 181,686 unnamed statements among bytes that look like messages and names. Output is exact however the stream takes it, including 673,934 writes offered from the middle of a message.
  - **The watch:** 30,000 more streams. All 16,623 lookups were caught and named the right columns; none of 13,377 ordinary runs was stopped.
  - **The driver itself, on real servers:** 36 runs over 15.20 and 18.6 and all three PgBouncers: `COPY` both ways with closes and describes queued behind it, cancels, errors in the middle of a pipeline, streams dropped early, late closes and 300 KB values. Every answer was right and every connection ended cleanly.
  - **TLS through PgBouncer 1.26.1,** which check 4 couldn't run: 400 KB values, 3,000 calls mostly cut off, and the S15-29 case all pass.
  - **User data can't be taken for a message:** the code follows message lengths, and matches a name only in the field that holds one.
  - **A driver update:** if the driver sent part of a message, named statements another way, closed them differently or looked types up another way, tests here would fail. I tried three such changes (names kept, the close not redirected, the watch off), and each fails a test.
- **Calls cut off:** 3,000 a mode, most dropped after 0.05 to 9 ms. No wrong row, and nothing left busy.
- **The unnamed statement:** nothing replaces it between the describe and the run. In the caches-off mode, the only one that runs the described statement, morm sends nothing between them, and a late close goes to the unnamed portal.
- **Cost** (release build, 18.6, each figure the range of three runs; plain is tokio-postgres beside it):

  | One row | Before | Now | Plain |
  |---|---|---|---|
  | Raw SQL, *on* | 233 to 327 µs | 166 to 206 µs | 97 to 119 µs, `query_typed` |
  | Raw SQL, *off*, 1.26.1 | 819 to 939 µs | 438 to 618 µs | 94 to 123 µs |
  | Raw SQL, *off*, 1.20.1 | 315 to 370 µs | 296 to 313 µs | 103 to 109 µs |
  | A cached `get`, *on* | 83 to 111 µs | 64 to 83 µs | 60 to 84 µs |

  A cached read is within about 7 µs of plain tokio-postgres, as before. 200,000 rows take about the same as before.
- **Choice 48:**
  - **First use is safe:** 600 calls at once on types no connection had met gave no such error, *on* as in the other modes.
  - **It does show up when a migration swaps a type under load.** 40 enum swaps under 12 callers doing nothing but raw reads of that column gave 96 errors in about 33,600 calls, between two and three per swap on six connections. Direct and *off* gave none, and nor did `2f623d9`.
  - Only raw SQL returning such a type meets it, since morm's own reads cast to text. The message is clear: it names the column, says the type changed and a write may have taken effect, and says what to do. The README says the same.
- **Choice 51:** true. With the caches wrongly on, raw SQL of built-in types works behind both PgBouncers that keep nothing, and raw SQL of an enum can fail there.
- **Choices 46, 47, 49 and 50:** no objection.
- **The README's round trips and notices** are true, and a test counts the round trips.

## The open questions, facts only

1. **Step 45's T5:** the facts are as check 4 found them.
2. **Joined queries in step 20:** the facts are right, and nothing overlaps today. Two things the owner should know:
   - The watch is on for every unnamed run behind a pooler, with the caches on too, but R-1316 covers only the caches-off mode. The line for (a) has to cover both.
   - (b) isn't enough with the caches off: another query's unnamed `Parse` would replace the described statement before its run.

## Checks

- **Coverage:** `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain: 1316 requirements, 352 test obligations, 0 problems.
- **`check_step_refs.py` and `decisions_by_step.py`:** 0 gaps. **`budget.py`:** 0 over the cap, step 14 at 178,181.
- **CI on `b834826c`:** green, push 53194546106 and pull_request 53194551275, 26 of 26 jobs each, no PgBouncer version skipped. A third run, 53194545811, for the same commit on `wip/step-15-fix-4`, was cancelled, so the PR page also shows a failed `ci`.
- **The PR's suites, locally:** everything the `pooler` job runs behind 1.20.1 and 1.26.1, and `unnamed`, `reads`, `statements`, `stale`, `hold`, `pool` and `config`, on all four versions. They pass except tests that need things my servers didn't have: a special locale, TLS in the 15 and 16 builds, and a restart command on those two.
- **One failure on 18.6 behind 1.26.1 was my setup, not the PR or its test.** `enum_and_composite_reads_need_no_prepared_statements` found a prepared statement on a server session of the `max_prepared_statements = 0` instance. A script of mine had left it there. Running the script again brings the same failure back; with new server sessions the test passes, and all of `pooler_reads` passes.
- **PR body:** accurate.

## Merging

- **`origin/main` (`4c1dc69`) now conflicts,** only in `decisions_by_step.md`, which is generated: merge, run `decisions_by_step.py`, commit. GitHub shows the PR as conflicting until then.
- **PR #41** (`1f6913e`) and **PR #47** (`a68c289`) merge cleanly.
- **PR #49** (`60e4ee4`, which contains #48, `0490a2a`) conflicts in `connect.rs`, `pool.rs` and `tests/Cargo.toml`. Keep both sides: `drive` takes `place` and `wire`, the shutdown after a caught lookup goes before `drain(sock, limit, place)`, and tokio gets both feature lists.
- **After both #40 and #49, step 14 is over its reading cap:** 180,197 of 180,000, and `budget.py` fails. Each alone is under. Whichever merges second has to shorten step 14's text a little.
- **On the tree of all of them,** `cargo check --workspace --all-targets`, the other plan checkers and morm's unit tests pass. So do the pooler suites on 15.20 and 18.6 behind both PgBouncers, and `unnamed`, `reads`, `stale`, `pool`, `statements` and `hold` on 17.11 and 18.6. The suites ran with PR #41 at its previous head, `e2c60c7`; the rest was repeated with `1f6913e`, except the unit tests.
- **One slow-exit test fails there, and it's PR #49's.** `a_login_cut_off_counts_until_its_process_has_ended` finds two logins waiting where it expects one. It fails the same way on PR #49 alone, without this PR, on 17.11 and 18.6. It passed once on 18.6 on the merged tree, and on 16.16 with PR #49 alone, and PR #49's CI is green. I didn't find the cause; it's for PR #49's check. The other 15 pass.

## Not run

- PgBouncer 1.19.1 and 1.22, and the standby job: CI only.
- Fuzzing ran on 15.20 and 18.6, and the cost, cut-off and churn probes on 18.6 only.
- A real network.
