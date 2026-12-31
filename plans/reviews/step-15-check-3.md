# Step 15 focused check 3 (fix 2): PR #40, head `ffb7e93`

Independent checker; I didn't write the step or the fix. Scope: `git diff c9d7256 origin/step-15-reads` without what the merge of `main` brought in. Read against `plans/reviews/step-15-review-2.md`, INDEX Decisions "Step 15's review 2 choices" to "Step 15's fix 2 question", `plans/briefs/step-15-fix-2.md` and the PR body's fix round 2 section (choices 28 to 37). `plans/models/` was not read or run.

**Verdict: not ready to merge.** S15-13, the caches-off refusal, `Hand::has_slot` and the nits are right. S15-14 is only partly fixed: a run can still hang for good (S15-19, S15-21). The new lookup path also breaks reads that worked before it (S15-20), costs more than the README says (S15-22) and hides or shifts some errors (S15-23). Five blocking findings and four nits. S15-19 needs an owner choice.

## How it was checked

- **Servers:** throwaway Postgres 18.6 and 17.11, started by `morm_tests`. Every probe result below is the same on both unless it says otherwise.
- **Probe:** a test file of my own, never committed. Tables have 20,000 rows, each read is bounded at 8 s, and "hangs" means the bound was reached. It ran in three modes:
  - **direct:** straight to Postgres.
  - **pooled:** `pooler = "transaction"` with the caches on.
  - **pinned:** `pooler = "transaction"` with both caches at 0.
- **The two pooler modes ran against Postgres itself, not through PgBouncer.** They exercise morm's own code for those modes, but not a change of server session.
- **PgBouncer 1.20.1 and 1.26.1, and Postgres 15 and 16:** CI only. No verified PgBouncer build was on this machine.
- **The old code:** `crates/` put back to `c9d7256`, with the error, privilege, `FETCH`/`EXECUTE` and `citext` expression probes run again on 18.6.

## Findings

### Blocking

**S15-19 — blocks, owner question — R-0716, T-0349, README — `lookup.rs` (`needed`, `Types::handled`), `Model::__LOOKUPS`**

- **What's wrong:** a model read is never described. morm trusts the column types the model declares: it skips every built-in one, and looks each other one up by name once per connection. When the database's real type isn't the declared one, the driver still looks it up mid-result, and a read of more than about 200 rows never returns and keeps its connection.
- **Evidence:**

  | Case | 100 rows | 20,000 rows |
  |---|---|---|
  | A `String` field; its `text` column becomes an enum. direct: `.custom_plan()`, or a shape's first use on a connection | `WrongType` | **hangs** |
  | The same, pooled and pinned: also an ordinary read already cached | `WrongType` (tried with `.custom_plan()`) | **hangs** |
  | A `String` field; its `text` column becomes `citext`, which `String` decodes. direct: first use. pooled and pinned: cached and first use | right rows | **hangs** |
  | `#[col(expr = "tag")] String` over a `citext` column, no schema change at all, direct, first use | right rows | **hangs** |
  | A `READ_AS = ""` type dropped and made again under its name; `.custom_plan()` on the same connection, direct and pooled | not tried | **hangs** |

  - Straight to Postgres, an already prepared read is safe: it returned `WrongType` for the enum and the right rows for `citext`.
  - Raw SQL is safe after a type is made again, since it's described on every run.
- **Impact: the library behaves wrongly.** An app still running its old build during a migration hangs on ordinary large lists behind a pooler, where a small list returns rows or an error. The README's "never makes the driver look a result type up in the middle of its rows" is untrue, and so is R-0716's "The driver knows every result type before an unnamed run reads a row". The hang isn't new, but S15-14 (a) already says a type that can't be known ahead is looked up before rows are read.
- **Options:**
  - **(a)** Describe model reads too, by the driver's own `prepare` of the statement's text just before each unnamed run, as Postgres 15's path does now. One more round trip per unnamed run; with the caches off, every read also pays for the describe's transaction.
  - **(b)** (a), but once per statement text and connection. Cheaper for `.custom_plan()` and the caches-off mode, but a type changed later on an open connection still hangs.
  - **(c)** Fix it in tokio-postgres, so `query_typed` reads or buffers the rest of the result before its lookup. No added cost and no case left, but it needs a fork or an upstream release.
- **Recommendation:** (a). A shape's first use happens once per connection and `.custom_plan()` is chosen by the caller, so the cost falls mostly on the caches-off mode, where the README should state it. Add T-0349 cases for a column changed to `citext` and to an enum, cached and first use, and for a type made again.

**S15-20 — blocks — R-0716, choices 28 and 29 — `lookup.rs` (`teaching`, `known`, `job`)**

- **What's wrong:** types are looked up by preparing `SELECT NULL::<name>`. That needs the name to resolve on the `search_path` and `USAGE` on the type's schema, and a read needs neither. When it fails, the read fails. It uses the model's whole list, so reads that never touch the column fail too.
- **Evidence:** each of these worked on `c9d7256`.

  | Read | Now |
  |---|---|
  | Raw `SELECT mood FROM priv`, by a role with `SELECT` on the table and no `USAGE` on the type's schema | `42501` permission denied for schema, each time it's looked up |
  | The same role's model read | first run `42501`, second (prepared) right |
  | The same role's `.count()` | first run `42501`, second right |
  | The same role's `.custom_plan().exists()` | `42501` |
  | `.count()` after `ALTER TYPE mood RENAME TO mood2` | first run `42704`, second right |
  | `.filter_cols((F.id,))`, first run, after the same rename | `42704` |

- **Impact: the library behaves wrongly.** It's a regression from this fix. The failure depends on which connection answers and whether it has seen the shape, so it looks random. It can hit the README's own example, PostGIS's `geometry` installed in a schema that isn't on the `search_path`.
- **Fix:** look types up through the driver's `prepare` of the statement itself, which finds them by oid and needs no name or privilege (S15-19 (a) does this). If by-name lookups stay, a failed one must not fail the read, and `count`, `exists` and `filter_cols` must name only the columns they return. Add a test with a role that has no `USAGE`.

**S15-21 — blocks — R-0716 — `lookup.rs` (`preparable`)**

- **What's wrong:** a statement whose first word isn't on the list runs with no describe, because its "result if any is built in". That isn't so for `FETCH` and `EXECUTE`. A nested comment, which Postgres allows, also hides the first word.
- **Evidence:** all three hang over 20,000 rows of an enum column no connection had looked up: `FETCH 20000 FROM c` and `EXECUTE p` on a held connection, and `/* a /* b */ c */ SELECT a6 FROM t` in all three modes. `FETCH 100` returns.
- **Impact: the library behaves wrongly.** It's the same endless hang. Reading a cursor on a held connection is an ordinary use of raw SQL, which step 16 opens to users.
- **Fix:** describe `FETCH` and `EXECUTE` through the driver's `prepare` (the protocol describes both without running them; I didn't test that), and skip nested comments. Correct R-0716's sentence and add the three cases to T-0349.

**S15-22 — blocks — README, choice 31, PR body**

- **What's wrong:** the README says a raw statement is described "with `PREPARE`, one more round trip", and choice 31 says the same. On Postgres 16 and later it's three more straight to Postgres and five more behind a pooler, on every unnamed raw run, even when every type is known.
- **Evidence (server log, 18.6, `SELECT 1 AS probed` on a warm connection):**
  - **direct:** `PREPARE`, the `pg_prepared_statements` query, `DEALLOCATE`, then the statement.
  - **pooled and pinned:** `BEGIN` (pinned also lists the session's statements in it), the same three, `COMMIT`, then the statement.
  - The first describe on a connection also reads `server_version_num`, and a type not yet known adds its lookup.
- **Impact: it misleads a user.** A one-row raw query takes four round trips instead of one, or six behind a pooler. With the caches off, that's every raw query.
- **Fix:** use the driver's `prepare` on every version, which makes "one more" true straight to Postgres. Choice 30's reason against it, a stale answer from PgBouncer, is already solved on the Postgres 15 path by a fresh comment. Then state the cost behind a pooler as it is.

**S15-23 — blocks — R-0716 — `lookup.rs` (`result_types`, `described_by_driver`)**

- **What's wrong:** the describe changes the error a user gets for a wrong statement.
  - **Inside a transaction the real error is lost.** Any `42601` from the describe is dropped so that the run reports it. But the failed describe has already failed the transaction, so the run returns `TransactionAborted`. `42601` isn't only for text that doesn't parse: `SELECT 1 UNION SELECT 1, 2` and `INSERT INTO txt(id) VALUES (1, 'a')` both came back as `TransactionAborted` after `BEGIN` on a held connection. Outside a transaction both gave their real error.
  - **The error's position is wrong.** It counts from the start of `PREPARE _morm_describe_<n> AS`. `SELECT nosuch FROM t` reports position 36, where the old code and the plain driver report 8.
- **Impact: it misleads a user**, who is told the transaction is aborted and not why, or is pointed past the mistake. R-0716's "so a describe never fails where the run wouldn't, as inside a transaction" doesn't cover this.
- **Fix:** return the describe's own error when the statement is one `PREPARE` takes. The driver's `prepare` keeps positions right if the pooler's comment goes after the text, on a line of its own. Test both.

### Nits

- **S15-24 — nit — README, the refusal:** with the caches off, `.count()` on a model with a `READ_AS = ""` column is refused too, though it reads no such column (by the code, `.exists()` and `.filter_cols(..)` are as well). That follows the owner's decision, but the notice should say it.
- **S15-25 — nit — `Types::at_open`, by reading:** all met types go in one statement, so one type missing from a database makes the whole lookup fail and logs a server `ERROR` each time a connection opens there. Goes away if S15-19 (a) replaces by-name lookups.
- **S15-26 — nit, best written in with this fix — step 20's text:** `exec.rs` picks the describe's route from the pooler settings alone. Inside a morm transaction behind a pooler, step 20 must pass `Route::Direct`, or the describe's `BEGIN` and `COMMIT` would commit the user's transaction early. R-0716 says it "runs in that one", and only a code comment names the route. Add a line to step 20 and a test there.
- **S15-27 — nit — `DESCRIBES`, by reading:** the name `_morm_describe_<n>` counts from 0 in each process. A `ROLLBACK` doesn't remove an SQL `PREPARE`, so one left on a PgBouncer session by a failure between the `PREPARE` and its `DEALLOCATE` can make another process's describe fail with `42P05`. The comment says one left behind never blocks the next.

## What holds

- **S15-13, fixed.** All 18 tests of `reads.rs` pass on 18.6 and 17.11, `a_capped_count_keeps_the_uncapped_counts_plan` among them: `count` agrees with `fetch` at each limit it tries, and the plan stays on the index. The text is the uncapped count's inside `least(..)`.
- **Raw reads that do get described return over 20,000 rows, in all three modes:** an enum, a domain over one, arrays of both, a composite, a range, a whole row, and an enum through a CTE. A raw read with two parameters works too.
- **The describe itself:**
  - `PREPARE` and the driver's `prepare` only parse, so no user SQL runs twice.
  - In pinned mode nothing was left in `pg_prepared_statements` after any case, a failed statement included. In the other modes only the driver's own lookup statements stay, as intended.
- **The caches-off refusal** happens at the first read and names the type. CI's test shows nothing is sent. R-1314's text matches the code.
- **`Hand::has_slot`, sound.** By reading: only row C2's failed second checkout leaves a `Pooled` without a connection. After it, `exec::run`'s end read was the one use left, and giving the connection back handles having none. I found no other path with the panic. Its `pooler_stale` test ran in CI only.
- **Choices:**
  - **28:** follows from proof 10, apart from S15-19 and S15-20.
  - **29:** true at open, but it moves the failure to the first read (S15-20).
  - **30:** the staleness reason is sound, but the Postgres 15 path shows a cheaper way (S15-22).
  - **31:** wrong (S15-22).
  - **32 to 37:** no objection. 33 and 35 are by reading.
- **T-0349 and its tests** do what they say, but cover none of S15-19 or S15-21's cases.
- **Nits S15-15 to S15-18:** fixed.

## Checks

- **Coverage:** `check_coverage.py --step 15 --code crates tests benches fuzz .github` and plain: 1315 requirements, 349 test obligations, 0 problems.
- **`check_step_refs.py` and `decisions_by_step.py`:** 0 gaps.
- **`budget.py`:** 0 over the cap, step 14 at 177,038 and step 41 at 174,984.
- **CI on `ffb7e93`:** green, push 52074452466 and pull_request 52074457889, 26 of 26 jobs each. In all eight `pooler` jobs (15 to 18) the new PgBouncer test ran and passed twice, with no PgBouncer skipped.
- **PR body:** accurate except choice 31 and the README line it describes (S15-22), and its claims that the driver knows every result type before an unnamed run, and that a describe never fails where the run wouldn't (S15-19, S15-20, S15-23).
- **Merging:** PR #40 merges cleanly with `origin/main` (`6f5f94d`), and that result with PR #41 (`7e08324`). On the tree of all three, `cargo check --workspace --all-targets`, `repo_policy` (38 tests) and every plan checker pass. `decisions_by_step.md` changes when regenerated there, so regenerate it after merging.

## Not run

- PgBouncer locally, and Postgres 15 and 16 locally. So S15-19 to S15-23 weren't reproduced through a real PgBouncer. S15-20's raw case and S15-22's figures are for Postgres 16 and later, since 15 describes another way.
