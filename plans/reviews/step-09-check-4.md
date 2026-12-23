# Step 09, focused check 4 (fix 3)

PR #16, branch `step-09-validation`, head `1874312`; review 3's head `b16ba92`; `origin/main` at `e4c2b17` when this was written. This is a focused check under "Review cap" in `coordinator-briefs.md`: only what fix 3 changed (`git diff b16ba92 origin/step-09-validation`: `rules.rs`, `sql_type.rs`, `model_support.rs`, `lib.rs`, `rules_tests.rs`, `tests/tests/rules.rs` and three ui cases). I read `reviews/step-09-review-3.md`, INDEX Decisions "Step 09's review 3" and "Step 09's review 3 choices", `briefs/step-09-fix-3.md`, and the PR body's "Fix round 3" section.

## Verdict

S9-13 and S9-14 are fixed as decided, negative scales included. S9-12 is built as decided for every cast of one literal: each form and spelling the fix reads is checked as the literal inside, and casts to another type are refused, with and without `db_check`; Postgres 18.6 and 17.11 store each such default as the macro reads it. Choices 23 to 27 are sound, with one gap in 23 and one overreach in 26.

Two findings block, both false refusals at compile time. Neither makes the library behave wrongly at run time or lose data; each refuses a model that should compile, and its message tells the user something untrue:

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-15 | blocks | R-0292, R-0302; S9-12 | A default that only *contains* a cast, `nextval('s'::regclass)` or `'a'::text \|\| 'b'`, is refused beside a rule as "a cast morm can't check". It compiled before fix 3, and the "use this when" line says such a default isn't checked |
| S9-16 | blocks (narrow) | R-0292, R-0302; S9-12, choice 23 | `_text`, Postgres's own name for `text[]`, isn't read as the same type: `'{}'::_text` on a `Vec<String>` (or on `sql = "text[]"`) is refused as "not the column's own type" |

PR #16 isn't ready to merge until these are dealt with. Both are narrow and fix-now with a focused check.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated |
| CI on `1874312` | Green on both runs, push (`50211894382`) and pull request (`50211900885`): 19 of 19 jobs pass in each. Waited for both to finish |
| Merge with main | `git merge-tree --write-tree origin/main origin/step-09-validation` (main at `e4c2b17`): no conflicts |
| The PR's tests, run locally | `cargo test -p morm-macros rules`: 15 passed. `cargo test -p morm --lib rules_tests`: 10 passed. `cargo test -p morm-tests --test rules` through `MORM_TEST_DSN` on throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`): 3 passed on each |
| Probes | Two throwaway model files in `tests/tests/` at the head, compiled with `cargo check`, and SQL through `psql` on 18.6 and 17.11. Deleted afterwards; nothing committed. Cited per item |

## S9-12: cast defaults

Built as decided for a cast of one literal:

- **Forms and spellings.** `'x'::T`, `CAST('x' AS T)` and `T 'x'` are each checked as the literal inside (unit test, ui case, and my probes: `'5'::INT4` on `sql = "INTEGER"`, `float8 '1.5'` beside `min = 1.0`, `'7'::int8` on an `i64` with no `sql`, `'7'::numeric(20)` on a `u64` with no `sql`). A breach is refused at the `default`, a `len` breach by the const assertion.
- **What Postgres stores.** On 18.6 and 17.11: `varchar(3) 'abcd'`, `CAST('abcd' AS varchar(3))` and `'abcd'::varchar(3)` are stored as `abc`, as `Sent::text` cuts them; `'{abcd}'::varchar(3)[]` is `{abc}`, `cardinality` 1; `1e2::text` is `100`, as `number_as_text` reads it; `float8 '1.5'` is 1.5. The PR's own Postgres test passes on both.
- **Other casts.** A cast to another type (`'a'::varchar` on `text`, `'abc'::varchar` on `varchar(3)`, `'0'::int8` on `integer`), a chain, a cast of a non-literal and a number cast to a `numeric(p, s)` that rounds it (`'0.25'::decimal(5,1)`, `numeric(5) '0.5'`) are each refused with the message the PR gives. With no `sql`, `'5'::bigint` on an `i32` is refused by the const assertion.
- **No false refusals for the ordinary cases the brief names:** `now()`, `E'a'` and `nextval('s')` (no cast) beside a rule compile unchecked, and a cast with no rule beside it (`'2020-01-01'::timestamptz`) isn't read. Two false refusals remain (S9-15, S9-16).

## S9-13 and S9-14

- **S9-13:** `varchar(3) collate pg_catalog."C"` and `character varying (3) COLLATE "en_US"` with `len = "4.."` are refused at the `len`, besides the PR's own cases. `varchar_length` drops only a trailing `COLLATE name` (schema or not), so a list (`varchar(3)[]`) is still left alone.
- **S9-14:** refused at the bound for `decimal (5, 1)` with `max = 0.25`, `NUMERIC(5,1)` with `min = 2.5e-1`, and `numeric(5, -1)` with `max = -5` ("only multiples of 10"), with or without `db_check`. A list on `numeric(5,1)[]` takes no `min`/`max` at all, so it can't slip past. Bounds the scale keeps compile (the PR's cases). The rounding itself was shown on both servers by review 3.

## Choices 23 to 27

- **23** (one type, any spelling): sound in what it reads: the keyword spellings, `float(p)`, `numeric(p)` as `numeric(p,0)`, a bare `char` as `bpchar(1)` apart from `"char"` and `bpchar`, `with`/`without time zone`, collations left out. Modifiers must match, which is conservative and right (a cast to `varchar` on `varchar(3)` isn't cut). It misses the array type's own name, `_text` (S9-16).
- **24** (`same_text` public, no `sql`): sound. `same_text` is re-exported only through the hidden `morm::__private`; `model_support` stays private. Every built-in `SqlType::CAST` and `Probe` column is already in the form `Canon::render` writes (`int4`, `float8`, `numeric(20,0)`, `text[]`, `timestamptz`), so the comparison is exact for them.
- **25** (rounding by the cast): sound. Rounding to an integer or float type is monotonic and every bound is one the type holds, so a default that passes is stored inside the bounds; a `numeric(p, s)` cast that rounds is refused rather than guessed.
- **26** (what a cast is): too wide. "Any `::` outside strings, quoted names and comments" makes a function call or an expression that contains a cast a cast (S9-15).
- **27** (S9-14 from the `sql` alone, any field type): sound; the messages name the digits kept or the multiple.

## Findings

### S9-15 (blocks): a default that contains a cast is refused as a cast

- **IDs:** R-0292, R-0302; S9-12 (choice 26).
- **File:** `crates/morm-macros/src/rules.rs`, `split_cast`: the first `::` anywhere outside strings, names and comments splits the default; then `sent` refuses it, since the left side isn't one literal.
- **What's wrong:** the owner's choice refuses "any other cast beside a rule", and the "use this when" line for `db_check` says "any other cast is refused beside a rule; a default that is neither, such as `now()`, isn't checked". A function call whose argument holds a cast, or an expression with a cast as one operand, isn't a cast, but it's refused with the message "is a cast morm can't check ... drop the default or the rules". The commonest case is `nextval('seq'::regclass)`, the form Postgres itself writes for a sequence default; `coalesce(...::int, 0)` and `'a'::text || 'b'` are others. Before fix 3 each compiled, unchecked, as `now()` does.
- **Evidence:** at the head, `#[col(sql = "bigint", default = "nextval('p1_seq'::regclass)", min = 1)] Option<i64>`, the same with no `sql`, and `#[col(sql = "text", default = "'a'::text || 'b'", len = "1..")] Option<String>` are each refused with that message. `nextval('p1_seq')` (no cast) compiles. On 18.6 and 17.11, `bigint DEFAULT nextval('s'::regclass) CHECK (a >= '1')` takes `INSERT ... DEFAULT VALUES` (stored 1), and `text DEFAULT 'a'::text || 'b'` stores `ab`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It misleads: the message calls the default a cast and tells the user to drop the default or the rules, while the documented behaviour says such a default compiles unchecked. It doesn't make the library behave wrongly at run time or lose data; the refusal is loud, and the user can drop `::regclass`.
- **Fix:** read a default as a cast only when the cast is the whole expression: the `::` at parenthesis depth 0 with only a type name after it to the end (one literal or not before it), or `CAST(...)` closing at the end, or `T 'x'`. A `::` inside parentheses, or one followed by anything that isn't a type name (`|| 'b'`), is no cast, and the default stays unchecked as `now()` does. A chain (`'0'::text::integer`) and a top-level cast of a non-literal (`now()::date`) stay refused, as decided. Tests: `nextval('s'::regclass)` and `'a'::text || 'b'` beside a rule compile, in `a_cast_default_is_read_as_its_literal` and `casts_and_types_read_as_postgres_reads_them`.

### S9-16 (blocks, narrow): `_text` isn't read as `text[]`

- **IDs:** R-0292, R-0302; S9-12 (choice 23).
- **File:** `crates/morm-macros/src/sql_type.rs`, `canonical`: `_text` is read as a type named `_text`, not a list of `text`.
- **What's wrong:** choice 23 reads a list "in any of `[]`, `[n]` or `array`", but Postgres names every array type `_` plus its element (`_text`, `_int4`), and `'{}'::_text` is the same type as `'{}'::text[]`. A cast to `_text` on a `text[]` column (or on a `Vec<String>`, whose column is `text[]`) is refused as "isn't the column's own type", which is untrue. The unit test passes `_text` only where the `sql` is `_text` too.
- **Evidence:** at the head, `#[col(default = "'{}'::_text", len = "..=3")] Option<Vec<String>>` fails the const assertion with "casts the literal to `_text`, which isn't the column's own type". On 18.6 and 17.11, a `text[] DEFAULT '{}'::_text` column stores `{}`, `pg_typeof` `text[]`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It misleads a user with a false message, for an uncommon spelling; nothing wrong happens at run time and no data is lost. The workaround (`text[]`) is easy.
- **Fix:** in `canonical`, read a `pg_catalog` name (bare or qualified) starting with `_` whose rest is a built-in type morm knows as a list of that type (`_text` is `text[]`, `_int4` is `int4[]`, `_varchar` is `varchar[]`), and so in `stores` and `counts_list` if they don't already. Or, if the owner prefers, refuse it with a message saying to write `text[]`. Recommended: read it. Test: the `text[]` group in `casts_and_types_read_as_postgres_reads_them` gains `_text`.

No nits.

## What I didn't raise

- A cast to a domain over `varchar(n)` (`'abcd'::d3`, `d3` a domain over `varchar(3)`) is stored cut (`abc` on both servers) and the macro checks it uncut. The "use this when" line for `len`/`choices` on a domain already says the macro can't see how a domain stores text without `db_check`, and `db_check` refuses a domain, so this is covered by the existing notice.

## Cleanup

The probe model files were in the worktree's `tests/tests/` only while they compiled and are deleted. The probe SQL and both throwaway servers' data directories were in `.claude/scratch/` of this checker's worktree (sockets under `~/.claude/scratch/c4s`); both servers are stopped and the folders removed.
