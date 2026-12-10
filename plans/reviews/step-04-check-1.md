# Step 04, focused check 1 (fix round 4)

PR #8, branch `step-04-model-core`, head `7d7861a`. This is a focused check, not a full review. Scope: the lines `git diff dfb1e05 origin/step-04-model-core` touched (commits `d95d2a1` and `7d7861a`).

I read `reviews/step-04-review-3.md` (S4-16 to S4-19), INDEX Decisions "Steps 04 and 10, review 3 choices (2026-12-10)" and "Step 04's fix round 4 landed" on origin/main (`30c30ac`), PR #8's "Fix round 4" section, and step 41's R-1234 and R-1119's notice on PR #9's branch (`step-10-config`, `6126860`). I didn't read or run `plans/models/`. Question 7 (`serde_json::Value` and a quoted default) is with the owner, and I don't decide it. Grades follow "Review process" in `coordinator-briefs.md`.

## Verdict

Fix round 4 does what the owner decided, read literally:

- question 6 (b);
- S4-16 (a);
- S4-17;
- S4-19;
- S4-18's part here.

Choices 39 to 45 are sound, with the caveats in S4-22 and S4-24. CI is green, and the plan checks pass.

On real servers, every column type and literal the macro now reads gives a model default equal to what Postgres stores, with one exception. `Vec<u8>`, a type morm infers (R-0186), with a quoted default and no `sql`, gives the model the text's bytes, while `bytea` stores the decoded bytes. That's S4-21. It's the same hole as question 7, in a type morm owns, so it goes to the owner with question 7.

| ID | Grade | IDs | In short |
|---|---|---|---|
| S4-21 | blocks (with question 7) | R-0367, R-0775 | A quoted default on a `Vec<u8>` field with no `sql` is read as written, but `bytea` decodes it. `'\x41'` gives the model 4 bytes and the column 1 |
| S4-22 | blocks (wording or one check, harmless) | R-0775; choice 43 | S4-17's check skips `Option`, `db_set` and `OrDefault` fields. The scale and length checks run on every field (choices 26 and 32), and R-0775 lists all three alike |
| S4-23 | blocks (message wording, harmless) | R-0775; question 6 | Question 6's message says Postgres stores a bare number's text on every text type. On `json`, Postgres refuses `default 1` at `CREATE TABLE` |
| S4-24 | nit | choices 39 and 43 | Choice 39's "a bare number on another type is read as before" is safe only because no public type takes a number on such a column. Choice 43 implies users may implement the hidden `DefaultLiteral` |

- **Would anything make the library behave wrongly, lose data or mislead a user?**
  - **S4-21:** yes, once step 05 gives `Vec<u8>` its `SqlType`. A row inserted from `Default` or `new` stores other bytes than the column's own default, quietly. No stored data is lost.
  - **S4-22, S4-23 and S4-24:** no. Each `Default` and `new` still equals what Postgres stores. S4-23's message gives the right fix and is wrong only about the reason.
- **Ready to merge apart from question 7?** Yes, as long as S4-21 is put to the owner with question 7. None of S4-22 to S4-24 is a finding of the kind that "Review cap" point 5 keeps from the backlog, so they can go to `plans/backlog.md`.

## The findings of review 3

| Finding | As decided | Where |
|---|---|---|
| Question 6 (b) | Fixed | `changed_on_the_way_in` refuses a bare number on `Stores::is_text` and a quoted literal on `Stores::is_numeric` before any other check, on any field, a set's included. `is_text` is S4-16's list plus a text type morm can't read. `is_numeric` is `numeric` in every spelling, with or without precision. R-0775 says so. My probe: a set's `text default 1.50` and `numeric(12,2) default '1.005'` are refused at the set's `default`. On Postgres 18.6 and 17.11, `text`, `citext` and `varchar` with `default 1.50` stored `1.50`, and `numeric(12,2) default '1.005'` stored `1.01`. See S4-23 for `json` |
| S4-16 (a) | Fixed | `sql_type` learns `text`, `json` (in `pg_catalog` spellings) and `citext` (any schema). `keeps_text` is `KeepsText`, `Char(n)` and `Varchar(n)`. On any other `sql`, the quoted literal is dropped to non-literal, with its own message and R-0367's ways out. With no `sql` it's read as before, as the owner's list says ("or the inferred type"). R-0367 and R-0775 name the list, and R-1213's added sentence keeps it as step 13 adds text-carrying types. The probe compiled `ext.citext` and `"public"."citext"` as written, and refused `jsonb` inside a flattened set at the model. On Postgres 18.6 and 17.11, `text`, `citext` (in `public`), `json` with a repeated key, and unconstrained `varchar` and `bpchar` kept the text exactly. S4-21 is the inferred-type gap |
| S4-17 | Fixed | `rounds_as_column` is a second assertion, only on a `real` or `double precision` column. Each of these refuses `0.1` on an `f32` field, with the suggested literal: `float(25)`, `"float8"`, `pg_catalog.float8`, `DOUBLE /* x */ PRECISION` and bare `float`. So do `-0.3`, `1e-40`, `16777217` and `3e38` on `float8`. The reverse case refuses too: an `f64` field on `float(24)` with `0.1`, and on `real` with `1e-50`, which Postgres 18.6 and 17.11 refuse at insert. `0.5` on `real` and `16777216` on `float(24)` compile on an `f64` field. So does the suggested `0.10000000149011612`, which on Postgres equals `0.1::real::float8`. The check also covers a set's field when a model flattens it. R-0367's float sentence is corrected, and choices 33 and 38 are marked in place. See S4-22 for which fields it covers |
| S4-18 (a), the part here | Fixed | R-0775 says characters are counted as Postgres counts them "in every server encoding but `SQL_ASCII`, which step 41's startup check refuses". On PR #9's branch, R-1234 says it in the same terms: the startup statement reads `server_encoding` and stops a `SQL_ASCII` pool, naming the encoding, why, and to use `UTF8`. R-1119's notice for `check_schema = "off"` says the encoding isn't checked then, so the two agree. `check_step_refs.py`'s new `("04", "41")` line explains the mention |
| S4-19 | Fixed | R-1301 has the set's `Serialize` leave an `OrDefault` field's key out while it is `Default`, and the set's `Deserialize` read a missing key as `Default`. Outside a model or a set, `OrDefault::Default` is written as `null`. T-0337 adds a flattened set with an `OrDefault<Option<String>>` field to the round trip, and `contracts.md`'s `OrDefault` comment agrees. This is wording only. Step 17 builds it, and the step 04 code it will change is the set's generated `Serialize` |

The touched text reads true against what's around it:

- **R-0367** (step 04) and **R-0775**: their lists match the code.
- **R-1213** (step 13) and **R-1301** and **T-0337** (step 17).
- **`contracts.md`**: the `DefaultLiteral` and `OrDefault` comments.
- **The docs in `sql_type.rs`.**
- **The new `ui` cases and their `.stderr`.**
- **`manifest.json`**: its diff against `dfb1e05` changes exactly R-0367, R-0775, R-1213, R-1301 and T-0337, with no new IDs, as the PR body and INDEX say. `coverage.md`'s R-0775 row follows.

## Choices 39 to 45

- **Sound:** 40, 41, 42, 44 and 45.
  - Choice 41 refuses on the safe side whenever there's anything after a text type, or `public.text`.
  - Choice 42 matches Postgres's grammar.
- **Choice 39** is sound as built. Its last clause needs the reason it's safe, which is S4-24.
- **Choice 43:**
  - Checking both directions is sound.
  - Its "a user's `DefaultLiteral` type may" is S4-24.
  - It leaves non-written fields unchecked without saying so, which is S4-22.

## Checks

| Check | Result |
|---|---|
| CI on `7d7861a` | Green: push run 48601813971 and pull-request run 48601818784, 18 of 18 jobs each |
| `check_coverage.py --step 04 --code crates tests benches fuzz .github` | 1301 requirements, 337 test obligations, 0 problems |
| `check_coverage.py` | 0 problems |
| `budget.py` | 60 steps, 0 over the cap |
| `check_step_refs.py` | 60 steps, 214 pairs (110 read, 104 explained), 0 gaps |
| Local runs on `7d7861a`, rustc 1.99.1 | `cargo test -p morm-macros`: 41 passed. `-p morm --lib`: 25 passed. `-p morm-tests --test models` over a Unix socket: 5 passed on 18.6 and 5 on 17.11 |
| Probes | A scratch crate downstream of `morm` and `morm-tests` at `7d7861a`, plus SQL on throwaway Postgres 18.6 and 17.11, which gave identical output. None of it is committed |

## Findings

### S4-21 (blocks, with question 7): a quoted default on `Vec<u8>` with no `sql`

- **IDs:** R-0367 ("or with no `sql`, the type the field's Rust type maps to") and R-0775 ("or with no `sql`").
- **Files:** `crates/morm-macros/src/model_core.rs` (`parse_col`'s `rewritten` runs only when `sql` is given; `literal_tokens` writes `From::from("...")`).
- **What's wrong:**
  - R-0186 infers `bytea` for `Vec<u8>`, and step 05's R-1298 gives it `SqlType`. The standard library has `impl From<&str> for Vec<u8>`.
  - So `#[col(default = r"'\x41'")] pub data: Vec<u8>` is read as a literal, because the type is inferred: the model holds the four bytes `\x41`. Postgres decodes a `bytea` literal: hex form (`\x..`) to its bytes, and escape form to the bytes with `\\` and `\nnn` read.
  - This is question 7's inferred-type half in one of morm's own types. Question 7 names `serde_json::Value` and user types only.
- **Evidence:**
  - A probe at `7d7861a` used `Blob`, a `bytea` type whose `From<&str>` is `Vec::<u8>::from`, standing in for `Vec<u8>` until step 05 lands. With no `sql` it compiles, and `Pass::new(..)` holds:
    - `'\x41'` as `[92, 120, 52, 49]`, which is 4 bytes;
    - `'a\\b'` as `[97, 92, 92, 98]`, which is 4 bytes.
  - On Postgres 18.6 and 17.11, `bytea default '\x41'` stores `\x41`, one byte, and `bytea default 'a\\b'` stores `\x615c62`, three bytes. `'abc'` stores the same bytes the model holds, so the gap is backslashes.
  - With `sql = "bytea"` the default is refused, since `bytea` is "another type".
- **Would it make the library behave wrongly, lose data or mislead a user?** Yes, it behaves wrongly in the way R-0775 forbids, once step 05 lands: a row built from `Default` or `new` stores other bytes than the column's default. No stored data is lost.
- **Recommendation:** put it to the owner with question 7 rather than decide it here.
  - Question 7's options (a) and (b) both close it. `Vec<u8>` wouldn't implement the `DefaultText` that (a) proposes, and `bytea` isn't on the list that (b)'s assertion on the inferred cast checks.
  - Option (c), a README notice about `Value`, would leave it open.

### S4-22 (blocks, harmless): which fields S4-17's check covers

- **IDs:** R-0775; choice 43. Choices 26 and 32 are the comparison.
- **Files:** `crates/morm-macros/src/model_core.rs`, `literal_check`. Its early `return None` for `col.option || col.db_set || OrDefault` now also skips the `rounds_as_column` assertion.
- **What's wrong:**
  - R-0775 lists three compile errors in one sentence, in the same form:
    - "a literal its `numeric(p, s)` column would store rounded";
    - a quoted literal its `char(n)` or `varchar(n)` would pad or cut;
    - "a number on a `real` or `double precision` column that the field's type rounds to the other float".
  - The first two run on every field (choices 26 and 32), and the third doesn't. `#[col(sql = "double precision", default = "0.1")] pub o: Option<Float4>` compiles at `7d7861a`, and so would the same field with `db_set` or as `OrDefault<Float4>`.
  - The next clause adds "on any field" only for question 6. So the sentence doesn't settle which fields this check covers, and a builder can't tell which reading is meant.
- **Would it make the library behave wrongly, lose data or mislead a user?** No. On these fields the model's `Default` doesn't hold the literal, so `Default` and `new` still agree with the column.
- **Fix:** run the `rounds_as_column` assertion on every field with a number on a `real` or `double precision` column, as choices 26 and 32 do. Add one `ui/fail` case with an `Option` field, and note it in choice 43. The other fix is for R-0775 to say this check applies where the literal fills `Default` and `new`.

### S4-23 (blocks, harmless): question 6's message on `json`

- **IDs:** R-0775 (question 6).
- **File:** `crates/morm-macros/src/model_core.rs`, `changed_on_the_way_in`'s first message.
- **What's wrong:** it says a bare number on a text column is one "where Postgres stores the number's text as it writes it". On `json`, which `is_text` includes, Postgres refuses the default.
- **Evidence:** on Postgres 18.6 and 17.11, `create table q3 (x json default 1)` fails with `column "x" is of type json but default expression is of type integer`. `text`, `citext` and `varchar` with `default 1.50` store `1.50`.
- **Would it make the library behave wrongly, lose data or mislead a user?** No. The refusal is right, and the fix it gives (quote it) is right. Only the stated reason is wrong for `json`.
- **Fix:** word the reason so it holds for every listed type, such as "where Postgres turns the number into text by its own rules, or refuses it". The `.stderr` of `model_default_of_the_other_kind` follows.

### S4-24 (nit): the record of choices 39 and 43

- **File:** PR body, choices 39 and 43.
- **What's wrong:**
  - Choice 39 says a bare number on "another type (`jsonb`, a domain) is read through `DefaultLiteral` as before". On Postgres 18.6 and 17.11, numbers on two domains change on the way in:
    - over `numeric(12,2)`, `default 1.005` stores `1.01`;
    - over `real`, `default 0.1` stores `0.10000000149011612`.
  - So "as before" is safe only because no public type reaches it:
    - R-1208 lets only types with a text form (`String` and the like, none of which implements `DefaultLiteral`) sit on a type morm doesn't know;
    - integer and float types stay on their own columns, and step 56's `PgDomain` doesn't implement `DefaultLiteral`.
  - Choice 43 says "a user's `DefaultLiteral` type may" sit where R-1213 doesn't allow. That reads as if users may implement the trait. It's `morm::__private`, and `contracts.md` names only morm's own implementations.
- **Fix:**
  - Choice 39 gives that reason: no public type takes a number on such a column.
  - Choice 43 says the reverse direction guards morm's own types and test types, since `DefaultLiteral` isn't for user impls.

  If the owner wants user implementations of `DefaultLiteral` supported, that's a new question. The answer would be S4-16 (a)'s rule for numbers: read a number only on integer, `numeric` and float columns, or with no `sql`.

## Cleanup

- **My scratch:** in this worktree's `.claude/scratch/`, removed after this file was pushed:
  - a detached worktree of `7d7861a`;
  - the probe crate and SQL;
  - the target directories.
- **The servers:** the throwaway Postgres 18.6 and 17.11 ran under `~/.claude/scratch/s04c1`, because the worktree path is too long for a Unix socket. I stopped them and removed their data.
