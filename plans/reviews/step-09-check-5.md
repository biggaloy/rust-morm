# Step 09, focused check 5 (fix 4)

PR #16, branch `step-09-validation`, head `f243637`; check 4's head `1874312`; `origin/main` at `bcd553c` when this was written. This is a focused check under "Review cap" in `coordinator-briefs.md`: only what fix 4 changed (`git diff 1874312 origin/step-09-validation`: `rules.rs`, `sql_type.rs` and the ui pass case `rule_default_cast_postgres_reads.rs`). I read `reviews/step-09-check-4.md`, INDEX Decisions "Step 09's focused check 4" and "Step 09's check 4 choices", `briefs/step-09-fix-4.md`, and the PR body's "Fix round 4" section.

## Verdict

S9-16 is fixed as decided, and choices 29 and 30 are sound. S9-15 is fixed for the cases check 4 named: `nextval('seq'::regclass)`, `coalesce('5'::integer, 1)` and `'a'::text || 'b'` compile unchecked beside a rule, and chains and top-level casts of non-literals stay refused. But the new reading of "the whole expression" misses two shapes, one each way:

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-17 | blocks (narrow) | R-0292, R-0302; S9-15, choice 28 | `'1'::int4 OPERATOR(pg_catalog.+) 2` only contains a cast, but is still refused as "a cast morm can't check": `OPERATOR(...)` isn't read as an operator |
| S9-18 | blocks | R-0292, R-0302; S9-12, S9-15 | A whole-expression cast inside parentheses or beside a comment, `('5'::integer)`, `CAST('5' AS integer) -- five`, now compiles **unchecked**: a default that breaks the field's rules compiles. At `1874312` the first two were refused |
| S9-19 | nit | choice 28 | Choice 28's record says `-5::integer` stores -5 "for every type the macro checks it against"; at a type's minimum Postgres stores nothing |

PR #16 isn't ready to merge until S9-17 and S9-18 are dealt with. Both are narrow and fit a focused fix.

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps; nothing regenerated |
| CI on `f243637` | Green on both runs, push (`51253956729`) and pull request (`51253966324`): 19 of 19 jobs pass in each |
| Merge with main | `git merge-tree --write-tree origin/main origin/step-09-validation` (main at `bcd553c`): no conflicts; GitHub says `MERGEABLE`, `CLEAN` |
| The PR's tests, run locally | `cargo test -p morm-macros rules`: 15 passed |
| Probes | One-field throwaway models in `tests/tests/`, each compiled with `cargo check` at the head (and the S9-18 cases also at `1874312`), and SQL through `psql` on throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`). Deleted afterwards; nothing committed. Cited per item |

## S9-15: a default that only contains a cast

Built as decided for the cases check 4 named and the ones the PR tests: at the head, beside a rule, `nextval('p1_seq'::regclass)` (with and without `sql`), `'a'::text || 'b'`, `'a'::text /* c */ || 'b'`, `coalesce('5'::integer, 1)` with `db_check`, `'5'::int4 + 0`, and `CAST('5' AS integer) + 0` compile unchecked; `'0'::text::integer`, `CAST('5' AS integer)::integer` and `now()::date` stay refused. A whole cast is still checked through spacing and the type's own trailing parts: `'5' :: integer`, `cast ( '5' as integer )`, `'5'::integer /* five */`, `'5'::integer -- five` and `'a'::text COLLATE "C"` (beside `choices = "b"`) are each refused as breaking the rule. Two shapes are read wrongly (S9-17, S9-18).

`type_like` rejects every symbol operator and every operator word in its list, and strings after the type. Note that a column `DEFAULT` takes Postgres's restricted expression (`b_expr`), so most operator words (`and`, `like`, `is null`, `between`, `in`) and `COLLATE` can't follow a cast there without parentheses anyway (`'a'::text COLLATE "C" || 'b'` is a syntax error on both servers); listing them is harmless.

## S9-16: `_<built-in>`

Built as decided. At the head: `'{}'::_text` on a `Vec<String>` with no `sql` compiles (the ui case), `'{a}'::"_text"` and `'{a}'::pg_catalog._text` compile, `'{a,b,c,d}'::_text` beside `len = "..=3"` and `'{a,b,c,d}'::_varchar(3)` on `varchar(3)[]` are refused as breaking the `len`, `'{a}'::_varchar` on `varchar[]` and `'{a}'::_bpchar` on `bpchar[]` compile. `'{a}'::_char` on `char[]` is refused as another type, rightly: `char[]` is `bpchar(1)[]`, `_char` is `"char"[]`. `public._text` (no such type) and `_text[]` (Postgres: `type "_text[]" does not exist`, both servers) aren't read as `text[]`.

## Choices 28 to 30

- **28** (the whole expression): sound in its rule, but its type-name test misses `OPERATOR(...)` (S9-17), and the operand test doesn't see through parentheses or comments around the whole default (S9-18). Its note on `-5::integer` is wrong at a type's minimum (S9-19).
- **29** (which `_` names): sound. On 18.6 and 17.11 all 31 names in `BUILT_IN` have a `pg_catalog` array type `_name` whose element is that type. Modifiers apply to the element: `'{1.25}'::_numeric(5,1)` is `{1.3}`, `'{abcd}'::_varchar(3)` `{abc}`. `_bit` and `_bpchar` take no length, as the code reads them (`'{101}'::_bit` stays `{101}`, `'{abc}'::_bpchar` `{abc}`), unlike `bit[]` and `char[]`, whose element is `bit(1)` and `bpchar(1)`.
- **30** (only for matching a cast): sound; nothing outside `canonical`'s callers for casts changed. An `sql = "_text"` column still reads as before (`'{a}'::text[]` on it is refused for its unknown element separator, the existing message).

## Findings

### S9-17 (blocks, narrow): `OPERATOR(...)` after a cast is read as part of the type

- **IDs:** R-0292, R-0302; S9-15 (choice 28).
- **File:** `crates/morm-macros/src/rules.rs`, `type_like`: the word `OPERATOR` passes as a name, the `(...)` after it is skipped at depth > 0, and a number, a name or a call after it passes too.
- **What's wrong:** Postgres's explicit operator syntax, `a OPERATOR(schema.op) b`, joins a cast to more, so the default only contains a cast and should compile unchecked as decided. Instead the default is split as a cast to the type `int4 OPERATOR(pg_catalog.+) 2` and refused as "a cast morm can't check ... drop the default or the rules", the false message S9-15 was about. With a string after it (`'a'::text OPERATOR(pg_catalog.||) 'b'`) it's no cast, since the quote stops `type_like`.
- **Evidence:** at the head, beside `min = 1`, `'1'::int4 OPERATOR(pg_catalog.+) 2` (with `sql = "integer"` and without), `'1'::int4 OPERATOR(pg_catalog.+) abs(2)` and `'1'::int4 OPERATOR(pg_catalog.-) 2`, and beside `len = "1.."` `'a'::text OPERATOR(pg_catalog.||) upper('b')`, are each refused with that message. On 18.6 and 17.11, `integer DEFAULT '1'::int4 OPERATOR(pg_catalog.+) 2 CHECK (a >= 1)` stores 3; `pg_get_expr` gives `(1 + 2)`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It misleads: the message calls the default a cast, against the documented rule. Nothing wrong happens at run time and no data is lost; the refusal is loud and the user can write `+`. Hand-written only: Postgres's own `pg_get_expr` wraps an operator expression in parentheses.
- **Fix:** in `type_like`, read the word `operator` followed by `(` as an operator (return `false`), as the other operator words are. Test: `'1'::int4 OPERATOR(pg_catalog.+) 2` is `Cast::None` in `a_cast_default_is_read_as_its_literal`'s table and compiles beside a rule.

### S9-18 (blocks): a whole cast inside parentheses or beside a comment goes unchecked

- **IDs:** R-0292, R-0302; S9-12, S9-15.
- **File:** `crates/morm-macros/src/rules.rs`, `split_cast`: a `::` inside parentheses isn't counted, the `CAST(...)` form now needs its `)` to be the last character, and `T 'x'` its string to be; a leading comment stops `word_at(masked, 0, "cast")`. Each returns `Cast::None`, the "unchecked" answer.
- **What's wrong:** S9-15's rule is that a default is a cast when the cast is the whole expression. In `('5'::integer)`, `(CAST('5' AS integer))`, `CAST('5' AS integer) -- five`, `CAST('5' AS integer) /* five */`, `/* five */ CAST('5' AS integer)` and `integer '5' -- five`, the cast is the whole expression: Postgres stores the literal cast, `5`. Fix 4 reads each as no cast, so beside a rule it compiles unchecked, while the README line says such a cast is checked. A default that breaks the field's own rule then compiles. At `1874312` the first and third were refused, loudly (and `CAST(..) /* five */`, by the same test on the last character); fix 4 turned those refusals into silence. The other three compiled unchecked at `1874312` too. The reading is also uneven: `'5'::integer -- five` is checked and refused, `/* five */ '5'::integer` is refused as "a cast morm can't check".
- **Evidence:** at the head, `#[col(sql = "integer", default = ..., min = 10)] Option<i32>` compiles for each of the six defaults above; at `1874312`, `CAST('5' AS integer) -- five` and `('5'::integer)` are refused as "a cast morm can't check". On 18.6 and 17.11 each of `CAST('5' AS integer) -- five`, `integer '5' -- five`, `('5'::integer)` and `'5'::integer /* five */` as a column `DEFAULT` stores 5 (`pg_get_expr`: `5`). The same root predates step 09 for plain literals: `(5)` and `5 -- five` beside `min = 10` compile unchecked at both heads.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behaves wrongly and misleads: a row that leaves the field to the database holds a value the field's rules refuse, which is what R-0292 exists to stop at compile time, and the documentation says this default is checked. No data is lost, and with `db_check` the CHECK refuses the insert at run time. Narrow: only a default wrapped in parentheses or carrying an SQL comment.
- **Fix:** before reading a default as a literal or a cast, read it as Postgres does: comments as space, and parentheses that enclose the whole default peeled (repeatedly), so `('5'::integer)`, `(5)`, `CAST(..) -- c` and `/* c */ '5'::integer` are read as `'5'::integer`, `5`, `CAST(..)` and `'5'::integer`. Or, if the owner prefers, refuse beside a rule any default whose whole is parenthesised or that carries a comment, saying to drop them. Recommended: read them. Tests: each of the six defaults above refused beside `min = 10` in `a_cast_default_is_read_as_its_literal`, and `(5)`, `5 -- five` with them.

### S9-19 (nit): choice 28's note on a signed number cast

- **IDs:** choice 28 (PR body, "Fix round 4").
- **What's wrong:** the PR body says `-5::integer` is read as `-5`, "the value Postgres stores for every type the macro checks it against". Postgres reads it as `-(5::integer)` (`pg_get_expr`: `(- 5)`), so at a type's minimum the cast overflows before the minus: `smallint DEFAULT -32768::smallint` is created, but every insert that uses the default fails with "smallint out of range" (18.6 and 17.11). The macro reads `-32768` and finds it in range. The failure is loud and no wrong value is stored; morm doesn't otherwise promise to catch a default Postgres can't evaluate.
- **Fix:** correct the record: "the value Postgres stores, except at the type's minimum, where Postgres refuses the insert".

## What I didn't raise

- `NULL::integer` beside a rule is refused as a cast of a non-literal (as at `1874312`); a NULL default on an `Option` is the column's default anyway, and the refusal is loud. Not a fix-4 change.
- A domain over `varchar(n)` as a cast target: covered by the existing notice (check 4).

## Cleanup

The probe model files were in the worktree's `tests/tests/` only while they compiled and are deleted. The probe SQL, scripts and both throwaway servers' data directories were in `.claude/scratch/` of this checker's worktree (sockets under `~/.claude/scratch/c5s`); both servers are stopped and the folders removed.
