# Step 04, review 3 (the last full review)

PR #8, branch `step-04-model-core`, head `dfb1e05`. This is review 3 under "Review cap" in `coordinator-briefs.md`, the last full review. Scope: fix round 3, `git diff dc2ddc4 origin/step-04-model-core`, leaving out what the merge of main (`e395503`) brought in, and anything blocking that remains in the PR.

I read these on the PR branch: `rules.md`, `contracts.md`, step 04's file and its Reads, the new `sql_type.rs`, and the parts of steps 13 and 17 the fixes touch (R-1207, R-1208, R-1212, R-1213, R-1301, T-0337). I also read step 07's R-0157 and R-0245, which R-1301's "a model's `Deserialize`" relies on. On origin/main I read `reviews/step-04-review-2.md`, INDEX's step 04 Decisions entries (through "Step 04's fix round 3 landed") and the PR body.

Grades follow "Review process": *blocks* changes what gets built or what users are told, and *nit* touches only records. I didn't read or run `plans/models/`. Question 6 (a literal of the other kind on `numeric`, `char` and `varchar`) is with the owner, and I don't decide it. S4-15 is queued, and I don't raise it again.

## Verdict

Review 2's four blocking findings are fixed: S4-11 and S4-13 as recommended, S4-12 (a) and S4-14 (b) as the owner decided. Question 5 (b) is written into step 17 as decided. Choices 29 to 38 are sound, with two exceptions: choice 31's reason, and choice 33, which checks a float by its Rust type alone. Nothing earlier regressed. CI is green, and every plan check gives what the brief expects.

The new SQL-type reader holds up well. I ran 171 spellings through it and through Postgres 18.6 and 17.11 side by side, and found no case where it reads a type differently from Postgres.

PR #8 still isn't ready to merge, question 6 aside. Probing the defaults on real servers found four more cases where the model's default isn't what Postgres stores:

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-16 | blocks (owner) | R-0775, R-0367; choice 31 | A quoted default on a column type that rewrites text on the way in (`jsonb`, `hstore`, `"char"`, a domain over `char(3)`) is read into `Default` as written. String fields take these types under R-1208 and R-1213 |
| S4-17 | blocks | R-0367, R-0775; choices 33 and 38 | An `f32` field on a `double precision` column, which R-1213 allows, is checked by `f32`'s rounding. Postgres rounds the literal to `f64`: `default = "0.1"` gives the model `0.10000000149011612` and the column `0.1` |
| S4-18 | blocks (owner) | R-0775; choice 31 | In a `SQL_ASCII` database Postgres counts bytes, not characters. `varchar(3) default 'é  '` stores `'é '`, though the check passes it |
| S4-19 | blocks | R-1301, T-0337 (step 17) | Question 5's round trip doesn't cover an `OrDefault` field inside a `#[morm::columns]` set. The set's own `Serialize` writes `OrDefault::Default` as `null`, which reads back as `Set(None)` |
| S4-20 | nit | PR body | The "Requirements covered" and "Owner decisions" sections still describe R-0775 and the decisions as of fix rounds 1 and 2 |

- **What each one does wrong:** S4-16, S4-17 and S4-18 each leave a model's `Default` and `new` disagreeing with the column's own default, quietly. That's the thing R-0775 and the owner's question 4 answer exist to stop.
- **Data:** none of the four loses data already stored. S4-19 would make a model written to JSON and read back send `NULL` where the column's default should fill it.
- **Owner choices:** S4-16 and S4-18 need one. S4-17 and S4-19 apply decisions already made.

## Review 2's findings

| Finding | As decided | Where |
|---|---|---|
| S4-11 | Fixed | `sql_type::stores` reads `dec(p,s)`, `"pg_catalog".numeric(p,s)` and every other spelling I tried; see "The reader, against Postgres" below. Floats are checked by value through `Rounds` and `FloatFit`: `1e308`, `1.7e308` and `1.5e-45` compile, and `f32::MAX` plus half an ulp fails (`ui/pass/literal_defaults_postgres_keeps.rs`, `ui/fail/model_float_default_past_its_range.rs`). `f32::decimal` parses the text straight to `f32`, so there's no double rounding, and `int` casts `u128` with Rust's round-to-nearest, as Postgres's `i4tof` and `i8tod` do. Choice 14's record is corrected by choice 33. The gap left is S4-17 |
| S4-12 (a) | Fixed for `char(n)` and `varchar(n)` | `changed_on_the_way_in` refuses a quoted literal that isn't `n` characters on `char(n)`, or is more than `n` on `varchar(n)`, in every spelling (bare `char`, `character` and `nchar` read as length 1). Tested in `a_quoted_default_char_or_varchar_would_change_is_refused`, `ui/fail/model_text_default_padded_or_cut.rs` and, on Postgres, `a_prefixed_set_and_text_defaults_run_on_postgres`. The same problem on other column types is S4-16, and the encoding case is S4-18 |
| S4-13 | Fixed | R-0367, R-1301, `contracts.md`'s `OrDefault` comment and `#[model]`'s doc all say an `OrDefault` field takes `T`'s nullability, starts as `OrDefault::Default` and is never an argument of `new` |
| S4-14 (b) | Fixed | `FLATTEN_KEYS` admits `name` and `was` beside `flatten` and refuses the rest. The prefix goes through `check_name` and a lowercase check. Each column's `was` list is the set's `was` under the new prefix, then under the old, then the column's name under the old, with repeats and the current name dropped. That's R-0169's wording. Tested in `a_flattened_field_takes_a_prefix_and_its_old_one` (`["ship_to_postcode", "shipping_postcode", "shipping_zip"]`), `ui/fail/model_flatten_names_are_checked.rs`, `ui/pass/a_set_flattened_twice.rs`, `tests/model_meta.rs` under `--cfg morm_mgr`, and `Shipment` on Postgres. `F` and the Rust paths keep the field's name |
| Question 5 (b) | Written into step 17 | R-1301 and T-0337 say the model's `Serialize` leaves the key out while the field is `Default`, `OrDefault` gets `Deserialize`, and a model's `Deserialize` (step 07's `#[model(deserialize)]`, R-0157) reads a missing key as `Default`. Step 04's Out of scope names `Deserialize`. `contracts.md` agrees. The set case is S4-19 |

## Choices 29 to 38

- **Sound:** 29, 30, 32, 34, 35, 36 and 37.
  - Choice 29's reader matches Postgres on every spelling I tried.
  - Choice 30 refuses where morm can't read the type, which is the safe side.
  - Choice 35's order is R-0169's.
- **Choice 31's reason is wrong:** it says `String` doesn't carry the one-byte `"char"`. Under R-1208 it does: a `sql` naming a type morm doesn't know goes on any type with a text form, and `String` has one. See S4-16. Its other half, that unconstrained `varchar` and `bpchar` keep the string, is right.
- **Choices 33 and 38 hold only on a float's own column:** they check a float by its Rust type's rounding. On an `f32` field over a `double precision` column, Postgres rounds to `f64`. See S4-17.
- **The plan text:** placed and worded right.
  - R-0169 and T-0336 (step 04).
  - R-0367, apart from S4-17.
  - R-0775, apart from S4-16 and S4-18.
  - R-1301 and T-0337 (step 17), apart from S4-19.
  - `contracts.md`'s `DefaultLiteral` and `#[morm::columns]` comments.
- **Manifest:** `manifest.json`'s diff against `dc2ddc4` changes exactly the IDs the PR body lists: R-0169, R-0367, R-0775, R-1301, T-0336 and T-0337, with no new IDs. `coverage.md`'s rows follow.

## The reader, against Postgres

I copied `sql_type.rs` unchanged into a scratch binary. Then, for each of 171 spellings, I compared what `stores` says with what Postgres made of `create table t (c <spelling>)`: `format_type`, `atttypmod` decoded to the scale or length, and `typcategory` for arrays. I ran it on 18.6 and 17.11, and the two servers agreed on every row.

- **Matched Postgres: 119.** The keyword forms (`dec`, `decimal`, `national char varying`, `char /* x */ varying (3)`), `pg_catalog.` and `"pg_catalog".` in each quoting, and `U&"\006eumeric"` with and without `UESCAPE`. Comments inside and between tokens, nested too. Modifiers as `0x0c`, `1_2`, `0b1100`, `'12'`, `E'12'`, `$$2$$`, `$x$12$x$`, `' 2 '`, `'+2'`, `'-2'`, `'0x2'` and `'1_0'`. Negative scales, scale above precision, arrays in each form, the one-byte `"char"`, and `pg_catalog.char` (which is `"char"` too).
- **Refused by Postgres: 45**, such as `pg_catalog.decimal`, `numeric(12,+2)`, `varchar('3')`, `char(0)` and `"character varying"(3)`. The reader can't cause a wrong answer on any of these, because the table can't be made.
- **Read as `Unread` where Postgres has the type: 7.** That's choice 30's refusal. They are:
  - `numeric(12,2) not null`, `numeric(12, U&'2')`, `numeric(12, (2))`, and `numeric(12, '2'` with a newline and `'')`;
  - `char(3)` and `varchar(3)` followed by `collate "C"` or `collate "default"`.

  The last three get a message about the length, which is written plainly. `sql` is a type (R-0160), and no step says yet how a column's collation is declared, so I don't raise these.
- **Read differently from Postgres: 0.**

## Checks

| Check | Result |
|---|---|
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` (branch) | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py` (branch) | 0 problems |
| `check_step_refs.py` | 60 steps, 213 pairs (110 read, 103 explained), 0 gaps |
| `budget.py` | 60 steps, 0 over the cap |
| `decisions_by_step.py` | On the branch: 197 Decisions, 667 bindings, 9 gaps. On a copy of the branch's `plans/` with origin/main's INDEX (`91b5001`): 198 Decisions, 670 bindings, the same 9 gaps. All nine come from step 10's records ("Step 10's review 2" and "Step 10's fix round 2 landed": `0x85`, `0xA0`, `isspace()`, `morm_core::config::search_path::parse`, `pg_catalog.set_config`), whose spans are in PR #9's step 10 text. Two are listed under step 04 only because that record names step 04. Review 2's step 04 gaps are cleared |
| Merge of main | `dfb1e05` differs from both parents only in the generated `decisions_by_step.md` |
| CI on `dfb1e05` | 36/36 green: push run 48545075845 and pull-request run 48545088264, 18 jobs each. Push run 48544747617 on `d91847f` is green too. GitHub reported mergeability as `UNKNOWN` while I checked, because main has moved since `e395503` (plan files only) |
| Local runs on `dfb1e05`, rustc 1.99.1 | `cargo test -p morm-macros`: 37 passed. `cargo test -p morm-tests --test models` over a Unix socket: 4 passed on 18.6, and 4 passed on 17.11 |
| Probes | P1 and P2, in a scratch crate downstream of `morm` and `morm-tests` at `dfb1e05`. The reader harness above. SQL on throwaway Postgres 18.6 and 17.11. None of it is committed |

## Findings

### S4-16 (blocks, owner choice): a quoted default on a column type that rewrites text

- **IDs:** R-0775, R-0367; choice 31. The owner's question 4 and S4-12 answers: "so the model's default always equals what Postgres stores".
- **Files:** `crates/morm-macros/src/model_core.rs` (`changed_on_the_way_in`, and the literal reading in `parse_col`); `crates/morm-macros/src/sql_type.rs`.
- **What's wrong:** a quoted literal goes into `Default` and `new` through `From<&str>` exactly as written. The check now covers only `char(n)` and `varchar(n)`. Other column types a text field may sit on change the string on the way in:
  - R-1213 says `String` carries `jsonb`, and `jsonb` stores its input normalized.
  - R-1208 says a `sql` naming a type morm doesn't know goes on any type with a text form, `String` among them. The examples it names include `hstore` and "a domain made by hand". That also covers the one-byte `"char"`, which choice 31 says `String` doesn't carry.

  On each of these, the model's `Default` holds the text as written, and the row holds something else.
- **Evidence:**
  - P1 compiles at `dfb1e05` with each field a `Text` (`From<&str>`), and its `Default` holds each literal as written:
    - `#[col(sql = "jsonb", default = r#"'{"b":1,  "a":2}'"#)]`
    - `#[col(sql = "\"char\"", default = "'ab'")]`
    - `#[col(sql = "hstore", default = "'a=>1, b=>x'")]`
    - `#[col(sql = "code3", default = "'a'")]`, where `code3` is a domain over `char(3)`
  - Postgres 18.6 and 17.11 store something different for each:
    - `jsonb default '{"b":1,  "a":2, "a":3}'` stores `{"a": 3, "b": 1}`;
    - `"char" default 'ab'` stores `a`;
    - `hstore default 'a=>1,a=>2, b=>x'` stores `"a"=>"1", "b"=>"x"`;
    - a `code3` column (`create domain code3 as char(3)`) with `default 'a'` stores 3 bytes, `a  `.
  - For contrast, `json default '{"b":1,  "a":2}'` and `text default 'x  '` keep the text exactly.
- **Would it make the library behave wrongly, lose data or mislead a user?** It behaves wrongly in the way R-0775 forbids. A row built with `..Default::default()` or `new` differs from the row the column's own default makes, quietly. No stored data is lost.
- **Options:**
  - **(a)** Read a quoted literal into `Default` and `new` only on a column that keeps a string as written:
    - `text`, `citext` and `json`;
    - unconstrained `varchar` and `bpchar`;
    - `char(n)` and `varchar(n)` under S4-12's check;
    - the field's inferred type when there's no `sql`.

    On any other column type (`jsonb`, a type morm doesn't know, a domain), treat the quoted literal as R-0367 treats a non-literal default. That makes it a compile error on a non-`Option` field, with the same ways out (`Option<T>` with `not_null`, `OrDefault<T>`, `db_set`, `no_default`). The message says Postgres rewrites text of that type on the way in. R-0775 names the list, and step 13's R-1213 keeps it when it adds text-carrying types.
  - **(b)** As (a), but refuse the quoted literal outright on those columns, even on an `Option` field.
  - **(c)** Keep reading them as written. R-0775 then says which column types are checked, with a loud README notice for the rest.
- **Recommendation:** (a). It keeps every case that's right today, it closes the class rather than one type at a time, and it reuses R-0367's existing error and its ways out. Question 6, about a literal of the other kind, is separate and is left to the owner.

### S4-17 (blocks): an `f32` field on a `double precision` column

- **IDs:** R-0367 ("a float holds the literal rounded to its nearest value, as Postgres rounds it"), R-0775; choices 33 and 38.
- **Files:** `crates/morm/src/model_support.rs` (`float_literal!`, `float_takes`); `crates/morm-macros/src/model_core.rs` (`literal_check`).
- **What's wrong:** choice 33 checks a float literal by the Rust type's rounding: `f32` reads `FloatFit::f32`. R-1213 lets `f32` carry `float8`, and R-1207 writes it there widened. On such a column, Postgres rounds the literal to the nearest `f64`, and the model holds its nearest `f32`. Any literal whose two roundings differ gives a model default that isn't the stored one: `0.1`, `0.3`, `16777217`, and most others with a fraction.
- **Evidence:**
  - P2 compiles at `dfb1e05`, with each field a `Float4`, whose `DefaultLiteral` is `f32`'s:
    - `#[col(sql = "double precision", default = "0.1")]` gives `Default` `0.1f32`, which is `0.10000000149011612` as `f64`;
    - `#[col(sql = "float8", default = "16777217")]` gives `16777216`.
  - Postgres 18.6 and 17.11: `create table f (x float8 default 0.1)` stores `0.1`, and `x = 0.1::real::float8` is `f`.
- **Would it make the library behave wrongly, lose data or mislead a user?** It behaves wrongly in the way R-0775 forbids. A row inserted from `Default` holds `0.10000000149011612`, where the column's own default holds `0.1`. No stored data is lost.
- **Fix (no new decision; it applies question 4's rule):**
  - Let the float check read the column's float type when `sql` names one: `double precision`, `float8`, `float`, `float(25)` to `float(53)`, and their `pg_catalog.` and quoted forms. The reader can learn these as it learned `numeric`.
  - On an `f32` field over such a column, refuse a literal whose nearest `f32`, widened, isn't its nearest `f64`. `0.5` and `16777216` still compile, and `0.1` doesn't. The message says to write the default as an `f32` holds it, or to make the field `f64`.
  - Correct R-0367's float sentence to say Postgres rounds to the column's float. Add a `ui/fail` case and a `ui/pass` case.
  - Mark choices 33 and 38 in place.

### S4-18 (blocks, owner choice): character counting in a `SQL_ASCII` database

- **IDs:** R-0775; choice 31 ("Characters are Unicode scalar values, as Postgres counts them in a UTF-8 database").
- **What's wrong:** the check counts Unicode characters, which is right in UTF-8 and in every real server encoding. In those encodings, a character the encoding can't hold is refused at `CREATE TABLE`. `SQL_ASCII` is different: Postgres counts bytes there. So a non-ASCII literal that the check passes on `varchar(n)` can be cut, and one it refuses on `char(n)` would have been stored as written. R-0775 and the README don't say the check assumes a real encoding, and no step refuses a `SQL_ASCII` database.
- **Evidence:** Postgres 18.6, `create database sa encoding 'SQL_ASCII' template template0 lc_collate 'C' lc_ctype 'C'`:
  - `varchar(3) default 'é  '` (3 characters, 4 bytes, which the check passes) stores `'é '`: 3 bytes, with `length` 3.
  - `char(4) default 'éé'` (2 characters, which the check refuses as padded) stores 4 bytes as written.
- **Would it make the library behave wrongly, lose data or mislead a user?** In a `SQL_ASCII` database only, it behaves wrongly in the way R-0775 forbids, quietly. No stored data is lost. `SQL_ASCII` is rare, and Postgres's own documentation advises against it.
- **Options:**
  - **(a)** Step 41's startup check refuses a database whose `server_encoding` is `SQL_ASCII`, with a message saying why. Every guarantee morm makes about text, this check included, rests on a real encoding. R-0775 says the check counts characters as the database does.
  - **(b)** R-0775 and a loud README notice say that in `SQL_ASCII` the check counts characters where Postgres counts bytes, and that non-ASCII defaults on `char(n)` and `varchar(n)` may differ there.
  - **(c)** Refuse any non-ASCII quoted default on `char(n)` and `varchar(n)`.
- **Recommendation:** (a). It closes the gap where it starts, without limiting UTF-8 users. Step 10's fix round 2 has already asked the owner a related step 41 question about one-byte encodings, so the two answers can be given together.

### S4-19 (blocks): question 5's round trip misses an `OrDefault` field in a set

- **IDs:** R-1301 and T-0337 (step 17). INDEX "Step 04's question 5": "a model's `Serialize` leaves an `OrDefault` field's key out while it is `Default` ... so a model reads back what it wrote".
- **Files:** `crates/morm-macros/src/model_core.rs`, the set's generated `Serialize` (around line 2114), which writes every field of the set through its own `Serialize`; R-1301's text.
- **What's wrong:**
  - A `#[morm::columns]` set's field may be `OrDefault<T>`, since `parse_col` is shared and only `WriteOnly` is refused in a set.
  - A model serializes a flattened set as a nested object through the set's own `Serialize`, and R-1301 says that "outside a model" `OrDefault::Default` is written as `null`.
  - R-1301 and T-0337 speak only of "a model's `Serialize`" and "a model's `Deserialize`". So step 17, building them as written, leaves a set's `OrDefault` field written as `null` while it is `Default`.
  - Read back through `#[model(deserialize)]`, that `null` is `Set(None)` for an `OrDefault<Option<T>>`, and an error for an `OrDefault<T>`. The model no longer reads back what it wrote, which is what question 5 (b) promises.
- **Would it make the library behave wrongly, lose data or mislead a user?** It behaves wrongly once step 17 lands. A model with a flattened set, written to JSON and read back, inserts `NULL` where the column's default should fill. The default's value is never stored, and nothing reports it.
- **Fix (wording only):** R-1301 says a `#[morm::columns]` set's `Serialize` leaves an `OrDefault` field's key out while it is `OrDefault::Default`, and the set's `Deserialize`, wherever a model's needs one, reads a missing key as `OrDefault::Default`. T-0337 adds a flattened set with an `OrDefault<Option<String>>` field to its round trip. If the owner would rather not have `OrDefault` inside a set at all, the other fix is to refuse it there, as `WriteOnly` is refused, and say so in R-0169. That would be a new choice for the owner.

### S4-20 (nit): the PR body's summary sections

- **File:** PR body.
- **What's wrong:**
  - "Requirements covered" still gives R-0775 as "a literal its `numeric(p, s)` column would round is a compile error, fix round 2". It doesn't name fix round 3's `char(n)` and `varchar(n)` check, or the float value check.
  - "Owner decisions" names only the INDEX entries fix round 1 wrote in.

  The "Fix round 3" section is right, so only the summary is stale.
- **Fix:** add "and a quoted literal its `char(n)` or `varchar(n)` would pad or cut, fix round 3" to the Defaults bullet. Add the later INDEX entries ("Steps 04 and 10, the owner's answers", "Step 04's question 5", "Steps 04 and 10, review 2 choices") to "Owner decisions".

## What holds

- **Earlier work, unchanged and still right:**
  - the names, struct and field options, SQL constants, `F`, `Model` and `HasPk`;
  - `new` and `Default` with sets;
  - the non-literal default check;
  - `WriteOnly`'s refusal (R-1300);
  - the metadata only under `cfg(morm_mgr)`.

  `was` became a list, and the metadata writes it as `&[..]` for every column. Nothing reads it as a single name.
- **Literal edges I checked and found right:**
  - `-0` and `-0.0` read as zero with no sign, as Postgres's `numeric` stores them.
  - A float literal at the subnormal edges and at `f32::MAX` plus less than half an ulp rounds the same way in Rust's `parse` and in `float4in` and `float8in`.
  - A literal past a `numeric`'s precision (`numeric(3,1) default 123.4`) fails on Postgres at insert, as the model's own insert would, so nothing differs.
- **Trailing zeros:** a `Decimal` or `Numeric` literal on a column with a larger scale (`1.5` on `numeric(12,2)`, stored `1.50`) is equal in value. That's step 13's type, and I don't raise it.
- **The README:** fix round 3 adds no option that silences a check. The new "use this when" lines for `flatten` with `name` and with `was` are in the PR body for step 50.

## Cleanup

All of my scratch was inside my worktree's `.claude/scratch/`, and I removed it after this review was pushed:

- a detached worktree of the PR branch;
- the reader harness and the probe crate, with their target directories;
- the plan-check copy.

The throwaway Postgres 18.6 and 17.11 servers ran under `~/.claude/scratch/s04r3`, because the worktree path is too long for a Unix socket. I stopped them and removed their data.
