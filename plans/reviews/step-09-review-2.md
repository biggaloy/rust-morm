# Step 09, review 2 (a check)

PR #16, branch `step-09-validation`, head `89823d0`; review 1's head `4b206eb`; `origin/main` at `36a2492` when this was written. This is review 2 under "Review cap" in `coordinator-briefs.md`: a check of the fix round, not a second deep review. Scope: `git diff 4b206eb origin/step-09-validation` without what the merge of main (`b39cc34`) brought in. I read `rules.md`, `contracts.md`, step 09's file on the PR branch; on `origin/main`, `reviews/step-09-review-1.md`, INDEX's "Step 09 built", "Step 09's question", "Step 09's review 1" and "Step 09's review 1 choices" entries, and the PR body.

## Verdict

The fix round answers the question and S9-1, S9-2, S9-3, S9-5 and S9-6 as decided, and the per-field form is exactly what the contract and step 24 now say. Choice 14 (`len` kept on `citext`) is right: Postgres counts a `citext` value's characters exactly as the app does.

One finding blocks: S9-4 is only partly fixed. A literal `default` written in quotes on a number or list field, or as a bare number on a text field, still escapes the check, and with `db_check` every insert that leaves the field to the database fails (S9-10). A second, narrow finding blocks by the "Review process" definition (it changes what gets built), though only a rule no stored value can keep reaches it (S9-11). Nothing earlier regressed. PR #16 isn't ready to merge until S9-10 and S9-11 are fixed; review 3 follows, as "Review cap" says.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S9-10 | blocks | R-0302, R-0292, S9-4, choice 16 | Literal defaults the macro reads but doesn't check: `'0'` on an integer, `'NaN'` on a float, `'{}'` on a list, `'\x010203'` on `bytea`, `5` on text. Each compiles beside a rule it breaks; with `db_check`, Postgres refuses every row that leaves the field to the database |
| S9-11 | blocks (narrow) | R-0302, R-0292, choice 15 | `len` whose lower bound is above a `varchar(n)` column's `n` compiles: Postgres cuts trailing spaces to fit, so a value the app took is stored breaking the rule, or refused by the CHECK |

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 09 --code crates tests benches fuzz .github` (PR head) | 1302 requirements, 338 test obligations, 0 problems |
| `check_coverage.py` plain (PR head) | 0 problems |
| `check_step_refs.py` (PR head) | 60 steps, 217 pairs (110 read, 107 explained), 0 gaps |
| `budget.py` (PR head) | 60 steps, 0 over the cap; step 41 at 99% (177,479), step 14 at 95% (171,587), as the PR says |
| `decisions_by_step.py` (PR head) | 250 Decisions, 769 bindings, 0 gaps |
| CI on `89823d0` | Green on both runs (push and pull request): every job passes, integration on 15 to 18 over TCP and Unix included |
| Merge with main | `git merge-tree` of `origin/main` (`36a2492`) and the head: no conflicts |
| The merge of main | Step 11's files (`pool.rs`, `conn.rs`, `connect.rs`, `tests/tests/pool.rs`, `config.rs`, `old_server.rs`, `tests/src/lib.rs`, both `Cargo.toml`) are byte for byte main's; the one hand-resolved conflict, `morm/src/lib.rs`'s `__private` list, keeps both sides |
| Local, the PR's tests | `cargo test -p morm --lib rules_tests`: 9 passed. `cargo test -p morm-macros rules`: 11 passed. `cargo test -p morm-tests --test rules` against throwaway Postgres 18.6 (`/usr/bin`) and 17.11 (`/opt/pgsql-17`) through `MORM_TEST_DSN`: 2 passed on each |
| Probes | A throwaway test module in a scratch checkout of the head printed each probe model's CHECK texts from `__MORM_META`; SQL through `psql` on 18.6 and 17.11, both with `citext` and `hstore`. Deleted afterwards; nothing committed. Cited per item |

## Review 1's findings and the question

- **The question (a):** `Hooks: Model + Rules` in `hooks.rs` and `contracts.md`; `generic_code_reaches_the_rules_through_hooks` calls them through `M: Hooks`. The hand-written models in `tests/src/contracts.rs` and the ui case gained an empty `impl Rules`, nothing else. Fixed.
- **S9-1:** rules and `clean` on `identity`, `db_set` and `deprecated` fields are refused, each saying why (`rules_on_fields_the_app_never_writes_are_refused`). Fixed as recommended.
- **S9-2 (a):** `len` and `choices` on `bpchar` in every spelling the code reads (`char(n)`, `character`, `nchar`, `national char`, `bpchar`, `pg_catalog.bpchar`, quoted, with a collation), and `choices` on `citext` in any schema, are refused with or without `db_check`; `"char"` (quoted, the one-byte type) is rightly not read as `bpchar`. `len` on `citext` is kept: see choice 14 below. Fixed as decided, apart from choice 14, which the owner confirms.
- **S9-3:** with `db_check`, text rules only over `text`, `varchar` (and `len` over `citext`), `min`/`max` only over integer, `numeric`, `real` and `double precision`; a domain, a collation (my probe: `varchar(9) COLLATE "C"` with `choices` and `db_check` is refused), `jsonb`, `ltree` and `u128` on `uuid` are refused, naming field, rule and `sql`. Every pairing I could make compile wrote SQL both servers take: `u128` with no `sql`, `i64` on `numeric(20)`, `i32` on `bigint` and on `numeric(12,0)`, `f32` on `float8`, `f64` on `real`, `len` on `int4[]`, `citext[]`, `char(3)[]` (cardinality) and `public.citext`, and float bounds down to the smallest subnormal `f32` (`1e-45`) and an `f64` of `1e-306`, written out in full; `'1e-310'` as a `float8` literal also reads on both. Pairings whose bound the column would read otherwise are refused (`f64` on `real` with `min = 0.1`; `i64` on `numeric(3)` and `i32` on `numeric(5,2)` by step 05). Fixed as recommended.
- **S9-4:** fixed for unquoted numbers against `min`/`max` and quoted text against `len` and `choices`; not for the other literals the macro reads (S9-10).
- **S9-5 (a):** see "The per-field form" below. Fixed as decided.
- **S9-6 (a):** step 13's deliverables and R-1299 give `Decimal` and `Numeric` `Ruled` and `RuleBound`, checked against the type and the column's scale at compile time, tested at each boundary in the app and on Postgres. Fixed as decided.
- **On real servers:** every rule and `db_check` pairing that compiles agrees between the app and Postgres on both servers, except S9-10's defaults and S9-11's `varchar(n)`; every refused pairing I tried is refused at compile time with a message naming the field, the rule, the `sql` and the way out.

## Choice 14: `len` on `citext`

Confirmed: `char_length` on a `citext` column agrees with the app for every value. `citext` defines no `char_length` of its own (`pg_proc` has none taking `citext` on either server); the call resolves through `citext`'s binary cast to `text`, so it is `textlen`, the function the `text` columns already use. `citext` stores the text as sent (`v::citext::text = v` for every value below), and only its comparisons fold case, which a length doesn't use. On 18.6 and 17.11, `char_length(v::citext)` equals `char_length(v::text)` and Rust's `chars().count()` for `ab`, `abc`, `ab  ` (trailing spaces kept: 4), `ﬀa`, `ẞx`, `é` precomposed (1) and decomposed (2), two and four emoji, `İi`, `a` with a no-break space, `ΣΑΣ` and three spaces; a `citext` column with `CHECK (char_length("c") >= 2 AND char_length("c") <= 3)` takes and refuses exactly the rows the app's `len = "2..=3"` does. The owner's option named `citext` as refused only because review 1 grouped it with `choices`; keeping `len` there doesn't contradict the decision's reason ("a rule whose app comparison differs from its column's").

## The per-field form

Matches step 24's changed text and `contracts.md`'s note, and the whole row is exactly their sum:

- `FieldRules<T>` has `RULES`, `CLEAN`, `BLOCKING`, `check(&T, &mut ValidationErrors)` and `clean(T) -> Result<T>`, every one defaulted; `#[model]` implements it on every column marker `F` holds (every field but a `deprecated` one, which can't have rules), empty for a column without rules. `CleanNow` is on every marker but one whose `clean` is `blocking`, and its `on_unimplemented` names `changes.set_blocking(..).await` (`model_blocking_clean_cant_run_as_set.rs`). `check_field(column, &value, errors)` and `clean_field(column, value)` reach one column's, as the contract and R-0296 say.
- `Rules::check_rules` is one `FieldRules::check(&self.field, errors)` per ruled column in field order; `clean` and `clean_blocking` are one `put_back(FieldRules::clean(take(..)))` per non-blocking and per blocking `clean`, in field order; `RULES`, `CLEAN` and `CLEAN_BLOCKING` are true exactly when a column's are. Nothing in the whole-row impl is written apart from these calls.

## Choices 13 to 16

- **13** (where the per-field form lives): sound, and what review 1's option (a) asked for. Writing `Self::f` as the model's path inside the marker's impl is right.
- **14** (`len` on `citext`): sound; see above.
- **15** (the columns `db_check` writes on): sound, and conservative where the macro can't see (domains, collations, unknown types). A list's `len` on any array is right: the step 05 shape CHECK keeps every array one-dimensional, so `cardinality` counts what the app counts.
- **16** (defaults): sound as far as it goes; incomplete (S9-10), and its "use this when" line overstates it.

None contradicts the plan or a decision.

## Changed IDs and `contracts.md`

R-1299, T-0337, R-0237, R-0296 and R-0299 keep their earlier text word for word and only add the answer; `manifest.json` matches the step files. `contracts.md`'s note is accurate (the trait's consts and methods, the markers, `CleanNow`, the two functions, who calls them where, and that step 13 adds `Decimal` and `Numeric`, which R-1299 says `contracts.md` names). I found nothing in it a later step doesn't need, so nothing to cut.

## The open question (a text rule on a column that rewrites text)

The owner's. What I found that bears on it:

- `name` rewrites text too: a `String` on `sql = "name"` with `len = "..=70"` compiles, and Postgres cuts a 70-character value to 63 bytes without an error (`char_length(repeat('a',70)::name)` is 63 on both servers). Option (a)'s list (`jsonb`, `"char"`) should name it. `"char"` keeps one byte, as the PR says (`'xyz'::"char"` is `x`).
- Without `db_check`, a domain over `bpchar` or `citext`, and a column with a `COLLATE` clause (a nondeterministic, case-insensitive collation compares as `citext` does), take `len` and `choices`: the macro can't see what they are. Option (a) can't cover them; option (c)'s README line would, so (a) needs (c)'s line beside it, as the PR's recommendation already says.
- S9-11 is the same kind of thing on `varchar(n)`, reached only by a rule no stored value keeps.

## Findings

### S9-10 (blocks): literal defaults that escape the S9-4 check

- **IDs:** R-0302, R-0292; review 1's S9-4; choice 16.
- **File:** `crates/morm-macros/src/rules.rs`, `read` (checks a `Literal::Number` against `min`/`max` and a `Literal::Str` against `choices`) and `checks` (a `Literal::Str` against a text's `len`, a list's skipped by `text_only`).
- **What's wrong:** the macro reads these defaults (`model_core::literal` returns them; the metadata carries them), but only some kinds are checked against the field's rules:
  - a quoted number on a number field: `#[col(default = "'0'", min = 1, db_check)] quoted_int: Option<i32>`;
  - Postgres's float specials: `#[col(default = "'NaN'", min = 0, db_check)] nan_default: Option<f64>` (and `'Infinity'` beside `max`, `'-Infinity'` beside `min`);
  - a list or `bytea` literal beside `len`: `#[col(default = "'{}'", len = "1..=3", db_check)] empty_list: Option<Vec<String>>`, `#[col(default = "'\\x010203'", len = "..=2", db_check)] long_bytes: Option<Vec<u8>>`;
  - a bare number on a text field, which Postgres stores as its text: `#[col(default = "5", len = "2..", db_check)] num_text: Option<String>` (`true`/`false` go the same way if step 04 takes them there; not probed).
  
  All compile. A row that leaves the field `None` takes the default, which the app never checks; with `db_check` the insert fails, and without it the table holds a value the field's rules refuse. The "use this when" line for `db_check` and choice 16 say a literal default is checked and only one the macro can't read, "such as `now()`", isn't, so the user is told the opposite of what happens.
- **Evidence:** the probe models compile at the head, and their CHECKs are `CHECK ("quoted_int" >= '1')`, `CHECK ("nan_default" >= '0' AND "nan_default" <> 'NaN')`, `CHECK (cardinality("empty_list") >= 1 AND cardinality("empty_list") <= 3)` and `CHECK (octet_length("long_bytes") <= 2)`. On 18.6 and 17.11, a table with those columns, defaults and CHECKs refuses each of the four inserts that leaves one column out with `23514` naming that column's `__CHK_p3_*_rules__`, and takes the insert that sets all four.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behave wrongly and mislead: a model that compiles fails every insert that relies on the default (with `db_check`), or stores values its rules forbid (without it), while the README line says the default was checked.
- **Fix:** check every default `literal` reads, as Postgres would store it in the column: a quoted number on a number field as that number (the same `compare`); a float's `'NaN'` against any bound and `'Infinity'`/`'-Infinity'` against `max`/`min`, in every spelling `float8in` takes (case-insensitive, `inf`, `+inf`); a number or boolean on a text field as its text against `len` and `choices`; on a list's `len`, the element count of an array literal and the byte count of a `bytea` hex literal where the macro can count them, and otherwise refuse that default beside `len` with a message saying to write a default it can read or drop one of the two. A breach is a compile error at the `default`, as now. Tests: a case for each in `a_literal_default_the_rules_refuse_is_refused`, and the Postgres test inserting a row that leaves an allowed default to the database.

### S9-11 (blocks, narrow): `len` above a `varchar(n)` column's length

- **IDs:** R-0302, R-0292; choice 15.
- **File:** `crates/morm-macros/src/rules.rs`, `len`/`checks` (no comparison with the column's length).
- **What's wrong:** `#[col(sql = "varchar(3)", len = "4..=5")] short_len: String` compiles, though no value the column holds keeps the rule. Postgres refuses a too-long value with `22001`, except where the excess is trailing spaces, which it cuts to fit: the app takes `"abc  "` (5 characters), Postgres stores `abc`, and without `db_check` the row then breaks its own rule, so the app refuses it on the next write (S9-2's pattern); with `db_check` the CHECK refuses it after the cut, though the app took it.
- **Evidence:** on 18.6 and 17.11, `insert into vc (a) values ('abc  ')` on `a varchar(3)` stores `abc` (`char_length` 3); on `b varchar(3) CHECK (char_length("b") >= 4 AND char_length("b") <= 5)` the same insert fails with `23514`; `'abcd'` fails with `22001`. The probe with `len = "4..=5"` on `varchar(3)` compiles at the head.
- **Would it make the library behave wrongly, lose data or mislead a user?** Behave wrongly, only for a rule no stored value can keep; in practice most such inserts fail loudly with `22001`, so the user soon sees the rule is wrong.
- **Fix:** refuse `len` whose lower bound is above `n` on `varchar(n)` (and its spellings `text_column` reads), as a range that holds no length is refused: "no value `varchar(n)` holds is that long". Test: a case in `other_rules_that_cant_work_are_refused`.

No nits.

## Cleanup

The scratch checkout of the head, the probe module and SQL, the build directory and both throwaway servers were in `.claude/scratch/` of this reviewer's worktree (sockets under `~/.claude/scratch/r09r2`), and are removed.
