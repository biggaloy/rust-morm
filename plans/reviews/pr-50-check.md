# PR #50, focused check: review 1's fixes

Head `1abb0dc6`, the lines since `7c679f37` without what the merge of `main` brought in. Postgres 15.20, 16.16, 17.11 and 18.6, direct and through PgBouncer 1.26.1 and 1.20.1.

**Nothing blocks. PR #50 is ready to merge,** once `main` is merged in: one generated file conflicts (see Checks). P50-1 to P50-6 are fixed. There's one new nit, in the PR body.

For the open question there's a better way than (a), and it costs no code: the plan's own reset, R-1248. See below.

## P50-1: fixed

- **My reproductions** (`i64` then `f64`, `i32`, `i16` or text; a wrong count; the `INSERT`; three models over one domain column through the public API) give the same results and errors as `main` on 15 to 18, in every setup. Nothing wrong is matched or stored.
- **Every other parameter shape I could think of:** 44 kinds of value, each prepared first and then run with each of the 44, in two SQL texts. They include every integer width, floats, text, bytes, nulls, lists with and without nulls, enums and lists of them, domains over a list, over text and over an enum, composites and lists of them, ranges, `jsonb`, and hand-written parameters: an `unknown` carrier, a binary composite, and ones that ignore or refuse another type.
- **Wrong counts:** 1,500 random lists of 0 to 5 values, run again with fewer, more, none or others.
- **Result:** on each version, all 5,372 lines are the same as `main`'s and the same as straight to Postgres, leaving aside the type numbers the server hands out.

A hand-written parameter that ignores the type it's asked for still sends its own bytes. That's the same on `main` and straight to Postgres.

## `query_typed` beside a prepared run

**The claim holds.** I read both of the driver's calls myself. The parameter types and the count were the only differences that change a result or an error. The columns and the debug line are harmless, as the PR says.

I also ran 92 kinds of statement four times each, with the call after each, pooled against direct and against `main`. They include transaction commands, cursors, `LISTEN`, `MERGE`, `COPY` both ways, 1,600 columns, rows without columns, an error after 499 rows, a deferred constraint, a NUL in the text, and a session that ends itself. There was no difference on any version.

**The tests notice.** I broke the code six ways:

| Broken | Noticed by |
|---|---|
| Values written by the call's types | the new parameter test |
| No count check | the new parameter test |
| Names not compared | the new names test (P50-5) |
| A run's error not marked as from a cached statement | 4 tests in `pooler_types` |
| Rows counted instead of read from the command tag | the 25-statement test, and one more |
| `COPY FROM`'s extra answer not counted | only the unit test `a_copy_leaves_the_count_right` |

The 25-statement test can't see the last one, because the connection is closed after a `COPY FROM`. The unit test is enough.

## P50-2 to P50-6: fixed

- **P50-2:** the README's warning is loud and true. With a pool of 8, 8 of 8 first calls failed on each version, so "up to 9 times" for a blindly retried `INSERT` is right. R-1317 and the error's docs agree.
- **P50-3 and P50-4:** the memory figures and the composite exception are there, and the advice works: the type number in the value does tell.
- **P50-5 and P50-6:** the test fails without the name comparison, and `contracts.md` is clear.

## The open question: a composite built from constants

**The facts are right, but the problem is wider than the PR body says.** All of this is the same on `main`. It's Postgres's own behaviour: plain `PREPARE` in `psql` shows it with no morm involved.

After `ALTER TYPE t ALTER ATTRIBUTE v TYPE int8`, from `float8`, 30 later runs through morm straight to Postgres:

| Statement | 15 and 16 | 17 and 18 |
|---|---|---|
| Cached `(ROW(7)::t)::text`, `'(7)'::t`, or an array of them | `22P07` every time | **wrong value, no error**, every time |
| Cached `ROW(x)::t`, `x` a column | `42804` every time | `42804` every time |
| A plpgsql function that builds one | `22P07` every time | **wrong value, no error**, every time |
| Uncached, without such a function | right | right |

- Behind PgBouncer it's the same on each server session that ran the statement. A session that prepared it but never ran it gives `42804`, which explains the PR's 10 of 30.
- The function is wrong with the caches off too, since its plan is in the server session.
- Adding or dropping an attribute is harmless.

### Better: end the change with the reset (c)

R-1248 already has every `tx` step of morm's migrations end by creating and dropping an operator, which makes every session plan every cached statement again. So only a change made by hand is exposed, and the same two lines cure it:

```sql
BEGIN;
ALTER TYPE t ALTER ATTRIBUTE v TYPE int8;
CREATE OPERATOR public.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq);
DROP OPERATOR public.### (int4, int4);
COMMIT;
```

With those lines, every statement in the table was right in 30 of 30 runs on 15 to 18, in every setup, the function included.

| Way | Cures | Cost |
|---|---|---|
| **(c) A README notice with the reset. Recommended** | everything above, on all four versions, for every client | no code and nothing per run; every cached statement is planned once more; whoever runs the change needs `CREATE` on a schema and must remember it |
| (a) `22P07` as stale, and a README line | 15 and 16 only; not `42804`, nor 17 and 18 | code, a new row in step 14, which is at 99% of its budget and 100% with PR #49 |
| Don't cache such texts | not functions; morm can't recognise the texts reliably, as a view or function can hide one | one more round trip on each raw run it suspects |
| Notice the change | would cure 17 and 18 | a catalog read for each run, or an event trigger, which needs a superuser |
| `plan_cache_mode = force_custom_plan` | nothing: I tried it, and it's as wrong as before | planning on every run |

Two more points for the owner:
- **Making a new type and moving to it, instead of altering the old one,** is safe too. While the old type is kept, old statements return the right value. Once it's dropped they fail with `XX000`, which step 14 already handles.
- **(a) can still follow (c)** as a safety net for someone who forgets. It should then cover `42804` "ROW() column has type .. instead of type .." from a cached statement as well, which never recovers today either.

The notice can go in a PR of its own. It doesn't hold up #50.

## Nit

- **P50-7. The PR body's open question is too narrow.** "Without the cache all runs were right" isn't so for a function, and the `42804` of `ROW(x)::t` on all four versions, also straight to Postgres, isn't mentioned. Put the wider facts, and (c), to the owner. Nothing in the repo needs fixing for it.

## Checks

- **Plan checkers:** `check_coverage.py` in both forms, `check_step_refs.py` and `decisions_by_step.py` report no problems. `budget.py` has nothing over the cap; step 14 is at 99%.
- **CI:** green on `1abb0dc6`, both runs (53291299581 and 53291291884).
- **Suites:** `pooler_types` (15 tests) and `pooler_reads` (8) pass on 15 to 18 behind both PgBouncers, and `morm`'s 197 unit tests pass. My random schema-change run found no wrong value on any version.
- **`main`, at `d3f2a487`:** one conflict, in the generated `plans/plan-approved/tools/decisions_by_step.md`. Merge `main` in, run `decisions_by_step.py` again, and wait for CI.
- **PR #41, at `7d14e804`:** merges cleanly.
- **PR #49, at `aba0bc95`:** still one conflict, in the `use` lines of `connect.rs`: keep `Place` and `SocketPlace` from #49, and `Reader` from this PR. Step 14 is then at 100% of its budget, not over.
- **PR body:** correct apart from P50-7. Choice 59 is right now.

**Not run:** the reset on a standby, where R-1248 says it replays.
